# Tasks: Duplicate Scan Progress, Truthful Cancel, and Stale-File Check

**Input**: Design documents from `specs/021-dup-scan-progress/`

**Prerequisites**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/status-text.md](contracts/status-text.md), [quickstart.md](quickstart.md)

**Tests**: Included. The spec requires automated tests for each user story (see "How it is verified" in the feature request and SC-001 to SC-006).

**Organization**: Tasks are grouped by user story. Stories 1 to 3 all edit `src/main.rs`, so their `src/main.rs` tasks run one after another.

## Format: `- [ ] T### [P?] [US?] Description with file path (Deps: ...)`

- **[P]**: can run in parallel with other [P] tasks of the same phase (different files, no unfinished dependency).
- **[US#]**: the user story from `spec.md`. Setup, Foundational and Polish tasks have no story label.
- Each file has one writer at a time. Where two tasks name the same file, the second lists the first in its Deps.

## Constraints that apply to every task

- Rust standard library only. Do not edit `Cargo.toml` or `Cargo.lock`.
- Core logic stays in `src/types.rs`, `src/scanner.rs` and `src/ui_logic.rs` with no `egui` imports. `src/main.rs` stays thin glue, and each new or changed function in it stays at 50 lines or fewer.
- No file is ever deleted. No new saved state or files on disk. No network.
- Status and log text must match [contracts/status-text.md](contracts/status-text.md) exactly.
- Every task ends with `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` passing, except between the first and last Foundational task, where the build may not compile yet.

---

## Phase 1: Setup

- [X] T001 Confirm the starting point on a fresh `YYYYMMDD-HHMMSS-dup-scan-progress` branch (`20261205-005854-dup-scan-progress`) from `main`: run `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`, and record the pass counts in `specs/021-dup-scan-progress/validation-results.md` under "Baseline". If `resize_safety::failed_external_in_place_does_not_destroy_fallback_input` or `probe_tests::noisy_output_cannot_block_a_successful_probe` fails, run again and write its name in the file; any other failure stops the work.

---

## Phase 2: Foundational (blocks every user story)

**Purpose**: The shared types, the one status formatter, and compile-only adaptations of existing code, so behaviour stays the same until the stories change it.

**⚠️ CRITICAL**: No user story starts until the checkpoint passes.

- [X] T002 In `src/types.rs`, add `DuplicateScanPhase` (`Metadata`, `Prefix`, `Contents`), `DuplicateScanOutcome` (`Completed`, `Cancelled`, `Failed(String)`, default `Completed`) and `DuplicateScanProgress` (`phase`, `checked_files`, `total_files`, `bytes_read`, `groups_found`, `skipped_files`) per [data-model.md](data-model.md). Change `DuplicateScanMsg::Progress` to `{ generation, progress: DuplicateScanProgress }`. In `DuplicateScanSummary`, replace `cancelled: bool` with `DuplicateScanSummary.outcome: DuplicateScanOutcome` and add `DuplicateScanSummary.bytes_read: u64` and `DuplicateScanSummary.skipped_files: usize` per [data-model.md](data-model.md). Add `DuplicateGroup.recorded_modified: HashMap<PathBuf, SystemTime>` per [data-model.md](data-model.md) and derive `Default` on `DuplicateGroup`. Update the existing unit tests at the bottom of `src/types.rs` and add one test that the three outcomes are distinct values and that the default outcome is `Completed`. (Deps: T001)
- [X] T003 [P] In `src/scanner.rs`, adapt to the new types without changing behaviour: `collect_stage_a_buckets` sends `Progress { generation, progress }` with `phase: Metadata`; `finish_duplicate_scan` takes the outcome instead of the `cancelled` flag; `build_duplicate_group` sets an empty `recorded_modified`. In `tests/unit/duplicate_scan.rs`, replace each `summary.cancelled` check with the matching `summary.outcome` check and fix the `Progress` pattern. (Deps: T002)
- [X] T004 [P] In `src/main.rs`, adapt to the new types without changing behaviour: `ActiveDuplicateJob` stores `ActiveDuplicateJob.progress: DuplicateScanProgress` per [data-model.md](data-model.md) in place of `checked_files` and `total_files`; `poll_duplicate_job` reads the new `Progress` shape; `apply_duplicate_complete` checks `DuplicateScanSummary.outcome != Completed` per [data-model.md](data-model.md) in place of `summary.cancelled`; `render_duplicates_body` reads the counters from `progress`. (Deps: T002)
- [X] T005 [P] Update every `DuplicateGroup { … }` literal to end with `..Default::default()` in `tests/integration/feature_016_actions.rs` and in `tests/unit/ui_logic.rs`. (Deps: T002)
- [X] T006 [P] In `src/ui_logic.rs`, add `DuplicateScanJobState` (`Running(DuplicateScanPhase)`, `Cancelling`, `Finished(DuplicateScanOutcome)`), `DuplicateScanStatusView { state, progress, elapsed, since_last_read }` per [data-model.md](data-model.md), `pub fn duplicate_scan_status_line(view: &DuplicateScanStatusView) -> String` and `pub fn format_scan_duration(d: Duration) -> String` (`42s`, `3m 05s`), producing exactly the text in [contracts/status-text.md](contracts/status-text.md). Use the existing `format_byte_size`. Show no percentage and no estimate. The word "cancelled" appears only for `Finished(Cancelled)`. (Deps: T002)
- [X] T007 In `tests/unit/ui_logic.rs`, add one formatter test per row of the status table in [contracts/status-text.md](contracts/status-text.md): the three running texts, cancelling (including the restart hint), the four finished texts. Add a test that none of the running or cancelling texts contains "%", "remaining" or "ETA", and that the word "cancelled" (lower case) appears only in the `Finished(Cancelled)` text. Add a test that the three finished prefixes differ. Add duration formatting cases (`0s`, `59s`, `60s` as `1m 00s`, `185s` as `3m 05s`). (Deps: T005, T006)

**Checkpoint**: `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` pass, and the app behaves as before.

---

## Phase 3: User Story 1 - Cancel tells the truth and every scan has a clear ending (Priority: P1) 🎯 MVP

**Goal**: Cancel shows "Cancelling after the current read…" until the worker stops. Every scan ends as completed, cancelled, or failed, with different text.

**Independent Test**: Hold one read open, click Cancel, see the cancelling state and no groups. Release the read and see the cancelled outcome.

- [X] T008 [US1] In `src/scanner.rs`, add the private seam `find_exact_duplicates_with(candidates, current_dir, generation, cancel, tx, reader: &dyn Fn(&Path, u64, usize) -> io::Result<Vec<u8>>)` and make `find_exact_duplicates_streaming` call it with `read_chunk_at`. Thread `reader` through `refine_bucket_from_offset` and `partition_by_chunk`. In `partition_by_chunk`, also check the cancel flag after each completed read, so a cancel that arrives during the last read still ends as `Cancelled`. Per FR-014 a cancelled or failed scan returns no groups. **Apply together with T028.** (Deps: T003)
- [X] T009 [US1] In `tests/unit/duplicate_scan.rs`, add `held_read_cancel_publishes_nothing_until_read_returns`: three files of the same size that need chunk reads; run the scan on a thread with a reader that sends "entered" on one channel and waits on another; after "entered", set the cancel flag; assert that no `Complete` message has arrived; release the reader; assert exactly one `Complete` with outcome `Cancelled` and zero groups. Add `cancel_during_final_read_still_ends_cancelled`. Use no sleeps. (Deps: T008)
- [X] T010 [US1] In `src/main.rs`: add `ActiveDuplicateJob.cancelling: bool` per [data-model.md](data-model.md). `cancel_duplicate_scan` sets the flag and `cancelling = true` and keeps the job; it no longer sets "Duplicate scan cancelled". Render live status from one shared helper (see T029) instead of overwriting `self.status` on each poll, and route all end-of-scan outcomes through the pure decision helper in `ui_logic` (see T030). `can_start_duplicate_scan` stays false while any job exists, and `render_duplicate_scan_button` shows the three hints from the contract. **Apply together with T029 and T030.** (Deps: T004, T006)
- [X] T011 [US1] In `tests/unit/app_inventory.rs`, using a job built by hand with a channel the test owns: `cancel_keeps_the_job_and_shows_cancelling`; `cancelling_disables_a_new_scan_with_the_hint`; `cancelled_outcome_publishes_no_groups_and_says_cancelled`; `dropped_sender_gives_failed_status_and_log_line`; `completed_outcome_shows_groups_and_logs_once`. Each asserts the exact status text from the contract. (Deps: T007, T010)

**Checkpoint**: User Story 1 works on its own. SC-001, SC-002 and SC-006 are covered.

---

## Phase 4: User Story 2 - See what the scan is doing while it compares files (Priority: P2)

**Goal**: The status names the phase and shows figures that move during both comparison phases.

**Independent Test**: Scan a folder with same-size files; progress arrives in both comparison phases and the figures never go down.

- [X] T012 [US2] In `src/scanner.rs`, send `Progress` on every phase change (`Prefix` when stage B starts, `Contents` when stage C starts) and, inside the chunk loop, after completed reads at most once per 100 ms (compare `Instant::now()` with the time of the last send). Track `DuplicateScanProgress.bytes_read` (sum of bytes returned by completed reads), `DuplicateScanProgress.groups_found` and `DuplicateScanProgress.skipped_files` (read or metadata failures) and copy them into `DuplicateScanSummary.bytes_read` and `DuplicateScanSummary.skipped_files` per [data-model.md](data-model.md). Do not send percentages. **Apply together with T028 and T032.** (Deps: T008)
- [X] T013 [US2] In `tests/unit/duplicate_scan.rs`, add `progress_arrives_in_prefix_and_contents_phases`, `progress_counters_never_decrease`, and `skipped_files_counts_unreadable_candidates` (a reader that fails for one file). Assert on the messages only; use no sleeps. (Deps: T009, T012)
- [X] T014 [US2] In `src/main.rs`: add `ActiveDuplicateJob.started_at`, `ActiveDuplicateJob.last_progress_at` and `ActiveDuplicateJob.logged_phase` per [data-model.md](data-model.md). On each poll, reset `last_progress_at` when any counter of the received progress differs from the stored one (see T032), and show the live text in both `render_duplicates_body` and `render_session_status_body` from one helper without overwriting `self.status` (see T029). Write one Activity log line per phase change using `logged_phase`. Remove the old "Checking file metadata" and "Comparing file contents…" labels. **Apply together with T029 and T032.** (Deps: T010)
- [X] T015 [US2] In `tests/unit/app_inventory.rs`: `panel_and_session_status_show_the_same_text`; `phase_changes_are_logged_once_each`; `stalled_read_grows_time_since_last_read` (move `last_progress_at` back by hand and assert the text changes while the byte figure does not). (Deps: T011, T014)

**Checkpoint**: User Stories 1 and 2 both work. SC-003 is covered.

---

## Phase 5: User Story 3 - An old scan never changes what a new folder shows (Priority: P2)

**Goal**: Nothing from a scan of an earlier folder reaches a newly opened folder, even when its worker finishes late.

**Independent Test**: Start a scan for folder A, open folder B, deliver A's result late, and see B unchanged.

- [X] T016 [US3] In `src/main.rs`: add `ActiveDuplicateJob.detached: bool` per [data-model.md](data-model.md). `cancel_and_clear_duplicates` sets the cancel flag, sets `detached = true`, clears the shown groups and results revision, and keeps the job. For a detached job, `poll_duplicate_job` never writes `self.status` and never publishes groups; when the job ends it logs the outcome once (per T030) and removes the job. While a detached job exists, the scan button shows the "previous folder's scan" hint from the contract. **Apply together with T029 and T030.** (Deps: T014)
- [X] T017 [US3] In `tests/unit/app_inventory.rs`: `late_result_from_an_old_folder_is_discarded` (status and groups of the new folder unchanged after a late `Complete`); `detached_job_keeps_new_scan_disabled_until_it_stops`; `folder_change_during_cancel_shows_clean_state`. (Deps: T015, T016)

**Checkpoint**: Stories 1 to 3 work. SC-004 is covered.

---

## Phase 6: User Story 4 - A file changed after the scan is not moved to quarantine (Priority: P3)

**Goal**: At quarantine, changed files are re-compared by bytes. A real change is skipped with a warning; a touched but identical file still moves.

**Independent Test**: Rewrite one extra file with different bytes of the same size, run the move, and see that file stay in place with a warning.

- [X] T018 [US4] In `src/scanner.rs`, record each candidate's modification time in `collect_stage_a_buckets` (from the `symlink_metadata` it already reads) and give every group built by `build_duplicate_group` a `DuplicateGroup.recorded_modified` entry per [data-model.md](data-model.md) for each member. Members without a readable time get no entry. (Deps: T012)
- [X] T019 [P] [US4] In `src/ui_logic.rs`, change `quarantine_group_extras` per R10 of [research.md](research.md), `DuplicateGroup.recorded_modified` in [data-model.md](data-model.md), and T031: fail closed before creating the quarantine directory, stat with `symlink_metadata` requiring regular files, recheck size and modification time of each member against `group.byte_len` and `recorded_modified` (a missing entry counts as changed), treat any compare error as "differs", and handle kept/extra re-compare per FR-016, FR-017, FR-019. Use the warning texts from the contract. Do not add a new result type. **Apply together with T031.** (Deps: T006, T002)
- [X] T020 [US4] In `tests/integration/feature_016_actions.rs`, inside `mod feature_020_duplicates`, add tests that use temp directories and `File::set_modified`: `rewritten_same_size_extra_is_skipped_with_warning`; `touched_but_identical_extra_still_moves`; `changed_kept_file_that_differs_moves_nothing`; `touched_kept_file_that_still_matches_moves_extras`; `missing_kept_file_moves_nothing`; `missing_extra_is_skipped_and_others_move`; `group_without_recorded_times_is_rechecked_by_bytes`. Assert that every file not moved is unchanged. (Deps: T005, T019)
- [X] T021 [US4] In `tests/unit/duplicate_scan.rs`, add `scanned_groups_record_modification_times_for_every_member`. (Deps: T013, T018)
- [X] T022 [US4] In `src/main.rs`, in `quarantine_duplicate_group`, when one or more files were skipped or blocked, set `self.status` to a message that gives the moved count and the skipped count and points to the Activity log, in addition to the per-file log lines that already exist. Keep the function at 50 lines or fewer by moving helpers out. (Deps: T016, T019)

**Checkpoint**: All four stories work. SC-005 is covered.

---

## Phase 7: Polish and Cross-Cutting Concerns

- [X] T023 [P] Update `README.md` (Duplicates section: phases, the three outcomes, the cancelling state, the restart hint, the stale-file recheck) and add a dated entry to `CHANGELOG.md`. (Deps: T022)
- [X] T024 [P] Add feature 021 to the ledger in `docs/PROJECT-HISTORY.md`, and update the "Current status" paragraph in `AGENTS.md` to point at `specs/021-dup-scan-progress/`. (Deps: T022)
- [X] T025 Run the final gate and record the results in `specs/021-dup-scan-progress/validation-results.md`: `cargo test --locked` three times (name any of the two known unstable tests if one fails), `cargo clippy --locked --all-targets -- -D warnings`, `cargo build --release`, `git diff --stat Cargo.toml Cargo.lock` empty, no `egui` import in `src/types.rs`, `src/scanner.rs` or `src/ui_logic.rs`, and every new or changed `src/main.rs` function at 50 lines or fewer. (Deps: T021, T022, T023, T024)
- [X] T026 Walk through [quickstart.md](quickstart.md) section 2 on a local folder and write the observed status texts and Activity log lines into `specs/021-dup-scan-progress/validation-results.md`. (Deps: T025)
- [ ] T027 **Owner**: run the NAS walkthrough from [quickstart.md](quickstart.md) section 3 on the folder of about 481,000 images, and record commit hash, mount type, start and end times, final outcome, files checked, bytes read, groups, skipped files, and the mid-comparison cancel timing in `specs/021-dup-scan-progress/validation-results.md` (SC-007). Do not run a quarantine move on that folder as part of it. (Deps: T026)

---

## Dependencies and Execution Order

### Phase dependencies

- Phase 1 (T001) first. Phase 2 (T002 to T007) blocks all stories.
- Within Phase 2, after T002: T003, T004, T005 and T006 can run in parallel (they edit different files). T007 waits for T005 and T006.
- Stories run in priority order because their `src/main.rs` and `src/scanner.rs` tasks share files: US1 (T008 to T011), then US2 (T012 to T015), then US3 (T016, T017).
- US4 can start its `src/ui_logic.rs` task (T019) and its integration tests (T020) as soon as Phase 2 is done. Its scanner task (T018) waits for T012, and its `src/main.rs` task (T022) waits for T016.
- Polish follows all stories. T027 is last and is done by the owner.

### Dependency graph

```text
T001 → T002 ─┬→ T003 ─→ T008 → T009 ─────────────────────────┐
             ├→ T004 ─┐                                       │
             ├→ T005 ─┼→ T007 ──────────────→ T011 → T015 → T017
             └→ T006 ─┘          T004,T006 → T010 → T014 → T016 ─→ T022
                                T008 → T012 → T013 → T021        ↑
                                       └→ T018 ──────────────────┘
                     T002,T006 → T019 → T020 (also needs T005)
T021, T022, T023, T024 → T025 → T026 → T027
```

### Parallel opportunities

- After T002: T003, T004, T005, T006.
- After Phase 2: T019 can run next to T008 (different files), and T020 can run next to T009 and T011.
- T023 and T024 together.

---

## Implementation Strategy

### MVP first (User Story 1 only)

1. T001 and Phase 2 (T002 to T007).
2. Phase 3 (T008 to T011).
3. Stop and check: the held-read test passes, Cancel shows the cancelling state, and the three outcomes read differently. This alone removes the false "cancelled" message.

### Incremental delivery

1. Add User Story 2 for the figures, then User Story 3 for the late-result protection, then User Story 4 for the quarantine recheck. Each story leaves the tests green.
2. Do the polish tasks, then the owner's NAS walkthrough.

### Parallel team strategy

One owner per file at a time:

| Owner | Files | Tasks |
|-------|-------|-------|
| A | `src/types.rs`, `src/scanner.rs`, `tests/unit/duplicate_scan.rs` | T002, T003, T008, T009, T012, T013, T018, T021 |
| B | `src/main.rs`, `tests/unit/app_inventory.rs` | T004, T010, T011, T014, T015, T016, T017, T022 |
| C | `src/ui_logic.rs`, `tests/unit/ui_logic.rs`, `tests/integration/feature_016_actions.rs` | T005, T006, T007, T019, T020 |

Owner A finishes T002 first; B and C wait for it. Files named in two rows must stay with one owner.

## Notes

- Out of scope, as in the spec: run history, a status command, pause and resume, restart recovery, MP4 or video, similarity matching, read timeouts, thumbnails.
- The byte-compare and no-overwrite fixes for quarantine moves are done (feature 020 tasks T023 and T024). T019 reuses `files_identical` from that work.
- Commit after each task or each checkpoint, on the feature branch. Never delete a branch and never push without approval.

---

## Phase 8: Convergence

**Order**: these tasks correct open tasks above. Do each one together with the task it names, not after Phase 7.

- [X] T028 With T008 and T012, in `src/scanner.rs`, run the comparison as two whole-folder passes so the phase only moves forward (`Metadata` → `Prefix` → `Contents`): pass 1 does the offset-0 prefix partition for every size bucket, pushes the groups it can already confirm, and collects the surviving classes with their `byte_len`; pass 2 calls `refine_bucket_from_offset` on each survivor, starting after the prefix. Send exactly one unthrottled `Progress` per phase change (two per scan); all other sends stay under the 100 ms throttle. The scan still holds at most one open file. In `tests/unit/duplicate_scan.rs`, add `phase_never_goes_back` with three or more size buckets that each reach the contents pass. This replaces the "can go back from Contents to Prefix" note in data-model.md. Per FR-001, FR-012, plan: Performance Goals (contradicts)
- [X] T029 With T010, T014 and T016, in `src/main.rs`, do not write the running or cancelling text to `self.status` on each poll. Add one helper `duplicate_scan_status_text(&self) -> Option<String>` that returns the `duplicate_scan_status_line` text for a job that is not detached, and `None` otherwise. `render_duplicates_body` and `render_session_status_body` both show it, the second as its own line next to `self.status`; `status_text_for_copy` includes it. Write `self.status` only once, at the outcome. Show the Cancel button only while the job is running, not while cancelling or detached. In `tests/unit/app_inventory.rs`, add `other_status_messages_survive_a_running_scan` and `detached_job_shows_no_scan_text`. This replaces "writes the result to `self.status` on each poll" in research R7. Per FR-011, SC-008, US3/AC1 (contradicts)
- [X] T030 With T010 and T016, in `src/ui_logic.rs`, add one pure function that decides how a scan ends, and call it from `poll_duplicate_job` and `apply_duplicate_complete`. Inputs: the worker's result (an outcome, or none when the channel disconnected), `cancelling`, `detached`, and whether the file list revision still matches. Output: the final outcome, whether to publish groups, whether to write the status, and whether to log. Rules: disconnected gives `Failed("the scan stopped without reporting a result")`; `cancelling` with any worker result gives `Cancelled` and no groups; `Completed` with a changed file list gives `Failed("the folder contents changed during the scan; scan again")` and no groups, never a silent return; a detached job publishes nothing and writes no status but logs its outcome once. In `tests/unit/ui_logic.rs`, add one table test with a row for every input combination. Per FR-005, FR-012, FR-014, US1/AC2 (partial)
- [X] T031 With T019 and T020, in `src/ui_logic.rs`, make the recheck in `quarantine_group_extras` fail closed: read each member with `std::fs::symlink_metadata` and count a member that is not a regular file as changed and not matching; treat an `Err` from `files_identical` as "differs", except a missing extra, which gets the "no longer exists" text; do the whole recheck before `create_dir_all(dest_dir)`, so a group that is fully blocked creates no folder. In `tests/integration/feature_016_actions.rs`, add `extra_replaced_by_symlink_to_kept_file_is_not_moved`, `kept_file_replaced_by_symlink_to_extra_moves_nothing` and `blocked_group_creates_no_quarantine_folder`. Per FR-015, FR-016, FR-017, FR-019 (partial)
- [X] T032 With T012 and T014: in `src/scanner.rs`, add the number of paths in the inode class to `skipped_files` when a class is skipped, and count the short-read ("unexpected EOF") branch of `partition_by_chunk` as skipped; in `src/main.rs`, reset `last_progress_at` when any counter of the received progress differs from the stored one, not only `bytes_read` or `checked_files`. Extend `skipped_files_counts_unreadable_candidates` with a hard-linked pair and a short read, and add `failed_reads_reset_time_since_last_read` in `tests/unit/app_inventory.rs`. Per FR-002 (partial)
