use super::*;
use rust_feh::types::DuplicateScanOutcome;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rust-feh-inventory-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn image(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        image::RgbaImage::from_pixel(12, 8, image::Rgba([25, 50, 75, 255]))
            .save(&path)
            .unwrap();
        path
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn app(dir: &Path, paths: &[PathBuf]) -> RustFehApp {
    // Construct the actual production App without startup disk I/O or a display.
    let mut app = RustFehApp::new(
        String::new(),
        false,
        ToolCapabilities {
            feh_available: false,
            magick_available: false,
            magick_binary: None,
            magick_cache_available: false,
            magick_cache_ready: false,
        },
        (
            WindowPreferences::default(),
            FehLaunchList::default(),
            ActionPrefs::default(),
        ),
    );
    app.current_dir = Some(dir.to_path_buf());
    app.action_prefs_file = dir.join("action-prefs.json");
    app.images = paths.iter().cloned().map(ImageEntry::new).collect();
    app.scan_inventory = Some(ScanInventory::from_entries(&app.images, 7, true));
    app
}

fn processed(source: &Path, dest: &Path) -> ProcessedResult {
    ProcessedResult {
        source_path: source.to_path_buf(),
        dest_path: dest.to_path_buf(),
        operation: ImageOperation::Convert {
            target_format: "png".into(),
            quality: None,
        },
        cache_iri: None,
        was_cache_hit: false,
        materialized_for_fast: None,
    }
}

fn render_tree(app: &mut RustFehApp) -> Vec<PathBuf> {
    let context = egui::Context::default();
    let root = app.current_dir.clone();
    let _ = context.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            app.render_tree_image_list(ui, root.as_deref(), 300.0, 20.0);
        });
    });
    app.tree_rows_cache
        .iter()
        .filter_map(|row| row.entry_index)
        .map(|index| app.images[index].path.clone())
        .collect()
}

fn assert_inventory(app: &RustFehApp) {
    assert_eq!(
        app.scan_inventory.as_ref().unwrap(),
        &ScanInventory::from_entries(&app.images, 7, true)
    );
}

#[test]
fn processed_add_refreshes_warm_list() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let output = f.image("b.png");
    let mut app = app(&f.0, std::slice::from_ref(&source));
    assert_eq!(app.compute_list_indices(), (1, vec![0]));
    app.tools_on_processed(processed(&source, &output));
    assert_eq!(app.compute_list_indices(), (2, vec![0, 1]));
    assert_inventory(&app);
}

#[test]
fn processed_add_refreshes_actual_tree_frame() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let output = f.image("b.png");
    let mut app = app(&f.0, std::slice::from_ref(&source));
    assert_eq!(render_tree(&mut app), vec![source.clone()]);
    app.tools_on_processed(processed(&source, &output));
    assert_eq!(render_tree(&mut app), vec![source, output]);
}

#[test]
fn optimized_add_refreshes_both_caches() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let output = f.image("b.png");
    let mut app = app(&f.0, std::slice::from_ref(&source));
    assert_eq!(app.compute_list_indices(), (1, vec![0]));
    assert_eq!(render_tree(&mut app), vec![source.clone()]);
    app.tools_finish_prepare_fast(vec![output.clone()], f.0.clone());
    assert_eq!(app.compute_list_indices(), (2, vec![0, 1]));
    assert_eq!(render_tree(&mut app), vec![source, output]);
    assert_inventory(&app);
    assert_eq!(app.images[1].asset_status, AssetStatus::Optimized);
}

#[test]
fn derived_action_refreshes_list_tree_and_inventory() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let output = f.0.join("b.png");
    let mut app = app(&f.0, std::slice::from_ref(&source));
    assert_eq!(app.compute_list_indices(), (1, vec![0]));
    assert_eq!(render_tree(&mut app), vec![source.clone()]);
    app.run_derived_action(
        ContextAction::ResizeCopy,
        &source,
        &ProcessOptions {
            width: Some(6),
            height: Some(4),
            output_path: Some(output.clone()),
            ..ProcessOptions::default()
        },
    );
    assert_eq!(image::image_dimensions(&output).unwrap(), (6, 4));
    assert_eq!(app.compute_list_indices(), (2, vec![0, 1]));
    assert_eq!(render_tree(&mut app), vec![source, output]);
    assert_inventory(&app);
}

