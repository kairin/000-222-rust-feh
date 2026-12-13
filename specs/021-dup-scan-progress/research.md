# Research: Duplicate Scan Progress, Truthful Cancel, and Stale-File Check

All findings come from the current code on branch `20261126-210747-dup-scan-followup`. No open clarification remains.

## R1. What the worker already does

- **Finding**: `find_exact_duplicates_streaming` (`src/scanner.rs`) runs three stages. Stage A (`collect_stage_a_buckets`) sends `Progress` every 64 files. Stages B and C (`refine_bucket_from_offset`, `partition_by_chunk`) send nothing. The cancel flag is checked before every `read_chunk_at` call, so cancel already takes effect between chunk reads.
- **Decision**: Do not add cancel checks. Add progress emission to stages B and C.
- **Alternatives considered**: A cancel check inside `read_chunk_at`. Rejected: one read is at most 64 KiB and a blocking read cannot be interrupted with `std`.

## R2. Progress message shape

- **Decision**: Replace the three fields of `DuplicateScanMsg::Progress` with `generation` plus one `DuplicateScanProgress { phase, checked_files, total_files, bytes_read, groups_found, skipped_files }`.
- **Rationale**: One value is easy to store on the job, pass to the formatter and compare in tests.
- **Alternatives considered**: A second message type for comparison progress. Rejected: two shapes for one concept.

## R3. Throttling

- **Decision**: Run comparison as two whole-folder passes (`Prefix` across all size buckets, then `Contents` across surviving classes) so the phase moves forward only. Send progress once on each phase change (unthrottled), and otherwise at most once per 100 ms, checked after each completed read. Keep the existing every-64-files rule in stage A. Count every path in a skipped hard-link class and count short reads ("unexpected EOF") in `skipped_files`.
- **Rationale**: About 481,000 files can mean millions of reads. An unbounded channel must not grow faster than the UI drains it. Phase-change messages are never throttled, so tests can rely on at least one message per comparison phase without sleeping.
- **Alternatives considered**: One message per read (too many); a bounded channel (changes worker blocking behaviour).

## R4. Elapsed time and time since the last completed read

- **Decision**: `main.rs` stores `started_at` and `last_progress_at` (`std::time::Instant`) on the job. `last_progress_at` is reset whenever any counter in the received `DuplicateScanProgress` differs from the stored one (including `skipped_files`, so a run of read errors does not look like a stall). Both durations are computed at the existing 100 ms poll and passed to the formatter.
- **Rationale**: A stalled read sends nothing, so only the receiver can measure the silence. The formatter stays pure because it receives durations.
- **Alternatives considered**: Timestamps from the worker. Rejected: they stop when the worker is stuck, which is the case that matters.

## R5. Outcomes

- **Decision**: `DuplicateScanOutcome { Completed, Cancelled, Failed(String) }` replaces `cancelled: bool` in `DuplicateScanSummary`. One pure function in `ui_logic` decides the final outcome, group publication, status write, and log action from the worker result (or channel disconnect), `cancelling`, `detached`, and whether the file-list revision still matches. Disconnect gives `Failed("the scan stopped without reporting a result")`; `cancelling` gives `Cancelled` with no groups; `Completed` with a changed file list gives `Failed("the folder contents changed during the scan; scan again")` with no groups.
- **Rationale**: A worker cannot report its own death. Today `Disconnected` drops the job with no status change.
- **Alternatives considered**: Catching panics in the worker. Rejected: the release profile uses `panic=abort`, and a dropped sender covers every other early exit.

## R6. Cancelling state and new scans

- **Decision**: `cancel_duplicate_scan` sets the flag and `job.cancelling = true` and keeps the job. `can_start_duplicate_scan` is already false while a job exists, so a new scan stays disabled. The button's disabled hint names the reason.
- **Decision**: On folder change, `cancel_and_clear_duplicates` sets the flag, marks the job `detached`, clears the shown groups, and keeps the job. A detached job never writes `self.status` and never publishes groups. When it ends, the job is removed and scanning is enabled again.
- **Rationale**: FR-009 and FR-013 together: the old worker may still be in a read, and nothing from it may reach the new folder.
- **Alternatives considered**: Allow a second worker on a mount that is not answering. Rejected by the architect decision of 2026-11-26.

