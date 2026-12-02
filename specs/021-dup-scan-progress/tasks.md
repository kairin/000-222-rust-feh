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

- [ ] T001 Confirm the starting point on branch `20261126-210747-dup-scan-followup`: run `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`, and record the pass counts in `specs/021-dup-scan-progress/validation-results.md` under "Baseline". If `resize_safety::failed_external_in_place_does_not_destroy_fallback_input` or `probe_tests::noisy_output_cannot_block_a_successful_probe` fails, run again and write its name in the file; any other failure stops the work.

---

## Phase 2: Foundational (blocks every user story)

**Purpose**: The shared types, the one status formatter, and compile-only adaptations of existing code, so behaviour stays the same until the stories change it.

**⚠️ CRITICAL**: No user story starts until the checkpoint passes.

- [ ] T002 In `src/types.rs`, add `DuplicateScanPhase` (`Metadata`, `Prefix`, `Contents`), `DuplicateScanOutcome` (`Completed`, `Cancelled`, `Failed(String)`, default `Completed`) and `DuplicateScanProgress` (`phase`, `checked_files`, `total_files`, `bytes_read`, `groups_found`, `skipped_files`) per [data-model.md](data-model.md). Change `DuplicateScanMsg::Progress` to `{ generation, progress: DuplicateScanProgress }`. In `DuplicateScanSummary`, replace `cancelled: bool` with `outcome: DuplicateScanOutcome` and add `bytes_read: u64` and `skipped_files: usize`. Add `recorded_modified: HashMap<PathBuf, SystemTime>` to `DuplicateGroup` and derive `Default` on it. Update the existing unit tests at the bottom of `src/types.rs` and add one test that the three outcomes are distinct values and that the default outcome is `Completed`. (Deps: T001)
- [ ] T003 [P] In `src/scanner.rs`, adapt to the new types without changing behaviour: `collect_stage_a_buckets` sends `Progress { generation, progress }` with `phase: Metadata`; `finish_duplicate_scan` takes the outcome instead of the `cancelled` flag; `build_duplicate_group` sets an empty `recorded_modified`. In `tests/unit/duplicate_scan.rs`, replace each `summary.cancelled` check with the matching `summary.outcome` check (`line 79`, `line 206`) and fix the `Progress` pattern at `line 123`. (Deps: T002)
- [ ] T004 [P] In `src/main.rs`, adapt to the new types without changing behaviour: `ActiveDuplicateJob` stores `progress: DuplicateScanProgress` in place of `checked_files` and `total_files`; `poll_duplicate_job` reads the new `Progress` shape; `apply_duplicate_complete` checks `summary.outcome != Completed` in place of `summary.cancelled`; `render_duplicates_body` reads the counters from `progress`. In `tests/unit/app_inventory.rs`, fix the `Progress { .. }` pattern in `starting_duplicate_scan_opens_the_results_window`. (Deps: T002)
- [ ] T005 [P] Update every `DuplicateGroup { … }` literal to end with `..Default::default()` in `tests/integration/feature_016_actions.rs` (lines 351, 400, 442, 470, 493, 516, 521) and in `tests/unit/ui_logic.rs` (lines 442, 447). (Deps: T002)
- [ ] T006 [P] In `src/ui_logic.rs`, add `DuplicateScanJobState` (`Running(DuplicateScanPhase)`, `Cancelling`, `Finished(DuplicateScanOutcome)`), `DuplicateScanStatusView { state, progress, elapsed, since_last_read }`, `pub fn duplicate_scan_status_line(view: &DuplicateScanStatusView) -> String` and `pub fn format_scan_duration(d: Duration) -> String` (`42s`, `3m 05s`), producing exactly the text in [contracts/status-text.md](contracts/status-text.md). Use the existing `format_byte_size`. Show no percentage and no estimate. The word "cancelled" appears only for `Finished(Cancelled)`. (Deps: T002)
- [ ] T007 In `tests/unit/ui_logic.rs`, add one formatter test per row of the status table in [contracts/status-text.md](contracts/status-text.md): the three running texts, cancelling (including the restart hint), the four finished texts. Add a test that none of the running or cancelling texts contains "%", "remaining" or "ETA", and that the word "cancelled" (lower case) appears only in the `Finished(Cancelled)` text. Add a test that the three finished prefixes differ. Add duration formatting cases (`0s`, `59s`, `60s` as `1m 00s`, `185s` as `3m 05s`). (Deps: T005, T006)

**Checkpoint**: `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` pass, and the app behaves as before.

---

## Phase 3: User Story 1 - Cancel tells the truth and every scan has a clear ending (Priority: P1) 🎯 MVP

**Goal**: Cancel shows "Cancelling after the current read…" until the worker stops. Every scan ends as completed, cancelled, or failed, with different text.

