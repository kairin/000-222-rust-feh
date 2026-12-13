# Feature Specification: Action Menu and Action Keys in the Viewer

**Feature Directory**: `specs/024-viewer-action-menu`

**Feature Branch**: not created yet (branch names follow `YYYYMMDD-HHMMSS-short-name`)

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "feh action keys. Let the user act on the image shown in the feh viewer without leaving it. Number keys in feh send a request to the running app, which does the work through its existing safe actions and records the result in the Activity log. First actions: copy to picked, move to a preset folder, quarantine, resize copy, convert copy, copy path, mark for batch, open the region editor, repeat last regions. feh shows the list of keys on the image. Destinations and presets are set in the app before the viewer opens. No file is deleted or overwritten. Requests left by a viewer that outlived the app are discarded, never run. But I still think more important is right click on the feh window which allows all other menu items relating to what you can edit to a photo is immediately available via that list or something."

## User Scenarios & Testing *(mandatory)*

The user is one person who pages through many images in the feh viewer. When they stop on an image they want to do something with it at once: copy it, move it, resize it, hide part of it. Today they must close the viewer or switch to the app's window, find the image again, and use the app's menus. Only one key (copy to the picked folder) works inside the viewer.

The owner's priority is the right-click menu: one right-click on the image shows everything that can be done to it. Number keys are a faster second way for the few actions used most.

### User Story 1 - Right-click the image to see everything you can do with it (Priority: P1)

The user right-clicks the image in the viewer. A menu opens that lists every action the app offers for an image. The user picks one. The app does the work, the viewer stays open, and the user sees that it worked.

**Why this priority**: The owner named this as the most important part. A menu needs no memorised keys, can hold every action, and can ask a follow-up question (which folder, which size) when an action needs one.

**Independent Test**: Open an image in the viewer, right-click, choose "Save copy to…", pick a folder. Confirm that the copy exists, the viewer is still open on the same image, and a confirmation was shown.

**Acceptance Scenarios**:

1. **Given** an image shown in the viewer, **When** the user right-clicks it, **Then** a menu appears in front of the viewer within half a second and names the image it will act on.
2. **Given** the menu, **When** the user reads it, **Then** it lists every image action the app offers for that image, grouped as: copy and move, change the image (resize, convert, region editor), and other (copy path, copy image, mark for batch).
3. **Given** the menu, **When** an action is not possible for this image (for example, convert for a file type that cannot be converted), **Then** the entry is shown greyed out with the reason, not hidden.
4. **Given** the user picks an action that needs a choice (a folder, a size, a format), **When** they pick it, **Then** the app asks for that choice in front of the viewer, and cancel does nothing.
5. **Given** the user picks an action, **When** it finishes, **Then** a short confirmation appears in front of the viewer and says what was done and where the result is; a failure says why.
6. **Given** an action that leaves the image in place (copy, resize copy, convert copy, copy path), **When** it finishes, **Then** the viewer still shows the same image.
7. **Given** an action that moves the image away (move, quarantine), **When** it finishes, **Then** the viewer shows the next image and never shows an error for the missing file.
8. **Given** the menu is open, **When** the user presses Escape or clicks outside it, **Then** it closes and nothing happens.
9. **Given** the user chooses "Edit regions…", **When** the editor opens, **Then** it opens on that image, and when the user is done the viewer is still there to go on from the same image.
10. **Given** the viewer was opened from the app, **When** the user needs the viewer's own built-in menu, **Then** it is still reachable by a key, and the on-image help says which.

---

### User Story 2 - Number keys for the actions used most (Priority: P2)

The user presses a number key in the viewer to run a common action at once, with no menu and no question: copy to picked, move to the preset folder, quarantine, resize copy, convert copy, copy path, mark for batch, repeat last regions. The viewer can show the list of keys on the image.

**Why this priority**: For sorting hundreds of images, one key press per image is much faster than a menu. It reuses everything from Story 1.

**Independent Test**: Set a preset move folder in the app, open the viewer, press the move key on three images. Confirm that the three files are in the preset folder, none was overwritten, and the viewer moved on each time.

**Acceptance Scenarios**:

1. **Given** the viewer, **When** the user presses a number key that has an action, **Then** the app runs that action on the shown image with the presets chosen in the app, and asks nothing.
2. **Given** the viewer, **When** the user turns on the key list, **Then** the image shows each key with a short name of its action and, for actions with a preset, the preset (for example the folder name).
3. **Given** an action key whose preset is not set (no move folder chosen), **When** the user presses it, **Then** nothing is done to the file and the confirmation says which setting is missing and where to set it.
4. **Given** a key with no action, **When** the user presses it, **Then** nothing happens.
5. **Given** the user holds a key down or presses it several times quickly on one image, **When** the requests arrive, **Then** the action runs once for that image, and repeats are reported as "already done".
6. **Given** the existing "copy to picked" key, **When** the user presses it, **Then** it works exactly as it does today.

---

