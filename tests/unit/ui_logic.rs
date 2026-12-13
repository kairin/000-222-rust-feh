// SPDX-License-Identifier: MIT
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use rust_feh::types::{
    AssetStatus, DuplicateGroup, DuplicateScanOutcome, DuplicateScanPhase, DuplicateScanProgress,
    FehLaunchEntry, FehLaunchList, ImageEntry, OutputPolicy, SortMode, StageState,
    WindowPreferences, WindowSizePreset,
};
use rust_feh::ui_logic::{
    active_duplicate_path_set, add_or_update_asset_in_inventory, aggregate_batch_results,
    build_entry_filelist, compute_output_path, copy_image_to_clipboard, crop_preview_pixels,
    decide_duplicate_scan_end, decode_image_to_rgba, default_keep_for_group,
    duplicate_group_spawn_command, duplicate_scan_phase_log_line, duplicate_scan_status_line,
    entry_is_launchable, expand_rename_pattern, feh_duplicate_group_filelist_path,
    format_byte_size, format_scan_duration, list_indices, list_indices_with_duplicates,
    list_subfolders, load_launch_list, load_window_prefs, process_actions_enabled_for_selection,
    save_launch_list, save_window_prefs, stage_preview_status, tree_visible_rows,
    tree_visible_rows_with_duplicates, write_feh_filelist_to, DuplicateScanEndDecision,
    DuplicateScanJobState, DuplicateScanStatusView, InspectorSection, PanelContext, PanelPin,
    TreeRowKind,
};

static HOME_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn idle_preview_prompts_for_selection_instead_of_claiming_loading() {
    assert_eq!(
        stage_preview_status(&StageState::Idle, None),
        "Select an image to preview"
    );
}

#[test]
fn process_actions_require_decodable_selected_original() {
    assert!(process_actions_enabled_for_selection(
        Some(Path::new("/images/good.png")),
        Some(Path::new("/images/good.png")),
        &StageState::Ready {
            width: 32,
            height: 32
        }
    ));
    assert!(!process_actions_enabled_for_selection(
        Some(Path::new("/images/bad.jpg")),
        Some(Path::new("/images/bad.jpg")),
        &StageState::Failed {
            reason: "unsupported bytes".into()
        }
    ));
    assert!(!process_actions_enabled_for_selection(
        Some(Path::new("/images/next.png")),
        Some(Path::new("/images/previous.png")),
        &StageState::Ready {
            width: 32,
            height: 32
        }
    ));
    assert!(!process_actions_enabled_for_selection(
        Some(Path::new("/images/good.png")),
        Some(Path::new("/images/good.png")),
        &StageState::Loading
    ));
}

#[test]
fn compute_output_path_subfolder() {
    let src = PathBuf::from("/tmp/photos/vacation.jpg");
    let p = compute_output_path(
        &src,
        "_resized",
        "jpg",
        &OutputPolicy::NewSubfolder {
            name: "processed".into(),
        },
    )
    .unwrap();
    assert!(p.ends_with("processed/vacation_resized.jpg"));
}

#[test]
fn compute_output_path_suffixed() {
    let src = PathBuf::from("/tmp/a.png");
    let p = compute_output_path(
        &src,
        "",
        "png",
        &OutputPolicy::SuffixedSibling {
            suffix: "_out".into(),
        },
    )
    .unwrap();
    assert!(p.ends_with("a_out.png"));
}

#[test]
fn expand_rename_counter_and_date() {
    let sources = vec![
        PathBuf::from("/tmp/a.jpg"),
        PathBuf::from("/tmp/b.jpg"),
    ];
    let pairs = expand_rename_pattern("trip-{counter:03}", &sources, 1).unwrap();
    assert_eq!(pairs[0].1, "trip-001.jpg");
    assert_eq!(pairs[1].1, "trip-002.jpg");
}

#[test]
fn expand_rename_collision_fails() {
    let sources = vec![
        PathBuf::from("/tmp/a.jpg"),
        PathBuf::from("/tmp/b.jpg"),
    ];
    assert!(expand_rename_pattern("same", &sources, 1).is_err());
}