#[test]
fn moved_selection_advances_and_inventory_matches_tree() {
    let f = Fixture::new();
    let first = f.image("a.png");
    let second = f.image("b.png");
    let mut app = app(&f.0, &[first.clone(), second.clone()]);
    app.selected = Some(first.clone());
    assert_eq!(render_tree(&mut app), vec![first.clone(), second.clone()]);
    app.advance_stage_after_move(&first);
    assert_eq!(app.selected, Some(second.clone()));
    assert_eq!(app.compute_list_indices(), (1, vec![0]));
    assert_eq!(render_tree(&mut app), vec![second]);
    assert_inventory(&app);
}

#[test]
fn moving_unselected_entry_preserves_selection_and_recounts_converted() {
    let f = Fixture::new();
    let first = f.image("a.png");
    let second = f.image("b.png");
    let mut app = app(&f.0, &[first.clone(), second.clone()]);
    app.images[1].status = rust_feh::types::FileStatus::Converted;
    app.scan_inventory = Some(ScanInventory::from_entries(&app.images, 7, true));
    app.selected = Some(first.clone());
    app.advance_stage_after_move(&second);
    assert_eq!(app.selected, Some(first));
    assert_inventory(&app);
}

#[test]
fn updating_existing_entry_invalidates_revision_without_duplicates() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let mut app = app(&f.0, std::slice::from_ref(&source));
    app.images_revision = u64::MAX;
    app.compute_list_indices();
    render_tree(&mut app);
    app.tools_on_processed(processed(&source, &source));
    assert_eq!(app.images_revision, 0);
    assert_eq!(app.images.len(), 1);
    assert_eq!(app.images[0].asset_status, AssetStatus::Processed);
    assert_eq!(app.compute_list_indices(), (1, vec![0]));
    assert_eq!(render_tree(&mut app), vec![source]);
    assert_inventory(&app);
}

#[test]
fn moving_final_entry_clears_selection_and_counts() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let mut app = app(&f.0, std::slice::from_ref(&source));
    app.selected = Some(source.clone());
    app.advance_stage_after_move(&source);
    assert_eq!(app.selected, None);
    assert_eq!(app.compute_list_indices(), (0, vec![]));
    assert!(render_tree(&mut app).is_empty());
    assert_inventory(&app);
}

#[test]
fn quarantine_dialog_cancel_has_no_side_effects() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let mut app = app(&f.0, std::slice::from_ref(&source));
    let (tx, rx) = mpsc::channel();
    app.pending_dialog = Some(PendingFileDialog {
        target: DialogTarget::QuarantineFolder,
        rx,
    });
    assert!(!app.can_open_file_dialog());
    app.poll_file_dialog();
    assert!(!app.can_open_file_dialog());

    tx.send(None).unwrap();
    app.poll_file_dialog();
    assert!(app.can_open_file_dialog());
    assert_eq!(
        app.action_prefs.quarantine_mode,
        QuarantineMode::DefaultSubfolder
    );
    assert_eq!(app.action_prefs.last_destination, None);
    assert!(!app.action_prefs_file.exists());
}

#[test]
fn quarantine_dialog_selection_updates_mode_and_persists_prefs() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let custom_dir = f.0.join("custom-quarantine");
    std::fs::create_dir_all(&custom_dir).unwrap();
    let mut app = app(&f.0, std::slice::from_ref(&source));
    let ordinary_destination = f.0.join("ordinary-moves");
    app.action_prefs.last_destination = Some(ordinary_destination.clone());
    let (tx, rx) = mpsc::channel();
    app.pending_dialog = Some(PendingFileDialog {
        target: DialogTarget::QuarantineFolder,
        rx,
    });

    tx.send(Some(custom_dir.clone())).unwrap();
    app.poll_file_dialog();
    assert!(app.can_open_file_dialog());
    assert_eq!(
        app.action_prefs.quarantine_mode,
        QuarantineMode::CustomDir(custom_dir.clone())
    );
    let saved = rust_feh::ui_logic::load_action_prefs_from(&app.action_prefs_file);
    assert_eq!(
        saved.quarantine_mode,
        QuarantineMode::CustomDir(custom_dir)
    );
    assert_eq!(saved.last_destination, Some(ordinary_destination));
    assert_eq!(app.current_dir.as_deref(), Some(f.0.as_path()));
    app.set_quarantine_mode(QuarantineMode::DefaultSubfolder);
    assert_eq!(
        rust_feh::ui_logic::load_action_prefs_from(&app.action_prefs_file).quarantine_mode,
        QuarantineMode::DefaultSubfolder
    );
}

