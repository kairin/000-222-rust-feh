// SPDX-License-Identifier: MIT
//! Core domain types for rust-feh (clean, independent of GUI).

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FileStatus {
    #[default]
    NativeListed,
    MagickDetected,
    Converted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListViewMode {
    #[default]
    FlatList,
    FolderTree,
}

/// Aggregate counts after a directory scan (feature 005).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScanInventory {
    pub native_listed: usize,
    pub magick_detected: usize,
    pub converted: usize,
    pub awaiting_convert: usize,
    pub non_image_skipped: usize,
    pub magick_identify_truncated: bool,
}

impl ScanInventory {
    fn count_status(entries: &[ImageEntry], status: FileStatus) -> usize {
        entries.iter().filter(|e| e.status == status).count()
    }

    pub fn from_entries(
        entries: &[ImageEntry],
        non_image_skipped: usize,
        magick_truncated: bool,
    ) -> Self {
        let native_listed = Self::count_status(entries, FileStatus::NativeListed);
        let converted = Self::count_status(entries, FileStatus::Converted);
        let awaiting_convert = Self::count_status(entries, FileStatus::MagickDetected);
        let magick_converted = entries
            .iter()
            .filter(|e| e.status == FileStatus::Converted && is_magick_origin(e))
            .count();
        Self {
            native_listed,
            magick_detected: awaiting_convert + magick_converted,
            converted,
            awaiting_convert,
            non_image_skipped,
            magick_identify_truncated: magick_truncated,
        }
    }
}

fn is_magick_origin(entry: &ImageEntry) -> bool {
    !is_native_extension(entry.path.extension().and_then(|e| e.to_str()))
}

fn is_native_extension(ext: Option<&str>) -> bool {
    ext.map(|e| e.to_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageEntry {
    pub path: PathBuf,
    pub size_bytes: Option<u64>,
    pub status: FileStatus,
    /// Extended for 013: Optimized (from prepare-fast), Processed (from tools).
    pub asset_status: AssetStatus,
}

impl ImageEntry {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            size_bytes: None,
            status: FileStatus::NativeListed,
            asset_status: AssetStatus::Regular,
        }
    }

    pub fn with_status(path: PathBuf, status: FileStatus) -> Self {
        Self {
            path,
            size_bytes: None,
            status,
            asset_status: AssetStatus::Regular,
        }
    }

    pub fn with_asset_status(path: PathBuf, status: FileStatus, asset_status: AssetStatus) -> Self {
        Self {
            path,
            size_bytes: None,
            status,
            asset_status,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WindowSizePreset {
    /// 720 × 540
    Compact,
    /// 960 × 720
    #[default]
    Default,
    /// 1280 × 960
    Large,
}

/// Persisted window sizing choice (feature 006, FR-008 / SC-005).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPreferences {
    pub version: u32,
    pub preset: WindowSizePreset,
    pub resizable: bool,
}

impl Default for WindowPreferences {
    fn default() -> Self {
        Self {
            version: 1,
            preset: WindowSizePreset::Default,
            resizable: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortMode {
    /// Full path (scanner default).
    #[default]
    Path,
    /// Filename only, case-insensitive.
    Name,
    /// Relative folder, then filename.
    Folder,
}

/// A persisted configuration entry for launching an independent feh instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FehLaunchEntry {
    pub id: String,
    pub label: Option<String>,
    pub folder_path: Option<PathBuf>,
    pub created_at: u64,
}

/// Ordered persisted collection of feh launch profiles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FehLaunchList {
    pub version: u32,
    pub entries: Vec<FehLaunchEntry>,
}

impl Default for FehLaunchList {
    fn default() -> Self {
        Self {
            version: 1,
            entries: Vec::new(),
        }
    }
}

/// Policy for where processed/renamed output goes (image tools feature 013).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputPolicy {
    /// Create new files in a subfolder (e.g. "processed").
    NewSubfolder { name: String },
    /// Create alongside originals with a suffix (e.g. "_resized").
    SuffixedSibling { suffix: String },
    /// Backup originals then modify in place (requires explicit confirmation).
    InPlaceWithBackup { backup_suffix: String },
}

impl Default for OutputPolicy {
    fn default() -> Self {
        Self::NewSubfolder {
            name: "processed".to_string(),
        }
    }
}

// ProcessOptions lives in image_proc (feature 013).
// We keep other new types here.

/// High level operation descriptor (for service layer and cache IRIs).
#[derive(Debug, Clone, PartialEq)]
pub enum ImageOperation {
    Resize {
        width: Option<u32>,
        height: Option<u32>,
        percent: Option<f32>,
        fit: Option<FitMode>,
        filter: Option<Filter>,
        quality: Option<u8>,
    },
    Crop {
        geometry: String, // "WxH+X+Y"
    },
    Convert {
        target_format: String,
        quality: Option<u8>,
    },
    Rename {
        pattern: String,
    },
}

/// Fit mode for resize (per plan I1 fix, contracts, data-model for professional tools).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FitMode {
    #[default]
    Contain,
    Cover,
    Stretch,
}

/// Filter for resize (re-export or wrapper; use image::imageops::FilterType under the hood in image_proc).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    Lanczos3,
    Nearest,
    Triangle,
    CatmullRom,
    Gaussian,
}