### User Story 3 - Presets are easy to set and nothing surprising ever runs (Priority: P3)

The user sets, in one place in the app, what the keys do: the move folder, the resize size, the convert format. Requests are only ever run for images of the viewer session they came from. If the app was closed while a viewer was still open, key presses in that viewer do nothing, then and later.

**Why this priority**: These make the feature trustworthy. Stories 1 and 2 work without them using sensible defaults.

**Independent Test**: Close the app while a viewer is open, press the move key in the viewer, start the app again. Confirm that no file moved, and that the Activity log says old requests were discarded.

**Acceptance Scenarios**:

1. **Given** the app, **When** the user opens the viewer-actions settings, **Then** they see every key, its action and its preset in one list, and can change the presets there.
2. **Given** a preset was changed while a viewer is open, **When** the user presses the key in that viewer, **Then** the new preset is used, and the confirmation names it.
3. **Given** the app is not running, **When** the user presses an action key or right-clicks in a viewer that is still open, **Then** no file is changed and the viewer keeps working for viewing.
4. **Given** requests were left over from a viewer that outlived the app, **When** the app starts again, **Then** they are discarded without running and the Activity log says how many.
5. **Given** a request that names a file that is not in that viewer session's image list, or an action the app does not know, **When** it arrives, **Then** it is ignored and logged, and no file is touched.
6. **Given** any action from the viewer, **When** it has finished, **Then** the Activity log has one line for it with the action, the image, and the result.

---

### Edge Cases

- The image was moved or changed by something else just before the action. The action fails with a clear reason and nothing else is touched.
- The image is in a file name with spaces, quotes or other unusual characters. The action works on exactly that file.
- The destination folder does not exist or is not writable. The action fails with a clear reason; the image stays where it was.
- A file with the same name is already in the destination. The new file gets a different name; nothing is overwritten.
- The user runs "move" on the last image in the viewer. The viewer shows the previous image or closes cleanly, with no error message.
- Two viewers are open at once. Each acts only on its own shown image.
- A slow action (a large resize on a network drive) is still running when the user moves to the next image and presses another key. Both run in turn, each on the image it was requested for.
- The app's window is minimised or on another desktop. The menu and confirmations still appear in front of the viewer.
- The viewer is in full-screen mode. The menu and confirmations are still visible.
- The user right-clicks while a menu or a follow-up question is already open. The existing one stays; no second one opens.
- "Repeat last regions" on an image of a different pixel size. It is refused with the reason, as in the region editor.
- "Mark for batch" on an image that is already marked. It says so and changes nothing.
- A duplicate scan is running. Viewer actions still work.

## Requirements *(mandatory)*

### Functional Requirements

**Menu**

- **FR-001**: A right-click on the image in a viewer opened by the app MUST open an app-owned action menu for that image, using the desktop display hierarchy in Assumptions (near the pointer over the viewer when the desktop permits; otherwise at a fixed predictable position or focused app menu window that returns focus to the viewer).
- **FR-002**: The menu MUST name the image it acts on and MUST list every image action the app offers for a selected image, plus the region editor, "repeat last regions" and "mark for batch" when those features are present.
- **FR-003**: An action that is not possible for the image MUST be shown disabled with its reason.
- **FR-004**: When an action needs a choice from the user, the app MUST ask for it in front of the viewer. Cancel MUST do nothing.
- **FR-005**: The menu MUST close without doing anything on Escape or a click outside it. At most one menu or question MUST be open at a time.
- **FR-006**: The viewer's own built-in menu MUST stay reachable by a key.

**Keys**