#[test]
fn starting_duplicate_scan_opens_the_results_window() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let mut app = app(&f.0, &[source]);

    app.start_duplicate_scan();

    let job = app.duplicates.job.as_ref().unwrap();
    while let DuplicateScanMsg::Progress { .. } =
        job.rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap()
    {}
    assert!(app.detached.contains_key(&InspectorSection::Duplicates));
}

#[test]
fn save_copy_and_move_to_dialogs_apply_via_channel() {
    let f = Fixture::new();
    let first = f.image("a.png");
    let second = f.image("b.png");
    let copy_dir = f.0.join("copies");
    let move_dir = f.0.join("moved");
    std::fs::create_dir_all(&copy_dir).unwrap();
    std::fs::create_dir_all(&move_dir).unwrap();
    let mut app = app(&f.0, &[first.clone(), second.clone()]);
    app.selected = Some(first.clone());

    let (tx1, rx1) = mpsc::channel();
    app.pending_dialog = Some(PendingFileDialog {
        target: DialogTarget::SaveCopyTo {
            source: first.clone(),
        },
        rx: rx1,
    });
    tx1.send(Some(copy_dir.clone())).unwrap();
    app.poll_file_dialog();
    assert!(copy_dir.join("a.png").is_file());
    assert!(first.is_file());

    let (tx2, rx2) = mpsc::channel();
    app.pending_dialog = Some(PendingFileDialog {
        target: DialogTarget::MoveTo {
            source: first.clone(),
        },
        rx: rx2,
    });
    tx2.send(Some(move_dir.clone())).unwrap();
    app.poll_file_dialog();
    assert!(move_dir.join("a.png").is_file());
    assert!(!first.exists());
    assert_eq!(app.selected, Some(second));
}

#[test]
fn cache_root_and_passkey_dialogs_apply_via_channel() {
    let f = Fixture::new();
    let source = f.image("a.png");
    let root_dir = f.0.join("cache-root");
    let passkey_file = f.0.join("passkey.txt");
    let mut app = app(&f.0, std::slice::from_ref(&source));

    let (tx1, rx1) = mpsc::channel();
    app.pending_dialog = Some(PendingFileDialog {
        target: DialogTarget::CacheRoot,
        rx: rx1,
    });
    tx1.send(Some(root_dir.clone())).unwrap();
    app.poll_file_dialog();
    assert_eq!(app.cache_config.root, Some(root_dir));

    let (tx2, rx2) = mpsc::channel();
    app.pending_dialog = Some(PendingFileDialog {
        target: DialogTarget::CachePasskey,
        rx: rx2,
    });
    tx2.send(Some(passkey_file.clone())).unwrap();
    app.poll_file_dialog();
    assert_eq!(app.cache_config.passkey_path, Some(passkey_file));
}

fn install_manual_job(app: &mut RustFehApp, generation: u64) -> mpsc::Sender<DuplicateScanMsg> {
    app.duplicates.generation = generation;
    let (tx, rx) = mpsc::channel();
    let now = Instant::now();
    app.duplicates.job = Some(ActiveDuplicateJob {
        generation,
        target_revision: app.images_revision,
        rx,
        cancel: Arc::new(AtomicBool::new(false)),
        progress: DuplicateScanProgress {
            total_files: app.images.len(),
            ..Default::default()
        },
        started_at: now,
        last_progress_at: now,
        cancelling: false,
        detached: false,
        logged_phase: None,
    });
    tx
}

