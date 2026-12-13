# Contract: Status and Activity Log Text

The app's user interface is its only external interface. This contract fixes the text that tests assert on. One function produces the status line: `ui_logic::duplicate_scan_status_line`. The Duplicates panel and Session status both show its result (FR-011).

Sizes use the app's existing human-readable size format. Durations use whole seconds below one minute (`42s`) and minutes and seconds above (`3m 05s`).

## Status line

| State | Text | Spec |
|-------|------|------|
| Running, metadata | `Checking file metadata: {checked} / {total}…` | FR-001 |
| Running, file starts | `Comparing file starts… {bytes} read · {groups} group(s) so far · {skipped} skipped · {elapsed} elapsed · last read {since} ago` | FR-001, FR-002 |
| Running, file contents | `Comparing file contents… {bytes} read · {groups} group(s) so far · {skipped} skipped · {elapsed} elapsed · last read {since} ago` | FR-001, FR-002 |
| Cancelling | `Cancelling after the current read… last read {since} ago. If this does not change, restart rust-feh.` | FR-007, FR-009, FR-010 |
| Completed, groups found | `Found {groups} exact duplicate group(s) ({checked} files checked, {bytes} read, {skipped} skipped, {elapsed})` | FR-005 |
| Completed, none found | `No exact duplicates found ({checked} files checked, {bytes} read, {skipped} skipped, {elapsed})` | FR-005 |
| Cancelled | `Duplicate scan cancelled ({checked} files checked, {bytes} read, {elapsed})` | FR-005 |
| Failed | `Duplicate scan failed: {reason}` | FR-005, FR-006 |

Rules:

- No percentage and no time estimate in any comparison text (FR-003).
- The word `cancelled` appears only in the Cancelled row (FR-007).
- The three finished texts start with different words: `Found` or `No exact duplicates`, `Duplicate scan cancelled`, `Duplicate scan failed` (FR-005, SC-006).

## Scan button while a job exists

| Situation | Disabled hint | Spec |
|-----------|---------------|------|
| Scan running | `An exact duplicate scan is in progress` | existing |
| Cancel pending | `Waiting for the cancelled scan to stop` | FR-009 |
| Old folder's scan still stopping | `Waiting for the previous folder's scan to stop` | FR-009, FR-013 |

## Activity log

One line per event, once per scan (FR-012):

| Event | Line |
|-------|------|
| Phase change | `Duplicate scan: checking file metadata` / `Duplicate scan: comparing file starts` / `Duplicate scan: comparing file contents` |
| Outcome | The finished status text from the table above |

A phase line is written once when the scan enters that phase. Because comparison runs in two whole-folder passes, the phase moves forward only (`Metadata` → `Prefix` → `Contents`).

## Quarantine warnings

Each is the error text for one file in the existing per-file result list, and is logged as a quarantine action outcome.

| Situation | Text | Spec |
|-----------|------|------|
| Extra changed and differs from the kept file | `Skipped {file}: it changed after the scan and no longer matches the kept file` | FR-016 |
| Extra no longer exists | `Skipped {file}: it no longer exists` | FR-016 |
| Kept file changed and the group no longer matches | `Not moved: the kept file {keep} changed after the scan and the group no longer matches` | FR-017 |
| No kept file exists | `Not moved: the kept file no longer exists` | FR-019 |