/// Result of processing one image.
#[derive(Debug, Clone)]
pub struct ProcessedResult {
    pub source_path: std::path::PathBuf,
    pub dest_path: std::path::PathBuf,
    pub operation: ImageOperation,
    pub cache_iri: Option<String>,
    pub was_cache_hit: bool,
    pub materialized_for_fast: Option<std::path::PathBuf>,
}

/// Cache configuration (in-memory for v1 per spec).
#[derive(Debug, Clone, Default)]
pub struct CacheConfig {
    pub enabled: bool,
    pub root: Option<std::path::PathBuf>,
    pub passkey_path: Option<std::path::PathBuf>,
    pub default_ttl: String, // "90 days" or "never"
}

/// A set of prepared fast-viewing assets (for US5).
#[derive(Debug, Clone, Default)]
pub struct PreparedFastSet {
    pub materialized_paths: Vec<std::path::PathBuf>,
    pub filelist_path: Option<std::path::PathBuf>,
    pub source_folder: std::path::PathBuf,
}

/// Status extension for ImageEntry (for optimized assets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetStatus {
    #[default]
    Regular,
    Optimized, // from Prepare Fast feh
    Processed, // from tools
}

/// State of the stage-pane decode for the current selection (feature 016).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StageState {
    #[default]
    Idle,
    Loading,
    Ready { width: u32, height: u32 },
    Failed { reason: String },
}

/// A context-menu action available on the staged image (feature 016, FR-002).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextAction {
    SaveCopyTo,
    MoveTo,
    ResizeCopy,
    ConvertFormat,
    CopyPath,
    CopyImage,
}

/// What produced an `ActionOutcome`: a context-menu action, a viewer round-trip, or duplicate quarantine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionKind {
    Context(ContextAction),
    RoundTrip,
    QuarantineDuplicate,
}

/// Outcome of one action/round-trip (feature 016, FR-010).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionResult {
    Ok {
        produced: Option<std::path::PathBuf>,
    },
    Err {
        reason: String,
    },
}

/// Activity-log record for every context action and every round-trip (feature 016, FR-010).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionOutcome {
    pub action: ActionKind,
    pub image: std::path::PathBuf,
    pub destination: Option<std::path::PathBuf>,
    pub result: ActionResult,
}

/// Persisted destinations for file actions and duplicate quarantine.
/// `~/.config/rust-feh/action-prefs.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionPrefs {
    pub version: u32,
    pub last_destination: Option<std::path::PathBuf>,
    #[serde(default)]
    pub quarantine_mode: QuarantineMode,
}