#[test]
fn cancel_keeps_the_job_and_shows_cancelling() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let mut app = app(&f.0, &[a]);
    let _tx = install_manual_job(&mut app, 1);
    app.status = "Prior status".into();

    app.cancel_duplicate_scan();

    let job = app.duplicates.job.as_ref().unwrap();
    assert!(job.cancelling);
    assert!(job.cancel.load(Ordering::Relaxed));
    assert_eq!(app.status, "Prior status");
    let text = app.duplicate_scan_status_text().unwrap();
    assert!(text.starts_with("Cancelling after the current read… last read "));
    assert!(text.ends_with("If this does not change, restart rust-feh."));
    assert!(!text.to_ascii_lowercase().contains("cancelled"));
}

#[test]
fn cancelling_disables_a_new_scan_with_the_hint() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let mut app = app(&f.0, &[a]);
    let _tx = install_manual_job(&mut app, 1);

    assert_eq!(
        app.duplicate_scan_disabled_hint(),
        "An exact duplicate scan is in progress"
    );

    app.cancel_duplicate_scan();

    assert!(!app.can_start_duplicate_scan());
    assert_eq!(
        app.duplicate_scan_disabled_hint(),
        "Waiting for the cancelled scan to stop"
    );
}

#[test]
fn cancelled_outcome_publishes_no_groups_and_says_cancelled() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let b = f.image("b.png");
    let mut app = app(&f.0, &[a.clone(), b.clone()]);
    let tx = install_manual_job(&mut app, 1);
    app.cancel_duplicate_scan();

    tx.send(DuplicateScanMsg::Complete {
        generation: 1,
        summary: DuplicateScanSummary {
            total_candidates: 5,
            checked_files: 5,
            groups: vec![DuplicateGroup {
                byte_len: 1024,
                members: vec![a, b],
                ..Default::default()
            }],
            warnings: Vec::new(),
            outcome: DuplicateScanOutcome::Cancelled,
            bytes_read: 4096,
            skipped_files: 0,
        },
    })
    .unwrap();
    app.poll_duplicate_job(&egui::Context::default());

    assert!(app.duplicates.job.is_none());
    assert!(app.duplicates.groups.is_empty());
    assert!(app
        .status
        .starts_with("Duplicate scan cancelled (5 files checked, 4.0 KiB read, "));
    assert_eq!(app.debug_logs.last().unwrap(), &app.status);
}

#[test]
fn dropped_sender_gives_failed_status_and_log_line() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let mut app = app(&f.0, &[a]);
    let tx = install_manual_job(&mut app, 1);

    drop(tx);
    app.poll_duplicate_job(&egui::Context::default());

    assert!(app.duplicates.job.is_none());
    assert_eq!(
        app.status,
        "Duplicate scan failed: the scan stopped without reporting a result"
    );
    assert_eq!(app.debug_logs.last().unwrap(), &app.status);
}

#[test]
fn completed_outcome_shows_groups_and_logs_once() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let b = f.image("b.png");
    let mut app = app(&f.0, &[a.clone(), b.clone()]);
    let tx = install_manual_job(&mut app, 1);

    tx.send(DuplicateScanMsg::Complete {
        generation: 1,
        summary: DuplicateScanSummary {
            total_candidates: 2,
            checked_files: 2,
            groups: vec![DuplicateGroup {
                byte_len: 1024,
                members: vec![a, b],
                ..Default::default()
            }],
            warnings: Vec::new(),
            outcome: DuplicateScanOutcome::Completed,
            bytes_read: 2048,
            skipped_files: 0,
        },
    })
    .unwrap();
    app.poll_duplicate_job(&egui::Context::default());

    assert_eq!(app.duplicates.groups.len(), 1);
    assert!(app
        .status
        .starts_with("Found 1 exact duplicate group(s) (2 files checked, 2.0 KiB read, 0 skipped, "));
    assert_eq!(
        app.debug_logs
            .iter()
            .filter(|l| l.starts_with("Found 1 exact duplicate group(s)"))
            .count(),
        1
    );
}

#[test]
fn panel_and_session_status_show_the_same_text() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let b = f.image("b.png");
    let mut app = app(&f.0, &[a, b]);
    let tx = install_manual_job(&mut app, 1);

    tx.send(DuplicateScanMsg::Progress {
        generation: 1,
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Prefix,
            checked_files: 2,
            total_files: 2,
            bytes_read: 8192,
            groups_found: 1,
            skipped_files: 0,
        },
    })
    .unwrap();
    let ctx = egui::Context::default();
    app.poll_duplicate_job(&ctx);

    let expected = app.duplicate_scan_status_text().unwrap();
    assert!(app.status_text_for_copy().contains(&expected));

    let _ = ctx.run(egui::RawInput::default(), |egui_ctx| {
        egui::CentralPanel::default().show(egui_ctx, |ui| {
            app.render_duplicates_body(ui);
            app.render_session_status_body(ui, egui_ctx, 2, 2, 0.0);
        });
    });

    assert_eq!(app.duplicate_scan_status_text().unwrap(), expected);
}

