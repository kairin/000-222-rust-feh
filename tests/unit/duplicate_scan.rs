// SPDX-License-Identifier: MIT

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

use crate::types::{
    DuplicateScanMsg, DuplicateScanOutcome, DuplicateScanPhase, DuplicateScanProgress,
    DuplicateScanSummary,
};

static NEXT_DIR_ID: AtomicUsize = AtomicUsize::new(0);

struct TestDir(PathBuf);

impl TestDir {
    fn new(label: &str) -> Self {
        let id = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("dup-scan-test-{label}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let full = self.0.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&full, bytes).unwrap();
        full
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn patterned_bytes(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| seed.wrapping_add((i % 251) as u8)).collect()
}

fn run_scan(
    candidates: &[PathBuf],
    current_dir: Option<&Path>,
    generation: u64,
    cancelled: bool,
) -> (DuplicateScanSummary, Vec<DuplicateScanMsg>) {
    let cancel = AtomicBool::new(cancelled);
    let (tx, rx) = mpsc::channel();
    let summary = crate::scanner::find_exact_duplicates_streaming(
        candidates,
        current_dir,
        generation,
        &cancel,
        &tx,
    );
    let msgs: Vec<_> = rx.try_iter().collect();
    (summary, msgs)
}

#[test]
fn unique_file_sizes_produce_zero_groups() {
    let dir = TestDir::new("unique-sizes");
    let candidates = vec![
        dir.write("a.jpg", &[1u8; 10]),
        dir.write("b.jpg", &[1u8; 20]),
        dir.write("c.jpg", &[1u8; 30]),
    ];
    let (summary, _) = run_scan(&candidates, Some(dir.path()), 1, false);
    assert!(summary.groups.is_empty());
    assert_eq!(summary.total_candidates, 3);
    assert_eq!(summary.outcome, DuplicateScanOutcome::Completed);
}

#[test]
fn same_size_differing_in_first_4kib_produce_zero_groups() {
    let dir = TestDir::new("diff-prefix");
    let bytes_a = patterned_bytes(8192, 1);
    let mut bytes_b = bytes_a.clone();
    bytes_b[128] ^= 0xff;
    let candidates = vec![dir.write("a.jpg", &bytes_a), dir.write("b.jpg", &bytes_b)];
    let (summary, _) = run_scan(&candidates, Some(dir.path()), 2, false);
    assert!(summary.groups.is_empty());
    assert_eq!(summary.total_candidates, 2);
}

#[test]
fn same_size_over_64kib_differing_at_70000_produce_zero_groups() {
    let dir = TestDir::new("diff-tail");
    let bytes_a = patterned_bytes(100 * 1024, 5);
    let mut bytes_b = bytes_a.clone();
    bytes_b[70_000] ^= 0xff;
    let candidates = vec![dir.write("a.jpg", &bytes_a), dir.write("b.jpg", &bytes_b)];
    let (summary, _) = run_scan(&candidates, Some(dir.path()), 3, false);
    assert!(summary.groups.is_empty());
    assert_eq!(summary.total_candidates, 2);
}

#[test]
fn identical_over_64kib_groups_picks_keep_and_streams_messages() {
    let dir = TestDir::new("identical-3");
    let payload = patterned_bytes(100 * 1024, 9);
    let sub_b = dir.write("sub/b.jpg", &payload);
    let root_z = dir.write("z.jpg", &payload);
    let root_a = dir.write("a.jpg", &payload);
    let candidates = vec![sub_b, root_z, root_a.clone()];
    let (summary, msgs) = run_scan(&candidates, Some(dir.path()), 42, false);
    assert_eq!(summary.groups.len(), 1);
    let group = &summary.groups[0];
    assert_eq!(group.byte_len, 100 * 1024);
    assert_eq!(group.members.len(), 3);
    assert_eq!(group.keep.len(), 1);
    assert!(group.keep.contains(&root_a));
    assert!(msgs
        .iter()
        .any(|m| matches!(m, DuplicateScanMsg::Progress { generation: 42, .. })));
    assert!(msgs.iter().any(|m| matches!(
        m,
        DuplicateScanMsg::Complete { generation: 42, summary: s } if s == &summary
    )));
}

#[test]
fn two_zero_byte_files_form_one_group() {
    let dir = TestDir::new("zero-bytes");
    let candidates = vec![dir.write("a.jpg", b""), dir.write("b.jpg", b"")];
    let (summary, _) = run_scan(&candidates, Some(dir.path()), 5, false);
    assert_eq!(summary.groups.len(), 1);
    assert_eq!(summary.groups[0].byte_len, 0);
    assert_eq!(summary.groups[0].members.len(), 2);
    assert_eq!(summary.groups[0].keep.len(), 1);
}

#[cfg(unix)]
#[test]
fn unix_hardlink_pair_forms_one_group() {
    let dir = TestDir::new("hardlink-pair");
    let orig = dir.write("orig.jpg", &patterned_bytes(1024, 3));
    let link = dir.path().join("link.jpg");
    fs::hard_link(&orig, &link).unwrap();
    let (summary, _) = run_scan(&[orig.clone(), link.clone()], Some(dir.path()), 6, false);
    assert_eq!(summary.groups.len(), 1);
    assert_eq!(summary.groups[0].byte_len, 1024);
    assert_eq!(summary.groups[0].members.len(), 2);
    assert!(summary.groups[0].members.contains(&orig));
    assert!(summary.groups[0].members.contains(&link));
}

#[cfg(unix)]
#[test]
fn unix_hardlink_pair_plus_differing_same_size_file_excludes_outlier() {
    let dir = TestDir::new("hardlink-mixed");
    let hl_a = dir.write("hl_a.jpg", &[1u8; 8192]);
    let hl_b = dir.path().join("hl_b.jpg");
    fs::hard_link(&hl_a, &hl_b).unwrap();
    let diff = dir.write("diff.jpg", &[2u8; 8192]);
    let (summary, _) = run_scan(&[hl_a.clone(), hl_b.clone(), diff], Some(dir.path()), 7, false);
    assert_eq!(summary.groups.len(), 1);
    assert_eq!(summary.groups[0].members.len(), 2);
    assert!(summary.groups[0].members.contains(&hl_a));
    assert!(summary.groups[0].members.contains(&hl_b));
}

#[test]
fn nonexistent_candidate_records_warning_and_keeps_valid_groups() {
    let dir = TestDir::new("missing-candidate");
    let missing = dir.path().join("missing.jpg");
    let dup_a = dir.write("dup_a.jpg", &[42u8; 256]);
    let dup_b = dir.write("dup_b.jpg", &[42u8; 256]);
    let (summary, _) = run_scan(&[missing, dup_a.clone(), dup_b.clone()], Some(dir.path()), 8, false);
    assert!(!summary.warnings.is_empty());
    assert_eq!(summary.groups.len(), 1);
    assert_eq!(summary.groups[0].members.len(), 2);
    assert!(summary.groups[0].members.contains(&dup_a));
    assert!(summary.groups[0].members.contains(&dup_b));
}

#[test]
fn quarantine_subfolder_excluded_unless_it_is_current_dir() {
    let dir = TestDir::new("quarantine-exclusion");
    let payload = patterned_bytes(512, 11);
    let root_a = dir.write("a.jpg", &payload);
    let q_a = dir.write("duplicates/a.jpg", &payload);
    let q_b = dir.write("duplicates/b.jpg", &payload);
    let (outer, _) = run_scan(&[root_a, q_a.clone()], Some(dir.path()), 9, false);
    assert!(outer.groups.is_empty());
    let q_dir = dir.path().join("duplicates");
    let (inner, _) = run_scan(&[q_a, q_b], Some(&q_dir), 10, false);
    assert_eq!(inner.groups.len(), 1);
    assert_eq!(inner.groups[0].members.len(), 2);
}

#[test]
fn pre_cancelled_scan_stops_cleanly_and_emits_complete() {
    let dir = TestDir::new("pre-cancelled");
    let payload = patterned_bytes(100 * 1024, 13);
    let candidates = vec![dir.write("a.jpg", &payload), dir.write("b.jpg", &payload)];
    let (summary, msgs) = run_scan(&candidates, Some(dir.path()), 99, true);
    assert_eq!(summary.outcome, DuplicateScanOutcome::Cancelled);
    assert!(summary.groups.is_empty());
    assert!(msgs
        .iter()
        .any(|m| matches!(m, DuplicateScanMsg::Complete { generation: 99, .. })));
}

#[test]
fn held_read_cancel_publishes_nothing_until_read_returns() {
    let dir = TestDir::new("held-read-cancel");
    let payload = patterned_bytes(2048, 17);
    let candidates = vec![
        dir.write("a.jpg", &payload),
        dir.write("b.jpg", &payload),
        dir.write("c.jpg", &payload),
    ];
    let dir_path = dir.path().to_path_buf();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_clone = Arc::clone(&cancel);
    let (tx, rx) = mpsc::channel();
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let release_rx = Arc::new(Mutex::new(release_rx));
    let first_read = AtomicBool::new(true);

    let handle = thread::spawn(move || {
        let reader = |p: &Path, off: u64, len: usize| {
            if first_read.swap(false, Ordering::Relaxed) {
                entered_tx.send(()).unwrap();
                release_rx.lock().unwrap().recv().unwrap();
            }
            super::read_chunk_at(p, off, len)
        };
        super::find_exact_duplicates_with(
            &candidates,
            Some(dir_path.as_path()),
            77,
            &cancel_clone,
            &tx,
            &reader,
        )
    });

    entered_rx.recv().unwrap();
    cancel.store(true, Ordering::Relaxed);

    let mut msgs: Vec<_> = rx.try_iter().collect();
    assert!(!msgs
        .iter()
        .any(|m| matches!(m, DuplicateScanMsg::Complete { .. })));

    release_tx.send(()).unwrap();
    let summary = handle.join().unwrap();
    msgs.extend(rx.try_iter());

    assert_eq!(summary.outcome, DuplicateScanOutcome::Cancelled);
    assert!(summary.groups.is_empty());

    let completes: Vec<_> = msgs
        .iter()
        .filter_map(|m| match m {
            DuplicateScanMsg::Complete { summary, .. } => Some(summary),
            DuplicateScanMsg::Progress { .. } => None,
        })
        .collect();
    assert_eq!(completes.len(), 1);
    assert_eq!(completes[0].outcome, DuplicateScanOutcome::Cancelled);
    assert!(completes[0].groups.is_empty());
}

#[test]
fn cancel_during_final_read_still_ends_cancelled() {
    let dir = TestDir::new("cancel-final-read");
    let payload = patterned_bytes(1024, 19);
    let candidates = vec![dir.write("a.jpg", &payload), dir.write("b.jpg", &payload)];
    let cancel = AtomicBool::new(false);
    let (tx, rx) = mpsc::channel();
    let reads = AtomicUsize::new(0);
    let reader = |p: &Path, off: u64, len: usize| {
        let res = super::read_chunk_at(p, off, len);
        if reads.fetch_add(1, Ordering::Relaxed) + 1 == 2 {
            cancel.store(true, Ordering::Relaxed);
        }
        res
    };

    let summary = super::find_exact_duplicates_with(
        &candidates,
        Some(dir.path()),
        78,
        &cancel,
        &tx,
        &reader,
    );
    let msgs: Vec<_> = rx.try_iter().collect();

    assert_eq!(summary.outcome, DuplicateScanOutcome::Cancelled);
    assert!(summary.groups.is_empty());
    assert!(msgs.iter().any(|m| matches!(
        m,
        DuplicateScanMsg::Complete {
            summary: s,
            ..
        } if s.outcome == DuplicateScanOutcome::Cancelled && s.groups.is_empty()
    )));
}

#[test]
fn progress_arrives_in_prefix_and_contents_phases() {
    let dir = TestDir::new("progress-phases");
    let payload = patterned_bytes(16 * 1024, 23);
    let candidates = vec![dir.write("a.jpg", &payload), dir.write("b.jpg", &payload)];
    let cancel = AtomicBool::new(false);
    let (tx, rx) = mpsc::channel();

    let summary = super::find_exact_duplicates_streaming(
        &candidates,
        Some(dir.path()),
        79,
        &cancel,
        &tx,
    );
    let msgs: Vec<_> = rx.try_iter().collect();

    assert_eq!(summary.outcome, DuplicateScanOutcome::Completed);
    assert!(msgs.iter().any(|m| matches!(
        m,
        DuplicateScanMsg::Progress {
            progress: DuplicateScanProgress {
                phase: DuplicateScanPhase::Prefix,
                ..
            },
            ..
        }
    )));
    assert!(msgs.iter().any(|m| matches!(
        m,
        DuplicateScanMsg::Progress {
            progress: DuplicateScanProgress {
                phase: DuplicateScanPhase::Contents,
                ..
            },
            ..
        }
    )));
}

#[test]
fn progress_counters_never_decrease() {
    let dir = TestDir::new("progress-monotonic");
    let pair_one = patterned_bytes(80 * 1024, 29);
    let pair_two = patterned_bytes(80 * 1024, 31);
    let candidates = vec![
        dir.path().join("missing.jpg"),
        dir.write("unique_a.jpg", &[1u8; 100]),
        dir.write("unique_b.jpg", &[2u8; 200]),
        dir.write("p1_a.jpg", &pair_one),
        dir.write("p1_b.jpg", &pair_one),
        dir.write("p2_a.jpg", &pair_two),
        dir.write("p2_b.jpg", &pair_two),
    ];

    let (_, msgs) = run_scan(&candidates, Some(dir.path()), 80, false);
    let progresses: Vec<&DuplicateScanProgress> = msgs
        .iter()
        .filter_map(|m| match m {
            DuplicateScanMsg::Progress { progress, .. } => Some(progress),
            DuplicateScanMsg::Complete { .. } => None,
        })
        .collect();

    assert!(!progresses.is_empty());
    let expected_total = progresses[0].total_files;
    assert!(progresses.iter().all(|p| p.total_files == expected_total));
    assert!(progresses.windows(2).all(|w| {
        w[0].checked_files <= w[1].checked_files
            && w[0].bytes_read <= w[1].bytes_read
            && w[0].groups_found <= w[1].groups_found
            && w[0].skipped_files <= w[1].skipped_files
    }));
}

#[test]
fn phase_never_goes_back() {
    let dir = TestDir::new("phase-monotonic");
    let p8 = patterned_bytes(8 * 1024, 37);
    let p12 = patterned_bytes(12 * 1024, 41);
    let p20 = patterned_bytes(20 * 1024, 43);
    let candidates = vec![
        dir.write("a8.jpg", &p8),
        dir.write("b8.jpg", &p8),
        dir.write("a12.jpg", &p12),
        dir.write("b12.jpg", &p12),
        dir.write("a20.jpg", &p20),
        dir.write("b20.jpg", &p20),
    ];

    let (summary, msgs) = run_scan(&candidates, Some(dir.path()), 81, false);
    let phases: Vec<u8> = msgs
        .iter()
        .filter_map(|m| match m {
            DuplicateScanMsg::Progress { progress, .. } => Some(match progress.phase {
                DuplicateScanPhase::Metadata => 0,
                DuplicateScanPhase::Prefix => 1,
                DuplicateScanPhase::Contents => 2,
            }),
            DuplicateScanMsg::Complete { .. } => None,
        })
        .collect();

    assert!(phases.windows(2).all(|w| w[0] <= w[1]));
    assert!(phases.contains(&1));
    assert!(phases.contains(&2));
    assert_eq!(summary.groups.len(), 3);
}

#[test]
fn skipped_files_counts_unreadable_candidates() {
    let dir = TestDir::new("skipped-unreadable");
    let missing = dir.path().join("missing.jpg");

    #[cfg(unix)]
    let (bucket1_paths, unreadable_paths, expected_skipped) = {
        let hl_a = dir.write("hl_a.jpg", &[1u8; 1024]);
        let hl_b = dir.path().join("hl_b.jpg");
        fs::hard_link(&hl_a, &hl_b).unwrap();
        let other_1024 = dir.write("other_1024.jpg", &[2u8; 1024]);
        (
            vec![hl_a.clone(), hl_b.clone(), other_1024],
            vec![hl_a, hl_b],
            4usize,
        )
    };

    #[cfg(not(unix))]
    let (bucket1_paths, unreadable_paths, expected_skipped) = {
        let bad_1024 = dir.write("bad_1024.jpg", &[1u8; 1024]);
        let other_1024 = dir.write("other_1024.jpg", &[2u8; 1024]);
        (
            vec![bad_1024.clone(), other_1024],
            vec![bad_1024],
            3usize,
        )
    };

    let short_a = dir.write("short_a.jpg", &[3u8; 2048]);
    let short_b = dir.write("short_b.jpg", &[3u8; 2048]);
    let ok_payload = patterned_bytes(3072, 47);
    let ok_a = dir.write("ok_a.jpg", &ok_payload);
    let ok_b = dir.write("ok_b.jpg", &ok_payload);

    let mut candidates = vec![missing];
    candidates.extend(bucket1_paths);
    candidates.extend([short_a.clone(), short_b, ok_a, ok_b]);

    let cancel = AtomicBool::new(false);
    let (tx, _rx) = mpsc::channel();
    let reader = |p: &Path, off: u64, len: usize| {
        if unreadable_paths.iter().any(|u| u == p) {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied"));
        }
        if p == short_a {
            return Ok(vec![0u8; 10]);
        }
        super::read_chunk_at(p, off, len)
    };

    let summary = super::find_exact_duplicates_with(
        &candidates,
        Some(dir.path()),
        82,
        &cancel,
        &tx,
        &reader,
    );

    assert_eq!(summary.outcome, DuplicateScanOutcome::Completed);
    assert_eq!(summary.groups.len(), 1);
    assert_eq!(summary.skipped_files, expected_skipped);
}

#[test]
fn scanned_groups_record_modification_times_for_every_member() {
    let dir = TestDir::new("recorded-mtime");
    let payload = patterned_bytes(2048, 53);
    let candidates = vec![
        dir.write("a.jpg", &payload),
        dir.write("b.jpg", &payload),
        dir.write("z1.jpg", b""),
        dir.write("z2.jpg", b""),
    ];

    let (summary, _) = run_scan(&candidates, Some(dir.path()), 83, false);
    assert_eq!(summary.groups.len(), 2);
    for group in &summary.groups {
        for member in &group.members {
            let expected = fs::symlink_metadata(member).unwrap().modified().unwrap();
            assert_eq!(group.recorded_modified.get(member), Some(&expected));
        }
    }
}