**Independent Test**: Hold one read open, click Cancel, see the cancelling state and no groups. Release the read and see the cancelled outcome.

- [ ] T008 [US1] In `src/scanner.rs`, add the private seam `find_exact_duplicates_with(candidates, current_dir, generation, cancel, tx, reader: &dyn Fn(&Path, u64, usize) -> io::Result<Vec<u8>>)` and make `find_exact_duplicates_streaming` call it with `read_chunk_at`. Thread `reader` through `refine_bucket_from_offset` and `partition_by_chunk`. In `partition_by_chunk`, also check the cancel flag after each completed read, so a cancel that arrives during the last read still ends as `Cancelled`. Per FR-014 a cancelled or failed scan returns no groups. (Deps: T003)
- [ ] T009 [US1] In `tests/unit/duplicate_scan.rs`, add `held_read_cancel_publishes_nothing_until_read_returns`: three files of the same size that need chunk reads; run the scan on a thread with a reader that sends "entered" on one channel and waits on another; after "entered", set the cancel flag; assert that no `Complete` message has arrived; release the reader; assert exactly one `Complete` with outcome `Cancelled` and zero groups. Add `cancel_during_final_read_still_ends_cancelled`. Use no sleeps. (Deps: T008)
- [ ] T010 [US1] In `src/main.rs`: add `cancelling: bool` to `ActiveDuplicateJob`. `cancel_duplicate_scan` sets the flag and `cancelling = true` and keeps the job; it no longer sets "Duplicate scan cancelled". On each poll, write the status from `duplicate_scan_status_line` (states `Running`, `Cancelling`). `Disconnected` with no `Complete` removes the job and sets outcome `Failed("the scan stopped without reporting a result")`. `apply_duplicate_complete` publishes groups only for `Completed`, sets the finished status text for each outcome, and writes the outcome once to the Activity log. `can_start_duplicate_scan` stays false while any job exists, and `render_duplicate_scan_button` shows the three hints from the contract. (Deps: T004, T006)
- [ ] T011 [US1] In `tests/unit/app_inventory.rs`, using a job built by hand with a channel the test owns: `cancel_keeps_the_job_and_shows_cancelling`; `cancelling_disables_a_new_scan_with_the_hint`; `cancelled_outcome_publishes_no_groups_and_says_cancelled`; `dropped_sender_gives_failed_status_and_log_line`; `completed_outcome_shows_groups_and_logs_once`. Each asserts the exact status text from the contract. (Deps: T007, T010)

**Checkpoint**: User Story 1 works on its own. SC-001, SC-002 and SC-006 are covered.

---

## Phase 4: User Story 2 - See what the scan is doing while it compares files (Priority: P2)

**Goal**: The status names the phase and shows figures that move during both comparison phases.

**Independent Test**: Scan a folder with same-size files; progress arrives in both comparison phases and the figures never go down.

- [ ] T012 [US2] In `src/scanner.rs`, send `Progress` on every phase change (`Prefix` when stage B starts, `Contents` when stage C starts) and, inside the chunk loop, after completed reads at most once per 100 ms (compare `Instant::now()` with the time of the last send). Track `bytes_read` (sum of bytes returned by completed reads), `groups_found` and `skipped_files` (read or metadata failures) and copy them into the final summary. Do not send percentages. (Deps: T008)
- [ ] T013 [US2] In `tests/unit/duplicate_scan.rs`, add `progress_arrives_in_prefix_and_contents_phases`, `progress_counters_never_decrease`, and `skipped_files_counts_unreadable_candidates` (a reader that fails for one file). Assert on the messages only; use no sleeps. (Deps: T009, T012)
- [ ] T014 [US2] In `src/main.rs`: add `started_at`, `last_progress_at` and `logged_phase` to `ActiveDuplicateJob`. On each poll, reset `last_progress_at` when `bytes_read` or `checked_files` grew, build the `DuplicateScanStatusView`, and write the resulting text to `self.status`. `render_duplicates_body` shows the same text, taken from one helper method used by both places. Write one Activity log line per phase change using `logged_phase`. Remove the old "Checking file metadata" and "Comparing file contents…" labels. (Deps: T010)
- [ ] T015 [US2] In `tests/unit/app_inventory.rs`: `panel_and_session_status_show_the_same_text`; `phase_changes_are_logged_once_each`; `stalled_read_grows_time_since_last_read` (move `last_progress_at` back by hand and assert the text changes while the byte figure does not). (Deps: T011, T014)

**Checkpoint**: User Stories 1 and 2 both work. SC-003 is covered.

---

## Phase 5: User Story 3 - An old scan never changes what a new folder shows (Priority: P2)

**Goal**: Nothing from a scan of an earlier folder reaches a newly opened folder, even when its worker finishes late.