#[test]
fn phase_changes_are_logged_once_each() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let b = f.image("b.png");
    let mut app = app(&f.0, &[a, b]);
    let tx = install_manual_job(&mut app, 1);
    app.debug_logs.clear();
    let ctx = egui::Context::default();

    for phase in [
        DuplicateScanPhase::Metadata,
        DuplicateScanPhase::Metadata,
        DuplicateScanPhase::Prefix,
        DuplicateScanPhase::Prefix,
        DuplicateScanPhase::Contents,
        DuplicateScanPhase::Contents,
    ] {
        tx.send(DuplicateScanMsg::Progress {
            generation: 1,
            progress: DuplicateScanProgress {
                phase,
                checked_files: 1,
                total_files: 2,
                bytes_read: 1024,
                groups_found: 0,
                skipped_files: 0,
            },
        })
        .unwrap();
        app.poll_duplicate_job(&ctx);
    }

    tx.send(DuplicateScanMsg::Complete {
        generation: 1,
        summary: DuplicateScanSummary {
            total_candidates: 2,
            checked_files: 2,
            groups: Vec::new(),
            warnings: Vec::new(),
            outcome: DuplicateScanOutcome::Completed,
            bytes_read: 1024,
            skipped_files: 0,
        },
    })
    .unwrap();
    app.poll_duplicate_job(&ctx);

    assert_eq!(app.debug_logs.len(), 4);
    assert_eq!(app.debug_logs[0], "Duplicate scan: checking file metadata");
    assert_eq!(app.debug_logs[1], "Duplicate scan: comparing file starts");
    assert_eq!(app.debug_logs[2], "Duplicate scan: comparing file contents");
    assert!(app.debug_logs[3].starts_with("No exact duplicates found ("));
    assert_eq!(app.debug_logs[3], app.status);
}

#[test]
fn stalled_read_grows_time_since_last_read() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let mut app = app(&f.0, &[a]);
    let tx = install_manual_job(&mut app, 1);

    tx.send(DuplicateScanMsg::Progress {
        generation: 1,
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Prefix,
            checked_files: 1,
            total_files: 1,
            bytes_read: 4096,
            groups_found: 0,
            skipped_files: 0,
        },
    })
    .unwrap();
    app.poll_duplicate_job(&egui::Context::default());
    let t0 = app.duplicate_scan_status_text().unwrap();

    app.duplicates.job.as_mut().unwrap().last_progress_at =
        Instant::now() - std::time::Duration::from_secs(15);

    let t1 = app.duplicate_scan_status_text().unwrap();
    assert_ne!(t1, t0);
    assert!(t1.contains("4.0 KiB read"));
    assert!(t1.contains("last read 15s ago") || t1.contains("last read 16s ago"));
}

#[test]
fn late_result_from_an_old_folder_is_discarded() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let b = f.image("b.png");
    let mut app = app(&f.0, &[a.clone(), b.clone()]);
    let tx = install_manual_job(&mut app, 1);
    app.debug_logs.clear();

    app.cancel_and_clear_duplicates();
    app.status = "Folder B ready".into();
    app.duplicates.groups.clear();

    tx.send(DuplicateScanMsg::Complete {
        generation: 1,
        summary: DuplicateScanSummary {
            total_candidates: 2,
            checked_files: 2,
            groups: vec![DuplicateGroup {
                byte_len: 1024,
                members: vec![a, b],
                ..Default::default()
            }],
            warnings: Vec::new(),
            outcome: DuplicateScanOutcome::Completed,
            bytes_read: 2048,
            skipped_files: 0,
        },
    })
    .unwrap();
    app.poll_duplicate_job(&egui::Context::default());

    assert!(app.duplicates.job.is_none());
    assert!(app.duplicates.groups.is_empty());
    assert_eq!(app.status, "Folder B ready");
    assert_eq!(
        app.debug_logs
            .iter()
            .filter(|l| l.starts_with("Found 1 exact duplicate group(s)"))
            .count(),
        1
    );
}