impl Default for ActionPrefs {
    fn default() -> Self {
        Self {
            version: 1,
            last_destination: None,
            quarantine_mode: QuarantineMode::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DuplicateScanPhase {
    #[default]
    Metadata,
    Prefix,
    Contents,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DuplicateScanOutcome {
    #[default]
    Completed,
    Cancelled,
    Failed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DuplicateScanProgress {
    pub phase: DuplicateScanPhase,
    pub checked_files: usize,
    pub total_files: usize,
    pub bytes_read: u64,
    pub groups_found: usize,
    pub skipped_files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DuplicateGroup {
    pub byte_len: u64,
    pub members: Vec<PathBuf>,
    pub keep: HashSet<PathBuf>,
    pub recorded_modified: HashMap<PathBuf, SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DuplicateScanSummary {
    pub total_candidates: usize,
    pub checked_files: usize,
    pub groups: Vec<DuplicateGroup>,
    pub warnings: Vec<String>,
    pub outcome: DuplicateScanOutcome,
    pub bytes_read: u64,
    pub skipped_files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DuplicateScanMsg {
    Progress {
        generation: u64,
        progress: DuplicateScanProgress,
    },
    Complete {
        generation: u64,
        summary: DuplicateScanSummary,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum QuarantineMode {
    #[default]
    DefaultSubfolder,
    CustomDir(PathBuf),
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn assert_eq_impl<T: Eq>(_: &T) {}

    #[test]
    fn action_prefs_default_has_no_destination() {
        let prefs = ActionPrefs::default();
        assert_eq!(prefs.version, 1);
        assert!(prefs.last_destination.is_none());
    }

    #[test]
    fn legacy_action_prefs_use_the_default_quarantine_mode() {
        let prefs: ActionPrefs =
            serde_json::from_str(r#"{"version":1,"last_destination":"/tmp/saved"}"#).unwrap();

        assert_eq!(prefs.last_destination, Some(PathBuf::from("/tmp/saved")));
        assert_eq!(prefs.quarantine_mode, QuarantineMode::DefaultSubfolder);
    }

    #[test]
    fn action_prefs_serde_round_trip() {
        let original = ActionPrefs {
            last_destination: Some(std::path::PathBuf::from("/tmp/x")),
            quarantine_mode: QuarantineMode::CustomDir(PathBuf::from("/tmp/quarantine")),
            ..ActionPrefs::default()
        };
        let json = serde_json::to_string(&original).expect("serialize");
        let deserialized: ActionPrefs = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(original, deserialized);
    }

    #[test]
    fn context_action_variants_are_distinct() {
        assert_ne!(ContextAction::SaveCopyTo, ContextAction::MoveTo);
        assert_ne!(ContextAction::ResizeCopy, ContextAction::ConvertFormat);
        assert_ne!(ContextAction::CopyPath, ContextAction::CopyImage);
    }

    #[test]
    fn action_outcome_ok_and_err_construct() {
        let ok_outcome = ActionOutcome {
            action: ActionKind::Context(ContextAction::SaveCopyTo),
            image: std::path::PathBuf::from("/tmp/img.jpg"),
            destination: Some(std::path::PathBuf::from("/tmp/dest")),
            result: ActionResult::Ok {
                produced: Some(std::path::PathBuf::from("/tmp/dest/img.jpg")),
            },
        };

        let err_outcome = ActionOutcome {
            action: ActionKind::RoundTrip,
            image: std::path::PathBuf::from("/tmp/img.jpg"),
            destination: None,
            result: ActionResult::Err {
                reason: "decode failed".into(),
            },
        };

        let ok_outcome_2 = ActionOutcome {
            action: ActionKind::Context(ContextAction::SaveCopyTo),
            image: std::path::PathBuf::from("/tmp/img.jpg"),
            destination: Some(std::path::PathBuf::from("/tmp/dest")),
            result: ActionResult::Ok {
                produced: Some(std::path::PathBuf::from("/tmp/dest/img.jpg")),
            },
        };

        assert_eq!(ok_outcome, ok_outcome_2);
        assert_ne!(ok_outcome, err_outcome);
    }

    #[test]
    fn duplicate_group_constructs_and_derives_traits() {
        let mut keep = HashSet::new();
        keep.insert(PathBuf::from("/tmp/a.jpg"));
        let group = DuplicateGroup {
            byte_len: 1024,
            members: vec![PathBuf::from("/tmp/a.jpg"), PathBuf::from("/tmp/b.jpg")],
            keep,
            ..Default::default()
        };
        let cloned = group.clone();
        assert_eq!(group, cloned);
        assert_eq_impl(&group);
        assert!(!format!("{group:?}").is_empty());
        assert!(DuplicateGroup::default().recorded_modified.is_empty());
    }

    #[test]
    fn duplicate_scan_outcomes_are_distinct_and_default_is_completed() {
        assert_eq!(DuplicateScanOutcome::default(), DuplicateScanOutcome::Completed);
        assert_ne!(DuplicateScanOutcome::Completed, DuplicateScanOutcome::Cancelled);
        assert_ne!(
            DuplicateScanOutcome::Completed,
            DuplicateScanOutcome::Failed("err".to_string())
        );
        assert_ne!(
            DuplicateScanOutcome::Cancelled,
            DuplicateScanOutcome::Failed("err".to_string())
        );
    }

    #[test]
    fn duplicate_scan_summary_constructs_and_defaults() {
        let default_summary = DuplicateScanSummary::default();
        assert_eq!(default_summary.total_candidates, 0);
        assert_eq!(default_summary.checked_files, 0);
        assert!(default_summary.groups.is_empty());
        assert!(default_summary.warnings.is_empty());
        assert_eq!(default_summary.outcome, DuplicateScanOutcome::Completed);
        assert_eq!(default_summary.bytes_read, 0);
        assert_eq!(default_summary.skipped_files, 0);

        let summary = DuplicateScanSummary {
            total_candidates: 4,
            checked_files: 4,
            groups: Vec::new(),
            warnings: vec!["skipped".to_string()],
            outcome: DuplicateScanOutcome::Cancelled,
            bytes_read: 4096,
            skipped_files: 1,
        };
        let cloned = summary.clone();
        assert_eq!(summary, cloned);
        assert_ne!(summary, default_summary);
        assert_eq_impl(&summary);
        assert!(!format!("{summary:?}").is_empty());
    }

    #[test]
    fn duplicate_scan_msg_variants_construct_and_match() {
        let progress = DuplicateScanMsg::Progress {
            generation: 7,
            progress: DuplicateScanProgress {
                phase: DuplicateScanPhase::Metadata,
                checked_files: 2,
                total_files: 5,
                bytes_read: 0,
                groups_found: 0,
                skipped_files: 0,
            },
        };
        assert!(matches!(
            progress,
            DuplicateScanMsg::Progress {
                generation: 7,
                progress: DuplicateScanProgress {
                    phase: DuplicateScanPhase::Metadata,
                    checked_files: 2,
                    total_files: 5,
                    ..
                }
            }
        ));

        let complete = DuplicateScanMsg::Complete {
            generation: 7,
            summary: DuplicateScanSummary::default(),
        };
        assert!(matches!(
            complete,
            DuplicateScanMsg::Complete { generation: 7, .. }
        ));
    }

    #[test]
    fn quarantine_mode_default_and_custom_dir() {
        let default_mode = QuarantineMode::default();
        assert_eq!(default_mode, QuarantineMode::DefaultSubfolder);
        let custom = QuarantineMode::CustomDir(PathBuf::from("/tmp/q"));
        assert_ne!(custom, QuarantineMode::DefaultSubfolder);
    }

    #[test]
    fn action_kind_quarantine_duplicate_is_distinct() {
        let outcome = ActionOutcome {
            action: ActionKind::QuarantineDuplicate,
            image: PathBuf::from("/tmp/dup.jpg"),
            destination: Some(PathBuf::from("/tmp/duplicates/dup.jpg")),
            result: ActionResult::Ok {
                produced: Some(PathBuf::from("/tmp/duplicates/dup.jpg")),
            },
        };
        assert_eq!(outcome.action, ActionKind::QuarantineDuplicate);
        assert_ne!(outcome.action, ActionKind::RoundTrip);
        assert_ne!(outcome.action, ActionKind::Context(ContextAction::MoveTo));
    }
}
