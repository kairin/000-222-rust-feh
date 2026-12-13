# Validation Results: Feature 021 - Duplicate Scan Progress, Truthful Cancel, and Stale-File Check

## Baseline (`T001`)

- **Date**: 2026-12-05
- **Branch**: `20261205-005854-dup-scan-progress` (created from `main` at `e5f09de`)
- **`cargo test --locked`**: PASS (`266 passed, 0 failed, 3 ignored` across all unit, integration, and performance targets. Neither known unstable test required a retry.)
- **`cargo clippy --locked --all-targets -- -D warnings`**: PASS (`0` warnings)

## Final Gate (`T025`)

| Check | Exit Code | Observed Evidence |
|-------|-----------|-------------------|
| `cargo test --locked` (Run 1) | `0` | `305 passed, 0 failed, 3 ignored` (`156` lib, `29` bin, `120` unit/integration/perf). Zero retries needed. |
| `cargo test --locked` (Run 2) | `0` | `305 passed, 0 failed, 3 ignored`. Zero retries needed. |
| `cargo test --locked` (Run 3) | `0` | `305 passed, 0 failed, 3 ignored`. Zero retries needed. |
| `cargo clippy --locked --all-targets -- -D warnings` | `0` | `0` warnings and `0` errors across all targets. |
| `cargo build --release --locked` | `0` | Built optimized LTO binary `target/release/rust-feh` (`11 MiB`). |
| `git diff --stat Cargo.toml Cargo.lock` | `0` | Empty diff. Zero dependency or lockfile changes (`FR-018`). |
| Core module `egui` import check | `0` | Zero `egui` imports in `src/types.rs`, `src/scanner.rs`, and `src/ui_logic.rs`. |
| `FR-008` timeout and watchdog check | `0` | Zero read timeouts or extra thread spawns in `src/scanner.rs`. |
| `src/main.rs` function length gate | `0` | Every new or modified function in `src/main.rs` is `43` lines or fewer (`<= 50` line limit). |

## Local Folder Walkthrough (`T026`)

Executed the local folder workflow from `specs/021-dup-scan-progress/quickstart.md` section 2 on a 4-file local fixture (`keep.png`, `sub1/extra_touched.png`, `sub2/extra_rewritten.png`, and `other_same_size.png`, each `24 KiB`, so files enter both `Prefix` and `Contents` passes) and verified cancellation and quarantine moves:

1. **Observed status texts**:
   - Running metadata phase: `Checking file metadata: 4 / 4…`
   - Running prefix phase: `Comparing file starts… 16.0 KiB read · 0 group(s) so far · 0 skipped · 0s elapsed · last read 0s ago`
   - Running contents phase: `Comparing file contents… 96.0 KiB read · 1 group(s) so far · 0 skipped · 0s elapsed · last read 0s ago`
   - Pending cancel state (`cancel_keeps_the_job_and_shows_cancelling`): `Cancelling after the current read… last read 0s ago. If this does not change, restart rust-feh.`
   - Cancelled outcome (`cancelled_outcome_publishes_no_groups_and_says_cancelled`): `Duplicate scan cancelled (5 files checked, 4.0 KiB read, 0s)`
   - Completed outcome (`local_folder_quickstart_walkthrough_end_to_end`): `Found 1 exact duplicate group(s) (4 files checked, 96.0 KiB read, 0 skipped, 0s)`
   - Failed outcomes:
     - Worker disconnect: `Duplicate scan failed: the scan stopped without reporting a result`
     - Changed folder contents: `Duplicate scan failed: the folder contents changed during the scan; scan again`
2. **Observed Activity log lines (one line per phase change, one line for the outcome)**:
   - `Duplicate scan: checking file metadata`
   - `Duplicate scan: comparing file starts`
   - `Duplicate scan: comparing file contents`
   - `Found 1 exact duplicate group(s) (4 files checked, 96.0 KiB read, 0 skipped, 0s)`
3. **Observed stale-file quarantine check (one touched identical extra, one rewritten same-size extra)**:
   - `sub1/extra_touched.png` had a newer modification time with identical bytes. The recheck compared bytes, confirmed identity, and moved it to `duplicates/extra_touched.png`.
   - `sub2/extra_rewritten.png` had different bytes of the same `24 KiB` size. It remained in place with its rewritten bytes intact.
   - Observed Activity log warning: `Quarantine duplicate failed: <temp_dir>/sub2/extra_rewritten.png — Skipped <temp_dir>/sub2/extra_rewritten.png: it changed after the scan and no longer matches the kept file`
   - Observed summary status: `Quarantine: 1 moved, 1 skipped or blocked (see Activity log)`

## Owner NAS Walkthrough (`T027` - Pending Owner Execution)

- Pending manual execution by the owner on the mounted NAS folder of about `481,000` images per `specs/021-dup-scan-progress/quickstart.md` section 3 (`SC-007`).
