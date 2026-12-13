# Data Model: Duplicate Scan Progress, Truthful Cancel, and Stale-File Check

All types are in memory only. Nothing is saved to disk (FR-018). Core types live in `src/types.rs` and have no GUI dependency.

## DuplicateScanPhase (new, `src/types.rs`)

| Variant | Meaning | Spec |
|---------|---------|------|
| `Metadata` | Checking file metadata (stage A) | FR-001 |
| `Prefix` | Comparing file starts (stage B, first 4 KiB) | FR-001 |
| `Contents` | Comparing file contents (stage C, 64 KiB chunks) | FR-001 |

Order is fixed and monotonic: `Metadata` → `Prefix` → `Contents`. The scanner runs all prefix reads across size buckets before starting content reads, so the phase never goes back.

## DuplicateScanOutcome (new, `src/types.rs`)

| Variant | Set by | Meaning | Spec |
|---------|--------|---------|------|
| `Completed` | worker | The scan ran to the end | FR-005 |
| `Cancelled` | worker | The cancel flag stopped the scan | FR-005, FR-007 |
| `Failed(String)` | `ui_logic.rs` | The worker stopped without reporting or the folder contents changed during the scan; the string says why | FR-005, FR-006 |

Replaces `DuplicateScanSummary.cancelled: bool`. Default is `Completed`.

## DuplicateScanProgress (new, `src/types.rs`)

| Field | Type | Rule | Spec |
|-------|------|------|------|
| `phase` | `DuplicateScanPhase` | Current phase | FR-001 |
| `checked_files` | `usize` | Files whose metadata was checked; never decreases | FR-002 |
| `total_files` | `usize` | Candidates after filtering; fixed for the scan | FR-002 |
| `bytes_read` | `u64` | Sum of bytes returned by completed reads; never decreases | FR-002, FR-004 |
| `groups_found` | `usize` | Duplicate groups confirmed so far; never decreases | FR-002, FR-004 |
| `skipped_files` | `usize` | Files skipped because metadata or a read failed; never decreases | FR-002 |

Carried by `DuplicateScanMsg::Progress { generation, progress }`.

## DuplicateScanSummary (changed, `src/types.rs`)

| Field | Change |
|-------|--------|
| `outcome: DuplicateScanOutcome` | Replaces `cancelled: bool` |
| `bytes_read: u64`, `skipped_files: usize` | Added, so the final status can show them |
| `total_candidates`, `checked_files`, `groups`, `warnings` | Unchanged |

Rule: when `outcome` is not `Completed`, the receiver publishes no groups (FR-014).

## DuplicateGroup (changed, `src/types.rs`)

| Field | Type | Rule | Spec |
|-------|------|------|------|
| `byte_len` | `u64` | Unchanged; the recorded size of every member | FR-015 |
| `members`, `keep` | unchanged | At least one kept member | feature 020 |
| `recorded_modified` | `HashMap<PathBuf, SystemTime>` | Modification time seen by the scan for each member. A missing entry counts as changed. | FR-015 |

## ActiveDuplicateJob (changed, `src/main.rs`, GUI glue)

| Field | Type | Rule | Spec |
|-------|------|------|------|
| `progress` | `DuplicateScanProgress` | Latest value received; replaces `checked_files` and `total_files` | FR-002 |
| `started_at` | `Instant` | Set when the scan starts | FR-002 |
| `last_progress_at` | `Instant` | Reset when any counter in `progress` changes | FR-002, FR-009 |
| `cancelling` | `bool` | True after the user cancels, until the job ends | FR-007 |
| `detached` | `bool` | True after a folder change; the job then never writes status or groups | FR-013 |
| `logged_phase` | `Option<DuplicateScanPhase>` | Last phase written to the Activity log | FR-012 |
| `generation`, `target_revision`, `rx`, `cancel` | unchanged | | |

## DuplicateScanStatusView (new, `src/ui_logic.rs`)

Input of the pure formatter `duplicate_scan_status_line`.

| Field | Type | Meaning |
|-------|------|---------|
| `state` | `Running(DuplicateScanPhase)` or `Cancelling` or `Finished(DuplicateScanOutcome)` | What to describe |
| `progress` | `DuplicateScanProgress` | Counters |
| `elapsed` | `Duration` | Since the scan started |
| `since_last_read` | `Duration` | Since the last completed read |

## Job state transitions

```text
(no job) --start scan--> Running(Metadata) --> Running(Prefix) --> Running(Contents)
Running(*) --user cancel--> Cancelling
Running(*) --Complete{Completed} (same revision)--> Finished(Completed)  -> job removed, groups published
Running(*) --Complete{Completed} (changed revision)--> Finished(Failed)  -> job removed, no groups
Running(*) or Cancelling --Complete{Cancelled}--> Finished(Cancelled) -> job removed, no groups
Cancelling --Complete{Completed}--> Finished(Cancelled) -> job removed, no groups
Running(*) or Cancelling --channel disconnected--> Finished(Failed) -> job removed, no groups
Running(*) or Cancelling --folder change--> same state, detached = true, cancel flag set
```

A new scan can start only from "no job" (FR-009).

## Quarantine recheck result

No new type. `quarantine_group_extras` keeps returning `Vec<(PathBuf, Result<PathBuf, String>)>`. A skipped or blocked file is an `Err` with a message that names the reason (FR-016, FR-017, FR-019).
