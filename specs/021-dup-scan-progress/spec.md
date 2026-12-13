# Feature Specification: Duplicate Scan Progress, Truthful Cancel, and Stale-File Check

**Feature Directory**: `specs/021-dup-scan-progress`

**Feature Branch**: `20261126-210747-dup-scan-followup`

**Created**: 2026-11-26

**Status**: Draft

**Input**: User description: "Duplicate scan progress, truthful cancel, and a stale-file check before quarantine." Feature 020 shipped exact duplicate detection and quarantine. On a NAS folder of about 481,000 images the user could not tell what the scan was doing. The counter advanced only while file metadata was collected, then sat still during content comparison. Clicking Cancel showed "Duplicate scan cancelled" at once, although the worker could still be inside a read that had not returned. The scan's final outcome on that folder was never captured.

## Clarifications

### Session 2026-11-26

- Q: When the kept file of a group has changed since the scan, what should the app do with that group at quarantine time? → A: Re-compare the bytes of that group's files at move time. If they are still identical, move the extras as normal. If not, move nothing from the group and warn.
- Q: When a file that is about to be moved has changed since the scan, should the app re-compare its bytes the same way, or keep skipping it? → A: Re-compare it against the kept file. If still identical, move it. If different, skip it with a warning and handle the other files normally.

## User Scenarios & Testing *(mandatory)*

The user is one person who scans large local or network folders for exact duplicates. They need to see whether reads are progressing, whether a cancel is still pending, and how the scan ended. They must never lose a file.

### User Story 1 - Cancel tells the truth and every scan has a clear ending (Priority: P1)

The user starts a duplicate scan on a large network folder and later clicks Cancel. The status says that the cancel is waiting for the current read. It changes to cancelled only when the scan has really stopped. Every scan ends as completed, cancelled, or failed, and the user can tell which.

**Why this priority**: Today the app says "cancelled" while work can still be running. The user cannot trust the status, and may start another scan or close the app at the wrong time. A truthful ending is the base for every other status improvement.

**Independent Test**: Hold one file read open on purpose, click Cancel, and confirm the status shows the cancelling state and no duplicate groups appear. Release the read and confirm the outcome becomes cancelled.

**Acceptance Scenarios**:

1. **Given** a scan with a read in progress, **When** the user clicks Cancel, **Then** the status reads "Cancelling after the current read…" and does not say cancelled.
2. **Given** a pending cancel, **When** the read in progress returns and the scan stops, **Then** the outcome is cancelled and no duplicate groups from that scan are shown.
3. **Given** a pending cancel, **When** the user looks at the scan controls, **Then** starting a new duplicate scan is disabled and the status still shows the time since the last completed read.
4. **Given** a scan that runs to the end, **When** it finishes, **Then** the outcome is completed and the groups are shown.
5. **Given** a scan whose background work stops without reporting a result, **When** the app notices, **Then** the outcome is failed, with a status that is different from completed and cancelled.
6. **Given** a read that never returns after a cancel, **When** the user reads the status or its help text, **Then** it says that restarting the app is the way out.

---

### User Story 2 - See what the scan is doing while it compares files (Priority: P2)

During a long scan the user sees which phase the scan is in and figures that keep moving while reads complete. When reads stop completing, the "time since the last completed read" keeps growing, so the user can tell a slow scan from a stalled one.

**Why this priority**: On the NAS folder the counter stopped during content comparison, which is the longest part. The user could not tell whether the scan was working. This story needs the truthful states from Story 1.

**Independent Test**: Scan a folder that contains several same-size files with identical and different contents. Confirm that the phase changes in order, that progress arrives during both comparison phases, and that the byte and group figures never go down.

**Acceptance Scenarios**:

1. **Given** a running scan, **When** it moves between phases, **Then** the status names the phase: checking file metadata, comparing file starts, comparing file contents.
2. **Given** a scan in a comparison phase, **When** reads complete, **Then** the status shows bytes read, duplicate groups found so far, files skipped because they could not be read, elapsed time, and time since the last completed read.
3. **Given** a scan in a comparison phase, **When** the user looks at the status, **Then** it shows no percentage and no time estimate.
4. **Given** a running scan, **When** the user opens the Duplicates panel and Session status, **Then** both show the same status text.
5. **Given** a scan from start to end, **When** the user opens the Activity log, **Then** each phase change and the final outcome appear once.

---

### User Story 3 - An old scan never changes what a new folder shows (Priority: P2)