**Independent Test**: Start a scan for folder A, open folder B, deliver A's result late, and see B unchanged.

- [ ] T016 [US3] In `src/main.rs`: add `detached: bool` to `ActiveDuplicateJob`. `cancel_and_clear_duplicates` sets the cancel flag, sets `detached = true`, clears the shown groups and results revision, and keeps the job. For a detached job, `poll_duplicate_job` never writes `self.status` and never publishes groups; when the job ends it only removes the job. While a detached job exists, the scan button shows the "previous folder's scan" hint from the contract. (Deps: T014)
- [ ] T017 [US3] In `tests/unit/app_inventory.rs`: `late_result_from_an_old_folder_is_discarded` (status and groups of the new folder unchanged after a late `Complete`); `detached_job_keeps_new_scan_disabled_until_it_stops`; `folder_change_during_cancel_shows_clean_state`. (Deps: T015, T016)

**Checkpoint**: Stories 1 to 3 work. SC-004 is covered.

---

## Phase 6: User Story 4 - A file changed after the scan is not moved to quarantine (Priority: P3)

**Goal**: At quarantine, changed files are re-compared by bytes. A real change is skipped with a warning; a touched but identical file still moves.

**Independent Test**: Rewrite one extra file with different bytes of the same size, run the move, and see that file stay in place with a warning.

- [ ] T018 [US4] In `src/scanner.rs`, record each candidate's modification time in `collect_stage_a_buckets` (from the `symlink_metadata` it already reads) and give every group built by `build_duplicate_group` a `recorded_modified` entry for each member. Members without a readable time get no entry. (Deps: T012)
- [ ] T019 [P] [US4] In `src/ui_logic.rs`, change `quarantine_group_extras` per R10 of [research.md](research.md): first recheck size and modification time of each member against `group.byte_len` and `recorded_modified` (a missing entry counts as changed). Pick the first kept member that exists as the reference. No reference: every extra gets an error ("Not moved: the kept file no longer exists", FR-019). Reference changed: compare each extra with it using `files_identical`; if any differs, every extra gets an error and nothing moves (FR-017). Reference unchanged: re-compare only changed extras; identical ones move, different or missing ones get an error and are skipped (FR-016). Use the warning texts from the contract. Do not add a new result type. (Deps: T006, T002)
- [ ] T020 [US4] In `tests/integration/feature_016_actions.rs`, inside `mod feature_020_duplicates`, add tests that use temp directories and `File::set_modified`: `rewritten_same_size_extra_is_skipped_with_warning`; `touched_but_identical_extra_still_moves`; `changed_kept_file_that_differs_moves_nothing`; `touched_kept_file_that_still_matches_moves_extras`; `missing_kept_file_moves_nothing`; `missing_extra_is_skipped_and_others_move`; `group_without_recorded_times_is_rechecked_by_bytes`. Assert that every file not moved is unchanged. (Deps: T005, T019)
- [ ] T021 [US4] In `tests/unit/duplicate_scan.rs`, add `scanned_groups_record_modification_times_for_every_member`. (Deps: T013, T018)
- [ ] T022 [US4] In `src/main.rs`, in `quarantine_duplicate_group`, when one or more files were skipped or blocked, set `self.status` to a message that gives the moved count and the skipped count and points to the Activity log, in addition to the per-file log lines that already exist. Keep the function at 50 lines or fewer by moving helpers out. (Deps: T016, T019)

**Checkpoint**: All four stories work. SC-005 is covered.

---

## Phase 7: Polish and Cross-Cutting Concerns

- [ ] T023 [P] Update `README.md` (Duplicates section: phases, the three outcomes, the cancelling state, the restart hint, the stale-file recheck) and add a dated entry to `CHANGELOG.md`. (Deps: T022)
- [ ] T024 [P] Add feature 021 to the ledger in `docs/PROJECT-HISTORY.md`, and update the "Current status" paragraph in `AGENTS.md` to point at `specs/021-dup-scan-progress/`. (Deps: T022)
- [ ] T025 Run the final gate and record the results in `specs/021-dup-scan-progress/validation-results.md`: `cargo test --locked` three times (name any of the two known unstable tests if one fails), `cargo clippy --locked --all-targets -- -D warnings`, `cargo build --release`, `git diff --stat Cargo.toml Cargo.lock` empty, no `egui` import in `src/types.rs`, `src/scanner.rs` or `src/ui_logic.rs`, and every new or changed `src/main.rs` function at 50 lines or fewer. (Deps: T021, T022, T023, T024)
- [ ] T026 Walk through [quickstart.md](quickstart.md) section 2 on a local folder and write the observed status texts and Activity log lines into `specs/021-dup-scan-progress/validation-results.md`. (Deps: T025)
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