#[test]
fn crop_preview_pixels_dimensions() {
    let dir = std::env::temp_dir().join(format!("rust-feh-crop-prev-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("src.png");
    let img = image::RgbaImage::from_pixel(100, 80, image::Rgba([0, 128, 255, 255]));
    img.save(&path).unwrap();

    let px = crop_preview_pixels(&path, "40x30+10+5", 256).unwrap();
    assert_eq!(px.width, 40);
    assert_eq!(px.height, 30);
    assert_eq!(px.rgba.len(), 40 * 30 * 4);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn aggregate_batch_results_counts() {
    use rust_feh::types::{ImageOperation, ProcessedResult};
    let ok = ProcessedResult {
        source_path: PathBuf::from("/a.jpg"),
        dest_path: PathBuf::from("/b.jpg"),
        operation: ImageOperation::Convert {
            target_format: "jpg".into(),
            quality: Some(90),
        },
        cache_iri: None,
        was_cache_hit: false,
        materialized_for_fast: None,
    };
    let results = vec![Ok(ok), Err("skip".into())];
    let summary = aggregate_batch_results(&results);
    assert_eq!(summary.total, 2);
    assert_eq!(summary.succeeded, 1);
    assert_eq!(summary.failed, 1);
}

#[test]
fn inventory_add_processed() {
    let mut images = vec![ImageEntry::new(PathBuf::from("/tmp/x.jpg"))];
    add_or_update_asset_in_inventory(
        &mut images,
        PathBuf::from("/tmp/y.jpg"),
        AssetStatus::Processed,
    );
    assert_eq!(images.len(), 2);
    assert_eq!(images[1].asset_status, AssetStatus::Processed);
}

fn temp_test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rust-feh-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn launch_entry(folder: Option<PathBuf>) -> FehLaunchEntry {
    FehLaunchEntry {
        id: "entry-1".into(),
        label: Some("Work".into()),
        folder_path: folder,
        created_at: 42,
    }
}

#[test]
fn test_launch_list_roundtrip() {
    let _guard = HOME_LOCK.lock().unwrap();
    let home = temp_test_dir("launch-roundtrip");
    std::env::set_var("HOME", &home);

    let list = FehLaunchList {
        version: 1,
        entries: vec![launch_entry(Some(home.join("photos")))],
    };
    save_launch_list(&list).unwrap();
    assert_eq!(load_launch_list(), list);

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn test_launch_list_empty_load() {
    let _guard = HOME_LOCK.lock().unwrap();
    let home = temp_test_dir("launch-empty");
    std::env::set_var("HOME", &home);

    assert_eq!(load_launch_list(), FehLaunchList::default());

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn test_launch_list_corrupt_json() {
    let _guard = HOME_LOCK.lock().unwrap();
    let home = temp_test_dir("launch-corrupt");
    std::env::set_var("HOME", &home);
    let config = home.join(".config/rust-feh");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("launch-entries.json"), b"not-json").unwrap();

    assert_eq!(load_launch_list(), FehLaunchList::default());

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn window_prefs_round_trip() {
    let _guard = HOME_LOCK.lock().unwrap();
    let home = temp_test_dir("window-prefs-roundtrip");
    std::env::set_var("HOME", &home);

    let prefs = WindowPreferences {
        version: 1,
        preset: WindowSizePreset::Large,
        resizable: false,
    };
    save_window_prefs(&prefs).unwrap();
    assert_eq!(load_window_prefs(), prefs);

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn window_prefs_missing_returns_default() {
    let _guard = HOME_LOCK.lock().unwrap();
    let home = temp_test_dir("window-prefs-missing");
    std::env::set_var("HOME", &home);

    assert_eq!(load_window_prefs(), WindowPreferences::default());

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn window_prefs_corrupt_returns_default() {
    let _guard = HOME_LOCK.lock().unwrap();
    let home = temp_test_dir("window-prefs-corrupt");
    std::env::set_var("HOME", &home);
    let config = home.join(".config/rust-feh");
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("window-prefs.json"), b"not-json").unwrap();

    assert_eq!(load_window_prefs(), WindowPreferences::default());

    let _ = fs::remove_dir_all(&home);
}

#[test]
fn test_decode_image_to_rgba_known_png() {
    let mut img = image::RgbaImage::new(2, 1);
    img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
    img.put_pixel(1, 0, image::Rgba([0, 255, 0, 128]));
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
        .unwrap();

    let (width, height, rgba) = decode_image_to_rgba(&bytes).unwrap();
    assert_eq!((width, height), (2, 1));
    assert_eq!(rgba.len(), 2 * 4);
}

#[test]
fn test_clipboard_missing_file_error() {
    let err = copy_image_to_clipboard(&PathBuf::from("/definitely/missing/rust-feh.png")).unwrap_err();
    assert!(err.starts_with("Failed to read image:"));
}

#[test]
fn test_clipboard_non_image_error() {
    let dir = temp_test_dir("clipboard-non-image");
    let path = dir.join("not-image.txt");
    fs::write(&path, b"not an image").unwrap();

    let err = copy_image_to_clipboard(&path).unwrap_err();
    assert!(err.starts_with("Failed to decode image:"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn list_subfolders_returns_sorted_dirs_only() {
    let dir = temp_test_dir("list-subfolders");
    fs::create_dir_all(dir.join("b_sub")).unwrap();
    fs::create_dir_all(dir.join("a_sub")).unwrap();
    fs::write(dir.join("not_a_dir.txt"), b"x").unwrap();

    let subs = list_subfolders(&dir);
    assert_eq!(subs, vec![dir.join("a_sub"), dir.join("b_sub")]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn list_subfolders_missing_dir_is_empty() {
    let missing = PathBuf::from("/definitely/missing/rust-feh-list-subfolders");
    assert!(list_subfolders(&missing).is_empty());
}

#[test]
fn test_entry_filelist_and_launchability() {
    let dir = temp_test_dir("entry-filelist");
    let other = temp_test_dir("entry-filelist-other");
    let img_a = dir.join("a.png");
    let img_b = dir.join("b.jpg");
    let img_other = other.join("c.png");
    fs::write(&img_a, b"a").unwrap();
    fs::write(&img_b, b"b").unwrap();
    fs::write(&img_other, b"c").unwrap();
    let entry = launch_entry(Some(dir.clone()));

    let paths = build_entry_filelist(&entry);
    assert_eq!(paths, vec![img_a.clone(), img_b.clone()]);
    let state = entry_is_launchable(&entry, true);
    assert!(state.launchable);
    assert_eq!(state.status, "Ready");

    let filelist = dir.join("filelist.txt");
    assert_eq!(write_feh_filelist_to(&filelist, &paths).unwrap(), 2);
    let filelist_text = fs::read_to_string(filelist).unwrap();
    assert!(filelist_text.contains(&img_a.display().to_string()));
    assert!(filelist_text.contains(&img_b.display().to_string()));

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&other);
}

#[test]
fn test_entry_launchability_missing_empty_unassigned_and_feh() {
    let dir = temp_test_dir("entry-empty");
    let image_dir = temp_test_dir("entry-images");
    let img = image_dir.join("a.png");
    fs::write(&img, b"a").unwrap();

    let unassigned = launch_entry(None);
    assert_eq!(entry_is_launchable(&unassigned, true).status, "Select a folder");

    let missing = launch_entry(Some(dir.join("missing")));
    assert_eq!(entry_is_launchable(&missing, true).status, "Folder not found");

    let empty = launch_entry(Some(dir.clone()));
    assert!(entry_is_launchable(&empty, true).launchable);
    assert!(build_entry_filelist(&empty).is_empty());

    let unavailable = launch_entry(Some(image_dir));
    assert_eq!(
        entry_is_launchable(&unavailable, false).status,
        "feh not installed"
    );

    let _ = fs::remove_dir_all(&dir);
}


#[test]
fn panel_context_resolves_pinned_image_over_live_selection() {
    let pin = PanelPin::Image(PathBuf::from("/photos/pinned.png"));
    let ctx = PanelContext::resolve(
        Some(&pin),
        Some(Path::new("/photos/live.png")),
        Some(Path::new("/photos/other-folder")),
    );
    assert_eq!(ctx.image, Some(PathBuf::from("/photos/pinned.png")));
    assert_eq!(ctx.folder, Some(PathBuf::from("/photos")));
    assert!(ctx.pinned);
}

#[test]
fn panel_context_falls_back_to_live_selection_when_unpinned() {
    let ctx = PanelContext::resolve(
        None,
        Some(Path::new("/photos/live.png")),
        Some(Path::new("/photos")),
    );
    assert_eq!(ctx.image, Some(PathBuf::from("/photos/live.png")));
    assert_eq!(ctx.folder, Some(PathBuf::from("/photos")));
    assert!(!ctx.pinned);
}

#[test]
fn panel_context_unpinned_with_no_live_selection_is_empty() {
    let ctx = PanelContext::resolve(None, None, None);
    assert_eq!(ctx.image, None);
    assert_eq!(ctx.folder, None);
    assert!(!ctx.pinned);
}

#[test]
fn inspector_section_includes_duplicates() {
    assert_eq!(InspectorSection::ALL.len(), 8);
    assert!(InspectorSection::ALL.contains(&InspectorSection::Duplicates));
}

#[test]
fn default_keep_for_group_prefers_shortest_then_lexicographic() {
    let root = Path::new("/photos");
    let nested = vec![
        root.join("sub/a.jpg"),
        root.join("a.jpg"),
        root.join("sub/deep/a.jpg"),
    ];
    assert_eq!(
        default_keep_for_group(&nested, Some(root)),
        HashSet::from([root.join("a.jpg")])
    );

    let tie = vec![root.join("b.jpg"), root.join("a.jpg")];
    assert_eq!(
        default_keep_for_group(&tie, Some(root)),
        HashSet::from([root.join("a.jpg")])
    );
}

#[test]
fn active_duplicate_path_set_collects_all_members() {
    assert!(active_duplicate_path_set(&[]).is_empty());

    let p1 = PathBuf::from("/photos/a.jpg");
    let p2 = PathBuf::from("/photos/sub/a.jpg");
    let p3 = PathBuf::from("/photos/b.png");
    let groups = vec![
        DuplicateGroup {
            byte_len: 10,
            members: vec![p1.clone(), p2.clone()],
            keep: HashSet::from([p1.clone()]),
            ..Default::default()
        },
        DuplicateGroup {
            byte_len: 20,
            members: vec![p3.clone(), p1.clone()],
            keep: HashSet::from([p3.clone()]),
            ..Default::default()
        },
    ];
    assert_eq!(active_duplicate_path_set(&groups), HashSet::from([p1, p2, p3]));
}

#[test]
fn list_indices_with_duplicates_filters_and_sorts() {
    let root = Path::new("/photos");
    let images = vec![
        ImageEntry::new(root.join("z_dup.jpg")),
        ImageEntry::new(root.join("unique.jpg")),
        ImageEntry::new(root.join("sub/a_dup.jpg")),
        ImageEntry::new(root.join("sub/b_other_dup.jpg")),
    ];
    let dup_set = HashSet::from([
        root.join("z_dup.jpg"),
        root.join("sub/a_dup.jpg"),
        root.join("sub/b_other_dup.jpg"),
    ]);

    assert_eq!(
        list_indices_with_duplicates(&images, Some(root), "", SortMode::Name, None),
        list_indices(&images, Some(root), "", SortMode::Name)
    );
    assert_eq!(
        list_indices_with_duplicates(&images, Some(root), "dup", SortMode::Name, Some(&dup_set)),
        vec![2, 3, 0]
    );
    assert_eq!(
        list_indices_with_duplicates(&images, Some(root), "sub", SortMode::Path, Some(&dup_set)),
        vec![2, 3]
    );
}

#[test]
fn tree_visible_rows_with_duplicates_prunes_non_duplicate_folders() {
    let root = Path::new("/photos");
    let images = vec![
        ImageEntry::new(root.join("top.jpg")),
        ImageEntry::new(root.join("keep_only/x.jpg")),
        ImageEntry::new(root.join("dup_dir/a.jpg")),
    ];
    let dup_set = HashSet::from([root.join("dup_dir/a.jpg")]);
    let expanded = HashSet::from([".".to_string(), "dup_dir".to_string(), "keep_only".to_string()]);

    assert_eq!(
        tree_visible_rows_with_duplicates(&images, Some(root), "", SortMode::Path, &expanded, 0, None),
        tree_visible_rows(&images, Some(root), "", SortMode::Path, &expanded, 0)
    );

    let rows = tree_visible_rows_with_duplicates(
        &images,
        Some(root),
        "",
        SortMode::Path,
        &expanded,
        0,
        Some(&dup_set),
    );
    let folders: Vec<&str> = rows
        .iter()
        .filter(|r| r.kind == TreeRowKind::Folder)
        .map(|r| r.folder_path.as_str())
        .collect();
    let files: Vec<Option<usize>> = rows
        .iter()
        .filter(|r| r.kind == TreeRowKind::File)
        .map(|r| r.entry_index)
        .collect();
    assert_eq!(folders, vec![".", "dup_dir"]);
    assert_eq!(files, vec![Some(2)]);
}

#[test]
fn feh_duplicate_group_filelist_path_formats_pid() {
    assert_eq!(
        feh_duplicate_group_filelist_path(Path::new("/tmp/cache"), 4242),
        PathBuf::from("/tmp/cache/filelist-dup-4242.txt")
    );
}

#[test]
fn duplicate_group_spawn_command_validates_and_writes_filelist() {
    let dir = temp_test_dir("dup-spawn-cmd");
    let filelist_path = dir.join("filelist-dup-99.txt");
    assert!(duplicate_group_spawn_command(&filelist_path, &[]).is_err());

    let p1 = dir.join("my photo '1'.jpg");
    let p2 = dir.join("sub dir/copy '2'.jpg");
    let members = vec![p1.clone(), p2.clone()];

    let (program, args) = duplicate_group_spawn_command(&filelist_path, &members).unwrap();
    assert_eq!(program, "feh");
    let filelist_str = filelist_path.display().to_string();
    let start_str = p1.display().to_string();
    assert!(args.windows(2).any(|w| w == ["--filelist", &filelist_str]));
    assert!(args.windows(2).any(|w| w == ["--start-at", &start_str]));
    assert!(!args.iter().any(|a| a.contains("'\\''")));

    let written: Vec<String> = fs::read_to_string(&filelist_path)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(written, vec![p1.display().to_string(), p2.display().to_string()]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn format_byte_size_formats_zero_b_kib_and_mib() {
    assert_eq!(format_byte_size(0), "0 B");
    assert_eq!(format_byte_size(512), "512 B");
    assert_eq!(format_byte_size(2048), "2.0 KiB");
    assert_eq!(format_byte_size(3 * 1024 * 1024), "3.0 MiB");
}

#[test]
fn format_scan_duration_formats_seconds_and_minutes() {
    assert_eq!(format_scan_duration(Duration::from_secs(0)), "0s");
    assert_eq!(format_scan_duration(Duration::from_secs(59)), "59s");
    assert_eq!(format_scan_duration(Duration::from_secs(60)), "1m 00s");
    assert_eq!(format_scan_duration(Duration::from_secs(185)), "3m 05s");
}

#[test]
fn duplicate_scan_status_line_matches_contract_rows() {
    let metadata_view = DuplicateScanStatusView {
        state: DuplicateScanJobState::Running(DuplicateScanPhase::Metadata),
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Metadata,
            checked_files: 12,
            total_files: 100,
            ..Default::default()
        },
        elapsed: Duration::from_secs(1),
        since_last_read: Duration::from_secs(0),
    };
    assert_eq!(
        duplicate_scan_status_line(&metadata_view),
        "Checking file metadata: 12 / 100…"
    );

    let prefix_view = DuplicateScanStatusView {
        state: DuplicateScanJobState::Running(DuplicateScanPhase::Prefix),
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Prefix,
            checked_files: 50,
            total_files: 100,
            bytes_read: 4 * 1024,
            groups_found: 2,
            skipped_files: 1,
        },
        elapsed: Duration::from_secs(42),
        since_last_read: Duration::from_secs(3),
    };
    assert_eq!(
        duplicate_scan_status_line(&prefix_view),
        "Comparing file starts… 4.0 KiB read · 2 group(s) so far · 1 skipped · 42s elapsed · last read 3s ago"
    );

    let contents_view = DuplicateScanStatusView {
        state: DuplicateScanJobState::Running(DuplicateScanPhase::Contents),
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Contents,
            checked_files: 80,
            total_files: 100,
            bytes_read: 1024 * 1024,
            groups_found: 5,
            skipped_files: 0,
        },
        elapsed: Duration::from_secs(185),
        since_last_read: Duration::from_secs(1),
    };
    assert_eq!(
        duplicate_scan_status_line(&contents_view),
        "Comparing file contents… 1.0 MiB read · 5 group(s) so far · 0 skipped · 3m 05s elapsed · last read 1s ago"
    );

    let cancelling_view = DuplicateScanStatusView {
        state: DuplicateScanJobState::Cancelling,
        progress: DuplicateScanProgress::default(),
        elapsed: Duration::from_secs(30),
        since_last_read: Duration::from_secs(12),
    };
    assert_eq!(
        duplicate_scan_status_line(&cancelling_view),
        "Cancelling after the current read… last read 12s ago. If this does not change, restart rust-feh."
    );

    let completed_found_view = DuplicateScanStatusView {
        state: DuplicateScanJobState::Finished(DuplicateScanOutcome::Completed),
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Contents,
            checked_files: 100,
            total_files: 100,
            bytes_read: 2 * 1024 * 1024,
            groups_found: 3,
            skipped_files: 1,
        },
        elapsed: Duration::from_secs(42),
        since_last_read: Duration::from_secs(0),
    };
    assert_eq!(
        duplicate_scan_status_line(&completed_found_view),
        "Found 3 exact duplicate group(s) (100 files checked, 2.0 MiB read, 1 skipped, 42s)"
    );

    let completed_none_view = DuplicateScanStatusView {
        state: DuplicateScanJobState::Finished(DuplicateScanOutcome::Completed),
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Contents,
            checked_files: 100,
            total_files: 100,
            bytes_read: 512,
            groups_found: 0,
            skipped_files: 0,
        },
        elapsed: Duration::from_secs(5),
        since_last_read: Duration::from_secs(0),
    };
    assert_eq!(
        duplicate_scan_status_line(&completed_none_view),
        "No exact duplicates found (100 files checked, 512 B read, 0 skipped, 5s)"
    );

    let cancelled_view = DuplicateScanStatusView {
        state: DuplicateScanJobState::Finished(DuplicateScanOutcome::Cancelled),
        progress: DuplicateScanProgress {
            phase: DuplicateScanPhase::Prefix,
            checked_files: 50,
            total_files: 100,
            bytes_read: 128 * 1024,
            groups_found: 1,
            skipped_files: 0,
        },
        elapsed: Duration::from_secs(10),
        since_last_read: Duration::from_secs(0),
    };
    assert_eq!(
        duplicate_scan_status_line(&cancelled_view),
        "Duplicate scan cancelled (50 files checked, 128.0 KiB read, 10s)"
    );

    let failed_view = DuplicateScanStatusView {
        state: DuplicateScanJobState::Finished(DuplicateScanOutcome::Failed(
            "disk error".to_string(),
        )),
        progress: DuplicateScanProgress::default(),
        elapsed: Duration::from_secs(2),
        since_last_read: Duration::from_secs(0),
    };
    assert_eq!(
        duplicate_scan_status_line(&failed_view),
        "Duplicate scan failed: disk error"
    );
}

#[test]
fn duplicate_scan_phase_log_line_covers_all_phases() {
    assert_eq!(
        duplicate_scan_phase_log_line(DuplicateScanPhase::Metadata),
        "Duplicate scan: checking file metadata"
    );
    assert_eq!(
        duplicate_scan_phase_log_line(DuplicateScanPhase::Prefix),
        "Duplicate scan: comparing file starts"
    );
    assert_eq!(
        duplicate_scan_phase_log_line(DuplicateScanPhase::Contents),
        "Duplicate scan: comparing file contents"
    );
}

#[test]
fn duplicate_scan_status_lines_are_distinct_and_omit_percentages_and_etas() {
    let running_and_cancelling = [
        duplicate_scan_status_line(&DuplicateScanStatusView {
            state: DuplicateScanJobState::Running(DuplicateScanPhase::Metadata),
            progress: DuplicateScanProgress {
                checked_files: 1,
                total_files: 10,
                ..Default::default()
            },
            elapsed: Duration::from_secs(1),
            since_last_read: Duration::from_secs(0),
        }),
        duplicate_scan_status_line(&DuplicateScanStatusView {
            state: DuplicateScanJobState::Running(DuplicateScanPhase::Prefix),
            progress: DuplicateScanProgress::default(),
            elapsed: Duration::from_secs(2),
            since_last_read: Duration::from_secs(1),
        }),
        duplicate_scan_status_line(&DuplicateScanStatusView {
            state: DuplicateScanJobState::Running(DuplicateScanPhase::Contents),
            progress: DuplicateScanProgress::default(),
            elapsed: Duration::from_secs(3),
            since_last_read: Duration::from_secs(1),
        }),
        duplicate_scan_status_line(&DuplicateScanStatusView {
            state: DuplicateScanJobState::Cancelling,
            progress: DuplicateScanProgress::default(),
            elapsed: Duration::from_secs(4),
            since_last_read: Duration::from_secs(2),
        }),
    ];

    for line in &running_and_cancelling {
        assert!(!line.contains('%'), "unexpected '%' in {line}");
        assert!(!line.contains("remaining"), "unexpected 'remaining' in {line}");
        assert!(!line.contains("ETA"), "unexpected 'ETA' in {line}");
        assert!(
            !line.contains("cancelled"),
            "unexpected 'cancelled' in {line}"
        );
    }

    let completed_found = duplicate_scan_status_line(&DuplicateScanStatusView {
        state: DuplicateScanJobState::Finished(DuplicateScanOutcome::Completed),
        progress: DuplicateScanProgress {
            groups_found: 2,
            checked_files: 10,
            ..Default::default()
        },
        elapsed: Duration::from_secs(5),
        since_last_read: Duration::from_secs(0),
    });
    let completed_none = duplicate_scan_status_line(&DuplicateScanStatusView {
        state: DuplicateScanJobState::Finished(DuplicateScanOutcome::Completed),
        progress: DuplicateScanProgress {
            groups_found: 0,
            checked_files: 10,
            ..Default::default()
        },
        elapsed: Duration::from_secs(5),
        since_last_read: Duration::from_secs(0),
    });
    let cancelled = duplicate_scan_status_line(&DuplicateScanStatusView {
        state: DuplicateScanJobState::Finished(DuplicateScanOutcome::Cancelled),
        progress: DuplicateScanProgress {
            checked_files: 4,
            ..Default::default()
        },
        elapsed: Duration::from_secs(3),
        since_last_read: Duration::from_secs(0),
    });
    let failed = duplicate_scan_status_line(&DuplicateScanStatusView {
        state: DuplicateScanJobState::Finished(DuplicateScanOutcome::Failed(
            "io error".to_string(),
        )),
        progress: DuplicateScanProgress::default(),
        elapsed: Duration::from_secs(1),
        since_last_read: Duration::from_secs(0),
    });

    assert!(cancelled.contains("cancelled"));
    for line in [&completed_found, &completed_none, &failed] {
        assert!(
            !line.contains("cancelled"),
            "unexpected 'cancelled' in {line}"
        );
    }

    let prefixes: Vec<&str> = [&completed_found, &completed_none, &cancelled, &failed]
        .iter()
        .map(|s| s.split('(').next().unwrap().split(':').next().unwrap().trim())
        .collect();
    let unique_prefixes: HashSet<&str> = prefixes.iter().copied().collect();
    assert_eq!(unique_prefixes.len(), prefixes.len());
}

#[test]
fn decide_duplicate_scan_end_covers_every_input_combination() {
    let worker_outcomes = [
        None,
        Some(DuplicateScanOutcome::Completed),
        Some(DuplicateScanOutcome::Cancelled),
        Some(DuplicateScanOutcome::Failed("worker err".to_string())),
    ];

    let mut total_rows = 0usize;
    let mut publish_true_rows = 0usize;

    for worker_outcome in &worker_outcomes {
        for cancelling in [false, true] {
            for detached in [false, true] {
                for revision_matches in [false, true] {
                    total_rows += 1;
                    let actual = decide_duplicate_scan_end(
                        worker_outcome.clone(),
                        cancelling,
                        detached,
                        revision_matches,
                    );

                    let expected_outcome = match worker_outcome {
                        None => DuplicateScanOutcome::Failed(
                            "the scan stopped without reporting a result".to_string(),
                        ),
                        Some(_) if cancelling => DuplicateScanOutcome::Cancelled,
                        Some(DuplicateScanOutcome::Completed) if !revision_matches => {
                            DuplicateScanOutcome::Failed(
                                "the folder contents changed during the scan; scan again"
                                    .to_string(),
                            )
                        }
                        Some(other) => other.clone(),
                    };

                    let expected_publish = matches!(
                        worker_outcome,
                        Some(DuplicateScanOutcome::Completed)
                    ) && !cancelling
                        && !detached
                        && revision_matches;

                    if expected_publish {
                        publish_true_rows += 1;
                    }

                    let expected = DuplicateScanEndDecision {
                        outcome: expected_outcome,
                        publish_groups: expected_publish,
                        write_status: !detached,
                        write_log: true,
                    };

                    assert_eq!(
                        actual, expected,
                        "mismatch for worker_outcome={worker_outcome:?}, cancelling={cancelling}, detached={detached}, revision_matches={revision_matches}"
                    );
                }
            }
        }
    }

    assert_eq!(total_rows, 32);
    assert_eq!(publish_true_rows, 1);
}