#[test]
fn detached_job_keeps_new_scan_disabled_until_it_stops() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let mut app = app(&f.0, &[a]);
    let tx = install_manual_job(&mut app, 1);

    app.cancel_and_clear_duplicates();

    assert!(app.duplicates.job.is_some());
    assert!(!app.can_start_duplicate_scan());
    assert_eq!(
        app.duplicate_scan_disabled_hint(),
        "Waiting for the previous folder's scan to stop"
    );

    drop(tx);
    app.poll_duplicate_job(&egui::Context::default());

    assert!(app.can_start_duplicate_scan());
}

#[test]
fn folder_change_during_cancel_shows_clean_state() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let mut app = app(&f.0, &[a]);
    let _tx = install_manual_job(&mut app, 1);

    app.cancel_duplicate_scan();
    app.cancel_and_clear_duplicates();
    app.status = "Opened new folder".into();

    assert!(app.duplicate_scan_status_text().is_none());
    assert!(app.duplicates.groups.is_empty());
    assert_eq!(app.status, "Opened new folder");
}

#[test]
fn other_status_messages_survive_a_running_scan() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let mut app = app(&f.0, &[a]);
    let tx = install_manual_job(&mut app, 1);
    app.status = "Renamed 4 files".into();
    let ctx = egui::Context::default();

    for phase in [
        DuplicateScanPhase::Metadata,
        DuplicateScanPhase::Prefix,
        DuplicateScanPhase::Contents,
    ] {
        tx.send(DuplicateScanMsg::Progress {
            generation: 1,
            progress: DuplicateScanProgress {
                phase,
                checked_files: 1,
                total_files: 1,
                bytes_read: 512,
                groups_found: 0,
                skipped_files: 0,
            },
        })
        .unwrap();
        app.poll_duplicate_job(&ctx);

        assert_eq!(app.status, "Renamed 4 files");
        assert!(app.duplicate_scan_status_text().is_some());
        assert!(app.status_text_for_copy().contains("Renamed 4 files"));
    }
}

#[test]
fn detached_job_shows_no_scan_text() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let mut app = app(&f.0, &[a]);
    let tx = install_manual_job(&mut app, 1);

    tx.send(DuplicateScanMsg::Progress {
        generation: 1,
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Prefix,
            checked_files: 1,
            total_files: 1,
            bytes_read: 1024,
            groups_found: 0,
            skipped_files: 0,
        },
    })
    .unwrap();
    app.poll_duplicate_job(&egui::Context::default());
    assert!(app.duplicate_scan_status_text().is_some());

    app.cancel_and_clear_duplicates();

    assert!(app.duplicate_scan_status_text().is_none());
    assert!(!app.status_text_for_copy().contains("Comparing file starts"));
}

#[test]
fn failed_reads_reset_time_since_last_read() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let mut app = app(&f.0, &[a]);
    let tx = install_manual_job(&mut app, 1);
    let ctx = egui::Context::default();

    tx.send(DuplicateScanMsg::Progress {
        generation: 1,
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Prefix,
            checked_files: 1,
            total_files: 2,
            bytes_read: 4096,
            groups_found: 0,
            skipped_files: 0,
        },
    })
    .unwrap();
    app.poll_duplicate_job(&ctx);

    app.duplicates.job.as_mut().unwrap().last_progress_at =
        Instant::now() - std::time::Duration::from_secs(30);

    tx.send(DuplicateScanMsg::Progress {
        generation: 1,
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Prefix,
            checked_files: 1,
            total_files: 2,
            bytes_read: 4096,
            groups_found: 0,
            skipped_files: 2,
        },
    })
    .unwrap();
    app.poll_duplicate_job(&ctx);

    assert!(
        app.duplicates
            .job
            .as_ref()
            .unwrap()
            .last_progress_at
            .elapsed()
            < std::time::Duration::from_secs(5)
    );
}

