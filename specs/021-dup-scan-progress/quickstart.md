# Quickstart: Validating Duplicate Scan Progress, Truthful Cancel, and Stale-File Check

Run everything from the repository root on the feature branch.

## Prerequisites

- Rust stable with `cargo` and `clippy` (`cargo clippy --version` works).
- `feh` installed for the manual steps.
- For the NAS walkthrough: the network folder of about 481,000 images, mounted.

## 1. Automated checks

```bash
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Expected: every target passes and clippy prints no warnings. Two older tests are known to fail now and then (`resize_safety::failed_external_in_place_does_not_destroy_fallback_input`, `probe_tests::noisy_output_cannot_block_a_successful_probe`). If one of them fails, run again and record it by name. Any other failure is a real failure.

Tests that prove the spec (names are fixed by the tasks):

| Proves | Where | Expected |
|--------|-------|----------|
| Held read: cancel shows cancelling, no groups, then cancelled (SC-001, SC-002) | `tests/unit/duplicate_scan.rs`, `tests/unit/app_inventory.rs` | A reader blocked on a channel; after cancel no `Complete` arrives; after release the outcome is `Cancelled` with zero groups |
| Progress in both comparison phases, counters never go down (SC-003) | `tests/unit/duplicate_scan.rs` | Messages include `Prefix` and `Contents`; `bytes_read` and `groups_found` are non-decreasing |
| Late result from an old folder is discarded (SC-004) | `tests/unit/app_inventory.rs` | Status and groups of the new folder are unchanged |
| Worker stops without reporting gives failed (SC-006) | `tests/unit/app_inventory.rs` | Dropping the sender gives the failed status text |
| Three outcomes have different text (SC-006) | `tests/unit/ui_logic.rs` | Formatter cases match [contracts/status-text.md](contracts/status-text.md) |
| Rewritten same-size extra is not moved (SC-005) | `tests/integration/feature_016_actions.rs` | The file is still in place and its result is an error that names it |
| Touched but identical file still moves (FR-016, FR-017) | `tests/integration/feature_016_actions.rs` | The move succeeds after the re-compare |
| Kept file changed and differs: nothing moves (FR-017) | `tests/integration/feature_016_actions.rs` | Every extra has an error result and stays in place |

## 2. Manual check on a local folder

1. `cargo run --release`, open a folder that has a few duplicate images and some larger same-size files.
2. Click **Scan for exact duplicates**. The status names each phase, and the figures move during comparison.
3. Open **Tools → Session status and inventory**. The text matches the Duplicates panel.
4. Start a scan again and click **Cancel**. The status reads "Cancelling after the current read…" and then "Duplicate scan cancelled …". The scan button is disabled in between.
5. Open **Tools → Activity log**. Each phase and the outcome appear once per scan.
6. Scan to completion. Outside the app, run `touch` on one extra file and overwrite another extra with different bytes of the same size. Click **Move to quarantine**. The touched file moves; the overwritten file stays and a warning names it.

## 3. NAS walkthrough (owner)

1. Open the NAS folder and wait for the listing to finish.
2. Start the duplicate scan. Note the start time.
3. During "Comparing file contents…", click **Cancel** once. Note how long the status stays in the cancelling state and that it ends as cancelled.
4. Start the scan again and let it finish.
5. Write to `specs/021-dup-scan-progress/validation-results.md`: commit hash, how the folder is mounted, start and end times, final outcome, files checked, bytes read, groups, skipped files, and the cancel timing from step 3 (SC-007).

Do not run a quarantine move on the NAS folder as part of this walkthrough unless the owner chooses to.