The user starts a scan, then opens a different folder before the scan has stopped. Nothing from the old scan appears for the new folder, even if the old scan finishes late.

**Why this priority**: Story 1 keeps a cancelled scan alive until it stops. That makes late results more likely, so the protection must be stated and tested.

**Independent Test**: Start a scan for folder A, open folder B, then deliver folder A's result late. Confirm that folder B's status and results are unchanged.

**Acceptance Scenarios**:

1. **Given** a scan still stopping for folder A, **When** the user opens folder B, **Then** folder B shows no status and no groups from folder A.
2. **Given** folder B is open, **When** folder A's scan finishes late, **Then** its result is discarded and folder B's status and results stay as they were.

---

### User Story 4 - A file changed after the scan is not moved to quarantine (Priority: P3)

The user reviews duplicate groups some time after the scan. A file in a group was edited or replaced in the meantime. When the user moves the group's extra copies to quarantine, the changed file is not moved and the user is warned.

**Why this priority**: A long scan on a shared folder leaves time for files to change. Moving a file that is no longer a duplicate could put the only copy of its new content into quarantine. This is rarer than the status problems, so it comes last.

**Independent Test**: Scan a folder with a duplicate pair, rewrite one extra file with different bytes of the same size, then run the quarantine move. Confirm the rewritten file stays in place with a warning.

**Acceptance Scenarios**:

1. **Given** a group whose extra file was rewritten after the scan with the same size, **When** the user moves the group to quarantine, **Then** that file is not moved and a warning names it.
2. **Given** a group with one changed extra file and one unchanged extra file, **When** the user moves the group to quarantine, **Then** the unchanged file is moved and the changed file is skipped with a warning.
3. **Given** a group whose kept file changed after the scan and no longer has the same bytes as the extra files, **When** the user moves the group to quarantine, **Then** no file in that group is moved and a warning says why.
4. **Given** a group whose kept file has a new modification time but still has the same bytes as the extra files, **When** the user moves the group to quarantine, **Then** the app re-compares the group's files, finds them identical, and moves the extras as normal.
5. **Given** an extra file that has a new modification time but still has the same bytes as the kept file, **When** the user moves the group to quarantine, **Then** the app re-compares it with the kept file, finds them identical, and moves it as normal.

---

### Edge Cases

- A read never returns (for example, a network share that stopped responding). The status stays in the cancelling state, the time since the last completed read keeps growing, and the documented way out is to restart the app. The app does not use timeouts or extra watchdog work to interrupt the read.
- The user closes the Duplicates window while a cancel is pending. Session status still shows the cancelling state.
- The user cancels before any content read has started. The outcome becomes cancelled promptly.
- A file cannot be read during comparison. It is counted as skipped, the scan continues, and the outcome can still be completed.
- A scan finds zero duplicate groups. The outcome is completed with zero groups, and the status says the match is exact-bytes only.
- The user opens another folder while a cancel is pending. The new folder shows a clean state, and a new duplicate scan stays disabled until the old scan has stopped.
- The folder's file list changes (for example, a rename or move) while a scan is running. When the scan finishes, no groups are published and the outcome is failed with the reason "the folder contents changed during the scan; scan again".
- A file to be moved was deleted after the scan. It is skipped with a warning.
- A file to be moved was touched after the scan but its bytes are the same as the kept file. It is re-compared and moved.
- The kept file was touched after the scan but its bytes are the same. The group is re-compared and the move goes ahead.
- The kept file was edited and looks the same but has different bytes. The group is not moved; the user can inspect it with Open group in feh and rescan.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The scan status MUST name the current phase: checking file metadata, comparing file starts, or comparing file contents.
- **FR-002**: During both comparison phases the status MUST show bytes read, duplicate groups found so far, files skipped because they could not be read, elapsed time, and time since the last completed read.
- **FR-003**: The status MUST NOT show a percentage or a time estimate during comparison, because the total work is not known in advance.
- **FR-004**: The bytes-read and groups-found figures MUST never decrease during one scan.
- **FR-005**: Every scan MUST end in exactly one outcome: completed, cancelled, or failed. The user MUST be able to tell the three apart in the status and in the Activity log.
- **FR-006**: The failed outcome MUST cover a scan whose background work stops without reporting a result, and a scan whose folder file list changed before the scan finished (with the reason "the folder contents changed during the scan; scan again").
- **FR-007**: After the user cancels, the status MUST read "Cancelling after the current read…" until the scan has actually stopped. The status MUST NOT say cancelled before that.
- **FR-008**: The app MUST accept that a read already in progress cannot be interrupted. It MUST NOT add read timeouts or watchdog threads.
- **FR-009**: While a cancel is pending, starting a new duplicate scan MUST be disabled, and the status MUST keep showing the time since the last completed read.
- **FR-010**: The status or its help text MUST tell the user that restarting the app is the way out when a read never returns.
- **FR-011**: The Duplicates panel and Session status MUST show the same status text, produced from one source.
- **FR-012**: Each phase change and the final outcome MUST be written to the Activity log exactly once per scan.
- **FR-013**: A scan started for an earlier folder MUST NOT change the status or results shown for a newly opened folder, including when it finishes late.
- **FR-014**: A cancelled or failed scan MUST NOT publish duplicate groups.
- **FR-015**: Before a quarantine move, the app MUST recheck the kept file and each file to be moved against the size and modification time recorded by the scan.
- **FR-016**: When the recheck shows that a file to be moved changed, the app MUST re-compare its bytes with the kept file before moving it. If the two are still identical, the file MUST be moved as normal. If they differ, or the file no longer exists, it MUST be skipped with a warning and MUST NOT be moved. The other files in the group MUST be handled normally.
- **FR-017**: When the recheck shows that the kept file of a group changed, the app MUST re-compare the bytes of that group's files before any move. If the kept file and the files to be moved are still identical, the move MUST go ahead as normal. If they are not identical, the app MUST move no file from that group and MUST warn the user.
- **FR-019**: When the kept file of a group no longer exists, the app MUST move no file from that group and MUST warn the user.
- **FR-018**: The feature MUST NOT delete any file, add saved state or new files on disk, or use the network.