#[test]
fn completed_with_changed_file_list_gives_failed_status() {
    let f = Fixture::new();
    let a = f.image("a.png");
    let b = f.image("b.png");
    let mut app = app(&f.0, &[a.clone(), b.clone()]);
    let tx = install_manual_job(&mut app, 1);
    app.images_revision += 1;

    tx.send(DuplicateScanMsg::Complete {
        generation: 1,
        summary: DuplicateScanSummary {
            total_candidates: 2,
            checked_files: 2,
            groups: vec![DuplicateGroup {
                byte_len: 1024,
                members: vec![a, b],
                ..Default::default()
            }],
            warnings: Vec::new(),
            outcome: DuplicateScanOutcome::Completed,
            bytes_read: 2048,
            skipped_files: 0,
        },
    })
    .unwrap();
    app.poll_duplicate_job(&egui::Context::default());

    assert!(app.duplicates.groups.is_empty());
    assert_eq!(
        app.status,
        "Duplicate scan failed: the folder contents changed during the scan; scan again"
    );
}

#[test]
fn local_folder_quickstart_walkthrough_end_to_end() {
    let f = Fixture::new();
    let keep = f.0.join("keep.png");
    let extra_touched = f.0.join("sub1/extra_touched.png");
    let extra_rewritten = f.0.join("sub2/extra_rewritten.png");
    let other_same_size = f.0.join("other_same_size.png");
    std::fs::create_dir_all(extra_touched.parent().unwrap()).unwrap();
    std::fs::create_dir_all(extra_rewritten.parent().unwrap()).unwrap();

    let payload: Vec<u8> = (0..(24 * 1024)).map(|i| ((i * 31 + 7) % 251) as u8).collect();
    let mut different_tail = payload.clone();
    different_tail[20 * 1024] ^= 0xff;
    std::fs::write(&keep, &payload).unwrap();
    std::fs::write(&extra_touched, &payload).unwrap();
    std::fs::write(&extra_rewritten, &payload).unwrap();
    std::fs::write(&other_same_size, &different_tail).unwrap();

    let paths = vec![
        keep.clone(),
        extra_touched.clone(),
        extra_rewritten.clone(),
        other_same_size,
    ];
    let mut app = app(&f.0, &paths);
    app.debug_logs.clear();
    let ctx = egui::Context::default();

    app.start_duplicate_scan();
    let mut observed_live_statuses = Vec::new();
    while app.duplicates.job.is_some() {
        app.poll_duplicate_job(&ctx);
        if let Some(live) = app.duplicate_scan_status_text() {
            if observed_live_statuses.last() != Some(&live) {
                observed_live_statuses.push(live);
            }
        }
        std::thread::yield_now();
    }
    eprintln!("WALKTHROUGH_COMPLETED_STATUS={}", app.status);
    for (idx, line) in app.debug_logs.iter().enumerate() {
        eprintln!("WALKTHROUGH_LOG[{idx}]={line}");
    }
    assert_eq!(app.duplicates.groups.len(), 1);
    assert!(app.status.starts_with("Found 1 exact duplicate group(s)"));

    let orig_mtime = std::fs::symlink_metadata(&extra_touched)
        .unwrap()
        .modified()
        .unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&extra_touched)
        .unwrap()
        .set_modified(orig_mtime + std::time::Duration::from_secs(10))
        .unwrap();

    let mut rewritten_bytes = payload.clone();
    rewritten_bytes[0] ^= 0xff;
    std::fs::write(&extra_rewritten, &rewritten_bytes).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&extra_rewritten)
        .unwrap()
        .set_modified(orig_mtime + std::time::Duration::from_secs(20))
        .unwrap();

    app.quarantine_duplicate_group(0);
    eprintln!("WALKTHROUGH_QUARANTINE_STATUS={}", app.status);
    for (idx, line) in app.debug_logs.iter().enumerate() {
        eprintln!("WALKTHROUGH_AFTER_QUARANTINE_LOG[{idx}]={line}");
    }

    assert!(!extra_touched.exists());
    assert!(f.0.join("duplicates/extra_touched.png").is_file());
    assert!(extra_rewritten.is_file());
    assert_eq!(std::fs::read(&extra_rewritten).unwrap(), rewritten_bytes);
    assert_eq!(
        app.status,
        "Quarantine: 1 moved, 1 skipped or blocked (see Activity log)"
    );
}
