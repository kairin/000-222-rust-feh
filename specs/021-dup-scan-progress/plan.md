# Implementation Plan: Duplicate Scan Progress, Truthful Cancel, and Stale-File Check

**Branch**: `20261126-210747-dup-scan-followup` | **Date**: 2026-11-26 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/021-dup-scan-progress/spec.md`, with the clarifications of 2026-11-26 (FR-016, FR-017, FR-019).

**Note**: The branch name is independent of the spec directory name (constitution, Development Workflow).

## Summary

Make the exact-duplicate scan tell the truth about what it is doing and how it ended, and stop quarantine from moving a file that changed after the scan.

The scan worker in `scanner.rs` already checks the cancel flag before every chunk read. The gaps are in what it reports and in how `main.rs` treats a cancel:

1. The worker sends progress only while it collects metadata. It will also send the phase, bytes read, groups found so far and skipped files during both comparison phases.
2. `cancel_duplicate_scan` drops the job at once and prints "cancelled". The job will stay alive in a cancelling state until the worker reports, and the worker's result decides the outcome.
3. A worker that stops without reporting is dropped silently. It will become a failed outcome.
4. Quarantine trusts the scan result. It will recheck size and modification time, and re-compare bytes for files that changed.

Everything uses the Rust standard library. No crate is added and `Cargo.toml` and `Cargo.lock` do not change.

## Technical Context

**Language/Version**: Rust stable, edition 2021 (local toolchain 1.97.1)

**Primary Dependencies**: `eframe`/`egui` 0.30 (GUI glue in `main.rs` only), Rust `std` (`std::fs`, `std::io`, `std::sync::mpsc`, `std::sync::atomic`, `std::time`). No new dependency.

**Storage**: N/A. No new saved state and no new files on disk (FR-018). Scan status lives in memory for the session.

**Testing**: `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` (both available locally and enforced in CI)

**Target Platform**: Linux desktop, local and network (NAS) folders

**Project Type**: desktop-app (single Rust crate: library plus binary)

**Performance Goals**: Progress messages are throttled to about ten per second, so a scan of about 481,000 files does not flood the channel. Folder listing and existing scan results do not regress (SC-008).

**Constraints**: std only; no read timeouts or watchdog threads (FR-008); at most one open file at a time in the scan, as in feature 020; core logic stays out of `main.rs`; no file is deleted.

**Scale/Scope**: One folder tree of up to about 500,000 images. About five source files and four test files change.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-checked after Phase 1 design: all gates still pass.*

| Principle / Rule | Status | Alignment Notes |
|------------------|--------|-----------------|
| I. Thin-Wrapper Architecture | PASS | Status formatting, outcome types and the quarantine recheck live in `types`, `scanner` and `ui_logic`. `main.rs` only polls, stores timestamps and renders. No `feh` feature is reimplemented. The need is concrete: the NAS scan gave no usable status. |
| II. Pure Rust, Minimal Dependencies | PASS | Zero new crates. `Cargo.toml` and `Cargo.lock` unchanged. |
| III. Clean Module Separation | PASS | No new module. `types` gets the phase, outcome and progress types. `scanner` gets progress emission and a private reader seam. `ui_logic` gets the status formatter and the recheck. Threading stays as the existing `mpsc` worker. |
| IV. Linux-First, feh-Centric | PASS | No change to `feh` detection or launch. The scan and quarantine still work when `feh` is missing. |
| V. Performance Awareness | PASS | The UI keeps polling a channel and never blocks. Listing stays metadata-free. Throttled progress keeps message volume bounded. |
| Development Workflow | PASS | Plan written before coding. Core-module changes have mandatory tests (see [quickstart.md](quickstart.md)). |
| Feature 020 rules still in force | PASS | No file deletion; `src/main.rs` functions stay at 50 lines or fewer; scan holds at most one open file. |

No violations, so Complexity Tracking is empty.

## Project Structure

### Documentation (this feature)

```text
specs/021-dup-scan-progress/
├── plan.md              # This file
├── research.md          # Phase 0: design decisions
├── data-model.md        # Phase 1: types and state transitions
├── quickstart.md        # Phase 1: validation scenarios
├── contracts/
│   └── status-text.md   # Phase 1: user-visible status and log text
├── checklists/
│   └── requirements.md  # Spec quality checklist
└── tasks.md             # Created by /speckit-tasks
```

### Source Code (repository root)

```text
src/
├── types.rs      # DuplicateScanPhase, DuplicateScanOutcome, DuplicateScanProgress;
│                 # DuplicateScanSummary.outcome; DuplicateGroup.recorded_modified
├── scanner.rs    # progress in comparison phases, private reader seam, mtime capture
├── ui_logic.rs   # duplicate_scan_status_line, recheck before quarantine moves
├── main.rs       # cancelling state, failed outcome, shared status, Activity log lines
└── tool_caps.rs  # unchanged

