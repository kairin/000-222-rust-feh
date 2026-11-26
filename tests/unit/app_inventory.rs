use super::*;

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