- **FR-007**: Number keys 1 to 9 in the viewer MUST map to fixed actions on the shown image without asking (except key 8, which opens the region editor):
  1. Copy to picked (preserves existing key 1 behaviour).
  2. Move to preset folder.
  3. Quarantine (uses the duplicates tool destination).
  4. Resize copy (preset size).
  5. Convert copy (preset format).
  6. Copy path.
  7. Mark for batch (adds to the browser's shared marked set from feature 023, regardless of active view mode).
  8. Open the region editor on that image (feature 022).
  9. Repeat last regions (feature 022): writes a new edited copy directly if the pixel size matches the last saved region set, keeping the original untouched, and refuses with a reason if no set exists or the pixel size differs.
- **FR-008**: The viewer MUST be able to show the list of keys on the image, with each action's short name and its preset.
- **FR-009**: A key whose preset is missing MUST do nothing to the file and MUST tell the user which setting is missing.
- **FR-010**: Repeated requests for the same action on the same image within one viewer session MUST run once.

**Doing the work**

- **FR-011**: Every action from the viewer MUST be carried out by the app with the same safe handling as the same action started in the app: no file is deleted, no file is overwritten, and a failed action leaves the image unchanged and in place.
- **FR-012**: Actions MUST run in the order they were requested, each on the image it was requested for, without freezing the app or the viewer.
- **FR-013**: After an action that leaves the image in place, the viewer MUST keep showing that image. After an action that moves it away, the viewer MUST go on to another image without an error.
- **FR-014**: After every action, the user MUST see a short confirmation or failure message without switching to the app's main window.
- **FR-015**: Every action, refusal and failure MUST be written to the Activity log once, with the action, the image and the result.

**Settings**

- **FR-016**: The user MUST be able to see and change, in one place in the app, the preset for each key: the move folder, the resize size, and the convert format. Presets MUST be remembered between sessions.
- **FR-017**: A preset changed while a viewer is open MUST apply to the next key press in that viewer.

**Safety**

- **FR-018**: The app MUST act only on requests for an image that is in the image list of the viewer session the request came from, and only for actions it knows. Any other request MUST be ignored and logged.
- **FR-019**: When the app is not running, a key press or right-click in a viewer that is still open MUST change no file.
- **FR-020**: Requests left from a viewer that outlived the app MUST be discarded at the next start, never run, and the Activity log MUST say how many were discarded.
- **FR-021**: The feature MUST NOT offer delete, and MUST NOT offer any action that changes the original image in place.
- **FR-022**: The feature MUST NOT use the network.
- **FR-023**: The existing behaviour of the viewer MUST be kept: viewing, zoom, navigation, the "copy to picked" key, and selecting in the app the image the viewer stopped on.

### Key Entities

- **Viewer session**: One viewer window opened by the app, with the list of images it was given.
- **Action request**: What the viewer sends to the app: which action, which image, which viewer session.
- **Preset**: A stored choice that lets a key run without a question: move folder, resize size, convert format.
- **Action result**: Success or failure of one request, shown to the user and written to the Activity log.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: From the viewer, a user can save a copy of the shown image to a chosen folder in under 10 seconds, without closing the viewer or touching the app's main window.
- **SC-002**: The menu appears within half a second of the right-click in 95% of tries.
- **SC-003**: With presets set, a user can sort 20 images in a row into "keep", "move" and "quarantine" using one key press per image.
- **SC-004**: In every test, including failures, repeated key presses, and a closed app, no file is deleted, no file is overwritten, and no file is changed in place.
- **SC-005**: In 100% of tests where the app was closed while a viewer stayed open, requests made in that viewer are never run.
- **SC-006**: In 100% of tests with file names that contain spaces, quotes and other unusual characters, the action runs on exactly the shown file or is refused; it never touches another file.
- **SC-007**: Every action started from the viewer has exactly one line in the Activity log.
- **SC-008**: A first-time user finds the available actions by right-clicking, without reading documentation.
- **SC-009**: Existing viewer behaviour and the existing test suite do not regress.

## Assumptions

- The user is one person on a Linux desktop. There are no accounts or shared sessions.
- The viewer's built-in menu cannot hold the app's actions, so the menu in this feature belongs to the app and is shown in front of the viewer. Right-click is taken over for it in viewers opened by the app; the viewer's own menu moves to a key. A viewer the user starts by hand, outside the app, is not changed.
- Display fallback hierarchy on Wayland and X11:
  1. Preferred: app-owned popup menu and confirmation in front of the viewer near the pointer.
  2. Fallback 1 (if the compositor blocks arbitrary positioning): app-owned menu window at a fixed, predictable position over or beside the viewer.
  3. Fallback 2 (if the compositor blocks raising another app over a full-screen viewer): show confirmations via desktop notification, raise/focus the app's action menu window with the target image pre-selected, and return focus to the viewer after the action finishes.
  Planning MUST verify which tier the owner's Wayland session supports and implement the highest supported tier.
- The owner approved on 2026-12-04 that keys may move or quarantine without a confirmation. A move is reversible by hand: the file is in the preset folder and the Activity log names it. An "undo" action is out of scope.
- "Quarantine" from the viewer moves the image to the same quarantine destination the duplicates tool uses. It is a move, not a delete.
- The number of keys is limited to ten. Actions beyond the nine named are reached through the menu.
- Key assignments are fixed in this feature; only the presets can be changed. Remapping keys is out of scope.
- "Open the region editor" (key 8) and "repeat last regions" (key 9) depend on feature 022. Unlike the in-editor repeat action in feature 022 (which places regions for review before saving), key 9 writes a new edited copy directly when the pixel size matches, because the original is never touched and a viewer key cannot host an interactive review step. "Mark for batch" (key 7) depends on feature 023's shared marked set and works whether the browser is in flat list, folder tree, or gallery view. If one of those features is not yet built, its entry is absent and the rest works.
- Region editing happens in the app's editor window, because the viewer cannot mark a region.
- Depends on feature 021 for background work, progress and cancel behaviour.
- Out of scope: delete, rotate or other edits in place, actions on several images at once from the viewer, a menu inside viewers not opened by the app, remapping keys, undo, and face or text detection.
- Agreed order: 021, then 022 (region editor), then 023 (thumbnail gallery), then this feature.
- Owner constraints for planning: no new dependency, core logic outside the user-interface layer with tests, and thin interface glue. These bind the plan, not the user-visible behaviour.