tests/
├── unit/duplicate_scan.rs               # held-read cancel, monotonic counters, phases
├── unit/ui_logic.rs                     # status formatter cases
├── unit/app_inventory.rs                # cancel keeps the job, late result discarded, failed outcome
└── integration/feature_016_actions.rs   # recheck and re-compare at quarantine
```

**Structure Decision**: Single crate, existing modules only. `src/main.rs` is the one file that several steps touch, so tasks that edit it run one after another.

## Design Overview

Details and alternatives are in [research.md](research.md); types are in [data-model.md](data-model.md); exact text is in [contracts/status-text.md](contracts/status-text.md).

- **Progress**: `DuplicateScanMsg::Progress` carries a `DuplicateScanProgress` value. The scanner runs two whole-folder comparison passes (all prefixes, then all contents) so the phase moves forward only (`Metadata` → `Prefix` → `Contents`). The worker sends progress once on each phase change (unthrottled), and at most about ten times per second in between.
- **Outcome**: `DuplicateScanSummary.cancelled: bool` becomes `outcome: DuplicateScanOutcome`. One pure function in `ui_logic` decides the final outcome from the worker result, `cancelling`, `detached`, and file-list revision match: disconnect gives `Failed`, a pending cancel gives `Cancelled` with no groups, and a changed file list gives `Failed("the folder contents changed during the scan; scan again")` with no groups.
- **Timing**: `main.rs` keeps `started_at` and `last_progress_at` on the job, resets `last_progress_at` whenever any progress counter changes, and derives elapsed time and time since the last completed read at its existing 100 ms poll. The worker sends no timestamps.
- **Cancel**: user cancel sets the flag and `cancelling = true` and keeps the job. A new scan stays disabled while any job exists. A folder change marks the job as detached, clears the shown results, and keeps the job until it stops.
- **One status source**: `ui_logic::duplicate_scan_status_line` builds the text. One helper in `main.rs` supplies the live scan text to both the Duplicates panel and Session status (rendered as its own line next to `self.status`), and returns `None` for a detached job. `main.rs` writes `self.status` only once, at the final outcome, so other status messages are not erased during a scan.
- **Activity log**: `main.rs` logs a line when the phase it sees changes, and one line for the outcome (including for a detached job).
- **Recheck**: `ui_logic::quarantine_group_extras` fails closed before creating the quarantine folder: it stats each member with `symlink_metadata`, requires a regular file, rechecks size and modification time first, treats any compare error as "differs", and reports skipped or blocked files through its existing per-file result list.
- **Test seam**: a private scanner entry point takes the chunk reader as a parameter. Production passes `read_chunk_at`. Tests pass a reader that blocks on a channel.

## Out of Scope

Run history, a status command, pause and resume, recovery after restart, MP4 or video, similarity matching, read timeouts, moving quarantine moves off the UI thread, and viewing a folder as thumbnails. Thumbnails are specified separately in feature 023 (`specs/023-thumbnail-gallery/spec.md`), which replaces the "no thumbnails" part of `docs/UI-UX-REDESIGN.md` decision D5.

## Complexity Tracking

No constitution violations to justify.