## R7. One status source and Activity log

- **Decision**: `ui_logic::duplicate_scan_status_line(view: &DuplicateScanStatusView) -> String`. One helper `duplicate_scan_status_text(&self) -> Option<String>` in `main.rs` returns the live text for an active non-detached job and `None` otherwise. Both the Duplicates panel and Session status render that helper (Session status shows it on its own line next to `self.status`). `main.rs` writes `self.status` only once at the final outcome so other status messages survive a running scan.
- **Decision**: `main.rs` keeps `job.logged_phase` and calls `log()` once when the phase changes and once for the outcome. A detached job logs its outcome only.
- **Rationale**: Rendering from one helper keeps both surfaces identical without erasing unrelated status messages on every frame.

## R8. Hung read

- **Decision**: While cancelling, the status line adds a fixed hint: if the time since the last completed read keeps growing, restart rust-feh. No timeout, no watchdog thread (FR-008, FR-010).

## R9. Recorded file facts

- **Decision**: `DuplicateGroup` gains `recorded_modified: HashMap<PathBuf, SystemTime>`. Stage A already calls `symlink_metadata` for every candidate, so the modification time is captured there at no extra cost. The size is the group's existing `byte_len`.
- **Rationale**: An added field leaves `members` and `keep` and their many callers unchanged.
- **Alternatives considered**: Changing `members` to a struct per file. Rejected: touches the filter, tree, filelist and prune code for no user-visible gain.
- **Rule**: A member with no recorded time, or whose time cannot be read now, counts as changed. That leads to a re-compare, which is the safe side.

## R10. Recheck and re-compare at quarantine

- **Decision**: Inside `ui_logic::quarantine_group_extras`, before creating the quarantine folder (`create_dir_all`) or moving any file:
  1. Stat each member with `std::fs::symlink_metadata` and require a regular file; a non-regular file (such as a symlink) counts as changed and not matching.
  2. Pick the reference kept file: the first member in `members` order that is in `keep` and still exists as a regular file. If none exists, every extra gets an error result and nothing moves (FR-019).
  3. Treat any `Err` from `files_identical` as "differs", except a missing extra, which gets the "no longer exists" text.
  4. If the reference kept file changed (size or modification time), each extra is compared byte for byte with it. If any extra differs, nothing in the group moves and every extra gets an error result (FR-017).
  5. If the reference kept file did not change, an extra that changed is compared byte for byte with it. Identical: it moves. Different or missing: it gets an error result and is skipped; the others proceed (FR-016).
- **Rationale**: The function already returns one `Result` per extra, and `main.rs` already logs each as an `ActionOutcome`. Warnings need no new channel. `files_identical` from task T023 does the compare.
- **Note**: A file can still change between the recheck and the move. That window is small and the move itself is byte-verified on the copy path; closing it fully is out of scope.

## R11. Deterministic held-read test

- **Decision**: A private `find_exact_duplicates_with(…, reader: &dyn Fn(&Path, u64, usize) -> io::Result<Vec<u8>>)` in `scanner.rs`. The public function passes `read_chunk_at`. The unit test (already compiled inside the scanner module) passes a reader that signals "entered" on one channel and waits on another.
- **Rationale**: No sleeps, no FIFO, no NAS needed. The test controls exactly when the read returns.

## R12. NAS walkthrough

- **Decision**: Manual, by the owner, on the folder of about 481,000 images. The result goes into `specs/021-dup-scan-progress/validation-results.md`: commit, source folder type, start and end time, final outcome, files checked, bytes read, groups, skipped files, and one mid-comparison cancel with the time it took to stop.