### Key Entities

- **Scan phase**: Which stage a running scan is in: checking file metadata, comparing file starts, comparing file contents.
- **Scan outcome**: How a scan ended: completed, cancelled, or failed.
- **Scan status**: What the user sees for one scan: the phase or outcome, bytes read, groups found so far, files skipped, elapsed time, time since the last completed read, and whether a cancel is pending.
- **Recorded file facts**: The size and modification time of each file in a duplicate group, as seen by the scan, used for the recheck before a quarantine move.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a test that holds one read open, the status never says cancelled before the scan has stopped, in 100% of runs.
- **SC-002**: In the same test, zero duplicate groups are shown from a cancelled scan.
- **SC-003**: In a test with files that reach both comparison phases, at least one progress update arrives in each comparison phase, and the byte and group figures never go down.
- **SC-004**: In a test that delivers an old folder's result late, the new folder's status and results are unchanged.
- **SC-005**: In a test where a file is rewritten after the scan with the same size, that file is still in its original place after the quarantine move, and a warning names it.
- **SC-006**: Completed, cancelled, and failed outcomes each produce a different status text and a different Activity log entry.
- **SC-007**: One walkthrough on the NAS folder of about 481,000 images is recorded in the validation results with the final outcome, the counts, the elapsed time, and one mid-comparison cancel that ends as cancelled.
- **SC-008**: Folder listing speed and existing duplicate scan results do not regress, and the existing test suite still passes.

## Assumptions

- The user is one person on a Linux desktop. There are no accounts, roles, or shared sessions.
- "Time since the last completed read" is enough to tell a slow scan from a stalled one. No threshold or alarm is needed.
- When the kept file of a group changed, moving the extra copies without a check is unsafe, because they may hold the only copies of the original content. A changed modification time does not prove changed content, so the app re-compares the bytes of that group (FR-017). The re-compare is exact-bytes only: files that look the same but have different bytes are not identical.
- A deleted file to be moved is skipped with a warning. A deleted kept file blocks the group (FR-019).
- The recheck compares size and modification time first. File contents are read again only for files whose size or modification time changed (FR-016, FR-017). The byte-for-byte copy verification from the feature 020 follow-up covers the move itself.
- Same-size rewrites change the modification time. A rewrite that restores the old modification time on purpose is out of scope.
- Owner constraints for planning: Rust standard library only, no new crates, core types and logic in the modules that do not depend on the UI toolkit, and thin UI glue. These bind the plan, not the user-visible behaviour.
- Out of scope: run history, a status command, pause and resume, recovery after an app restart, MP4 or other video files, similarity matching, and read timeouts.
- Also out of scope: the byte-compare and overwrite fixes for quarantine. They are feature 020 follow-up tasks T023 and T024, which are done.
- Depends on feature 020 (exact duplicate detection and quarantine) as shipped, including its rule that no file is ever deleted.
