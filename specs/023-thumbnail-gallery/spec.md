# Feature Specification: Thumbnail Gallery View

**Feature Directory**: `specs/023-thumbnail-gallery`

**Feature Branch**: not created yet (branch names follow `YYYYMMDD-HHMMSS-short-name`)

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "Add a thumbnail grid as a third view of the browser list, next to the flat list and folder tree. Only the thumbnails on screen are loaded, in the background, so a folder of about 481,000 images on a NAS opens as fast as today. Thumbnails are one size, kept in a bounded memory budget of about 64 MB and in a local app-owned cache of at most 2 GB that is never written to the NAS. The user can select one or several thumbnails, run the existing image actions on them, and open the selected image in feh; on return the grid shows the image they stopped on. No whole-folder pre-generation. This replaces decision D5 'no thumbnails'. Help me expand on this to make it user friendly and idiot proof."

## User Scenarios & Testing *(mandatory)*

The user is one person who browses very large image folders, local and on a network drive, and opens images in the feh viewer. Today they see file names only. They want to see the pictures themselves while browsing, pick the ones they want, and act on them, without waiting and without any risk to their files.

"Idiot proof" in this spec means: the user cannot lose a file by a slip of the mouse or keyboard, the app always shows what it is doing, every tile always shows something understandable, and nothing the user does in this view can make the app slow, fill a disk, or write to the network drive.

### User Story 1 - See the pictures while browsing (Priority: P1)

The user opens a folder and switches to the gallery view. Tiles appear at once as placeholders with the file name, and the pictures fill in as they load. Scrolling stays smooth, even in a folder of hundreds of thousands of images on a network drive. Switching back to the list or tree is one click.

**Why this priority**: Seeing the images is the whole point of the feature. It is useful on its own, before any selection or action work.

**Independent Test**: Open a large folder, switch to the gallery, scroll to the middle and to the end. Confirm that the folder opened as fast as before, that tiles on screen fill with pictures, and that the window never freezes.

**Acceptance Scenarios**:

1. **Given** an open folder, **When** the user chooses the gallery view, **Then** a grid of tiles replaces the list, and each tile shows a placeholder and the file name at once.
2. **Given** the gallery view, **When** tiles are on screen, **Then** their pictures appear without any action by the user, and tiles that are not on screen are not loaded.
3. **Given** a very large folder on a network drive, **When** the user opens it, **Then** it opens as fast as it does today, whichever view is active.
4. **Given** the gallery view, **When** the user scrolls fast through thousands of tiles, **Then** the window stays responsive, and when they stop the tiles now on screen are the ones that load.
5. **Given** an image that cannot be read or decoded, **When** its tile is on screen, **Then** the tile shows a clear "cannot preview" mark and the file name, and the file can still be selected and acted on.
6. **Given** the gallery view, **When** the user makes the window wider or narrower, **Then** the number of tiles per row changes to fit and the tile size stays the same.
7. **Given** any view, **When** the user switches to another view, **Then** the selected image stays selected and is brought into sight in the new view.
8. **Given** an active search, sort order or "duplicates only" filter, **When** the user switches to the gallery, **Then** the gallery shows the same images in the same order as the list.

---

### User Story 2 - Pick an image and open it in the viewer (Priority: P1)

The user clicks a tile to select it. The preview pane shows it, as it does for a list row today. A double-click or the Enter key opens it in feh. When they close feh, the gallery scrolls to the image they stopped on and selects it.

**Why this priority**: The gallery must fit the existing browse-then-view workflow, or it is only a picture wall.

**Independent Test**: Select a tile, open it in the viewer, move forward 20 images, close the viewer. Confirm that the gallery now shows and selects the image the viewer stopped on.

**Acceptance Scenarios**:

1. **Given** the gallery, **When** the user clicks a tile, **Then** it is clearly marked as selected and the preview pane shows it.
2. **Given** a selected tile, **When** the user double-clicks it or presses Enter, **Then** the image opens in the viewer exactly as it does from the list.
3. **Given** the viewer was opened from the gallery, **When** the user closes it on a different image, **Then** the gallery scrolls to that image and selects it.
4. **Given** the gallery has focus, **When** the user presses the arrow keys, Page Up, Page Down, Home or End, **Then** the selection moves as expected and stays in sight.
5. **Given** the viewer program is not installed, **When** the user tries to open an image, **Then** they get the same clear message as from the list, and the gallery keeps working.

---

### User Story 3 - Choose several images and act on them safely (Priority: P2)

The user marks several tiles and runs one of the existing actions on all of them: copy to a folder, move to a folder, resize copy, convert. Before anything that moves files, the app says how many files will go where and asks once. Afterwards it says how many succeeded and how many did not.

**Why this priority**: Managing files visually is the second half of the owner's request. It needs Stories 1 and 2 first.

**Independent Test**: Mark 5 tiles, choose move, read the confirmation, confirm. Check that 5 files are in the destination, that none was overwritten, and that the summary says 5 moved.

**Acceptance Scenarios**:

1. **Given** the gallery, **When** the user holds Ctrl and clicks tiles, **Then** each click adds or removes that tile from the marked set, and a click with Shift marks the whole range from the last clicked tile.
2. **Given** one or more marked tiles, **When** the user looks at the gallery, **Then** a bar shows how many images are marked, with a button to clear the marks.
3. **Given** marked tiles, **When** the user opens the actions menu, **Then** it offers the actions that can run on several images and names the count, for example "Move 5 images to…".
4. **Given** a move of more than one image, **When** the user chooses it, **Then** the app shows the count and the destination and waits for one confirmation; cancel changes nothing.
5. **Given** a running action on many images, **When** it is in progress, **Then** the user sees how many are done, can cancel the rest, and can keep browsing; images already handled stay handled.
6. **Given** an action finished, **When** some files failed, **Then** the status gives the counts of succeeded and failed, the Activity log names each failed file with the reason, and the failed files are still in place and still marked.
7. **Given** marked tiles, **When** the user changes the search, the filter or the folder, **Then** marks on images that are no longer shown are dropped, and the bar says how many marks remain.
8. **Given** a plain click on a tile with no modifier key, **When** other tiles are marked, **Then** the marks are not silently lost: the app keeps them unless the user clears them with the clear button or the Escape key.
9. **Given** the user chooses "mark all", **When** the folder holds more images than a safe limit, **Then** the app says how many would be marked and asks for confirmation first.

---

### User Story 4 - The gallery looks after itself (Priority: P3)

The user never has to manage thumbnails. The second visit to a folder is faster than the first. The stored thumbnails stay on the local disk, never grow past their limit, and can be cleared with one button. If the local store cannot be used, the gallery still works.

**Why this priority**: These make the gallery trustworthy over months of use. The gallery is already usable without them.

**Independent Test**: Browse a network folder, close the app, open it again and browse the same part: tiles fill faster. Check that no new file appeared on the network drive. Press "clear thumbnails" and confirm the stored size reads zero.

**Acceptance Scenarios**:

1. **Given** a folder browsed before, **When** the user comes back to it, **Then** tiles seen before fill faster than on the first visit.
2. **Given** any folder, local or network, **When** the gallery is used, **Then** no file is created, changed or removed in that folder by the gallery.
3. **Given** an image that was edited or replaced outside the app, **When** its tile is next shown, **Then** the tile shows the new picture, not the old one.
4. **Given** the stored thumbnails reach their limit, **When** more are added, **Then** the oldest are removed automatically and the user is not asked anything.
5. **Given** the app's tools, **When** the user looks at the thumbnail store, **Then** they see where it is and how much space it uses, and one button clears it after a confirmation that says it removes only thumbnails, never images.
6. **Given** the local store cannot be written (disk full, no permission), **When** the user browses, **Then** the gallery still shows pictures, a one-time status message says thumbnails are not being stored, and nothing else fails.
7. **Given** the app is closed or crashes while thumbnails load, **When** it starts again, **Then** no broken thumbnail is shown and no leftover temporary file accumulates.

---

### Edge Cases

- The folder is empty or holds no images. The gallery shows the same "no images" message as the list.
- The folder is still being listed. Tiles appear as files are found, as rows do today.
- A file disappears while its tile is on screen. The tile shows "file missing" and actions on it fail with a clear reason.
- The network drive stops answering. Tiles that were loading stay as placeholders, tiles already shown stay shown, and the window does not freeze.
- A file name is very long or has unusual characters. It is shortened in the tile, and the full name is shown on hover.
- An image is extremely large or extremely wide. Its tile shows a thumbnail that fits the tile without distortion, or "cannot preview" if it is over a safe size.
- An image is of a kind the app lists but cannot decode. The tile shows the file type and "cannot preview".
- The user starts an action on marked images and then opens another folder. The action finishes or cancels safely; nothing is left half-moved.
- The window is too narrow for one tile plus the preview pane. The gallery shows one column and the preview follows the existing narrow-window rule.
- Two images have the same name in different subfolders. Their thumbnails never get mixed up.
- The user marks images, then the "duplicates only" filter removes some from view. Marks on hidden images are dropped (Story 3, scenario 7).
- A duplicate scan (feature 021) runs at the same time. Both keep working; neither blocks the window.

## Requirements *(mandatory)*

### Functional Requirements

**Viewing**

- **FR-001**: The browser MUST offer a gallery view as a third choice next to the flat list and the folder tree, switchable with one visible control.
- **FR-002**: The gallery MUST show the same images, in the same order, as the flat list for the current folder, search, sort order and filters.
- **FR-003**: Each tile MUST show the picture when available and always the file name. A tile MUST be in exactly one clear state: loading, shown, cannot preview, or file missing.
- **FR-004**: The app MUST load thumbnails only for tiles on or near the screen, in the background, and MUST stop work for tiles that scrolled away.
- **FR-005**: Opening a folder MUST NOT read image contents. The gallery MUST NOT make opening or listing a folder slower than it is today.
- **FR-006**: The app MUST NOT build thumbnails for a whole folder ahead of time.
- **FR-007**: Thumbnails MUST be one fixed size and MUST keep the picture's proportions.
- **FR-008**: The window MUST stay responsive while thumbnails load, at any folder size and on a slow or silent network drive.
- **FR-009**: The gallery MUST NOT add more than about 64 MB to the app's memory use, whatever the folder size.
- **FR-010**: Switching between views MUST keep the selected image and bring it into sight.

**Selecting and opening**

- **FR-011**: A click MUST select a tile and show it in the preview pane. A double-click or Enter MUST open it in the viewer in the same way as from the list.
- **FR-012**: When the viewer closes, the gallery MUST select and scroll to the image the viewer stopped on.
- **FR-013**: The arrow keys, Page Up, Page Down, Home and End MUST move the selection in the gallery and keep it in sight.

**Marking several images and acting on them**

- **FR-014**: The user MUST be able to mark several tiles with Ctrl-click and Shift-click, and to clear all marks with one button or the Escape key. A plain click MUST NOT clear the marks. The marked set MUST persist when switching between the flat list, folder tree, and gallery views within the same folder.
- **FR-015**: While any image is marked, the browser MUST show a bar with the marked count and a clear button in every view mode (flat list, folder tree, and gallery).
- **FR-016**: The existing copy, move, resize-copy and convert actions MUST be available for the marked set, and each menu entry MUST name the count.
- **FR-017**: An action that moves more than one file MUST show the count and the destination and wait for one confirmation. Cancel MUST change nothing.
- **FR-018**: "Mark all" on more images than a safe limit MUST ask for confirmation and state the count.
- **FR-019**: An action on the marked set MUST use the same safe handling as the single-image action: no file is overwritten, no file is deleted, and a failed file is left where it was.
- **FR-020**: An action on the marked set MUST run in the background, show its progress, and be cancellable. Files already handled stay handled; the rest are untouched.
- **FR-021**: After an action, the status MUST give the counts of succeeded and failed files, and the Activity log MUST name each failed file with its reason. Failed files MUST remain marked.
- **FR-022**: Marks on images that are no longer shown (after a search, filter or folder change) MUST be dropped, and the marked count MUST update.
- **FR-023**: The gallery MUST NOT offer any delete action.

**Stored thumbnails**

- **FR-024**: The app MUST keep thumbnails in one app-owned place on the local disk, readable only by the user, so a later visit is faster.
- **FR-025**: The gallery MUST NOT create, change or remove any file in the browsed folder or anywhere on a network drive.
- **FR-026**: The stored thumbnails MUST NOT exceed 2 GB. When the limit is reached, the oldest MUST be removed automatically.
- **FR-027**: A stored thumbnail MUST NOT be shown for an image that changed since the thumbnail was made. When the app itself moves or quarantines an image, it MUST remove any stored thumbnail for the old path.
- **FR-028**: The user MUST be able to see where the thumbnails are stored and how much space they use, and to clear them with one confirmed action that removes only thumbnails.
- **FR-029**: When the store cannot be read or written, the gallery MUST keep working without it and MUST tell the user once.
- **FR-030**: A crash or forced close MUST NOT leave a broken thumbnail that is later shown, and MUST NOT leave temporary files that accumulate.

**General**

- **FR-031**: The feature MUST NOT use the network and MUST NOT send image data anywhere.
- **FR-032**: The flat list and the folder tree MUST keep working as they do today.

### Key Entities

- **Tile**: One image in the gallery: its picture or state mark, and its file name.
- **Selected image**: The one image shown in the preview pane and opened by Enter. There is always at most one.
- **Marked set**: Zero or more images chosen for an action on several files. It is separate from the selected image.
- **Thumbnail store**: The app-owned local place that keeps thumbnails between sessions, with a size limit.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A folder of about 481,000 images on a network drive opens no slower with the gallery feature present than before it, measured on the same folder.
- **SC-002**: On a local folder, the tiles on screen show their pictures within 2 seconds of the user stopping a scroll, on first visit.
- **SC-003**: On a second visit to the same part of a folder, the tiles on screen show their pictures within half a second.
- **SC-004**: The window responds to a click or a scroll within a tenth of a second at all times while thumbnails load, including on a network drive that has stopped answering.
- **SC-005**: With the gallery in use on the 481,000-image folder, the app's memory use is no more than about 64 MB above its memory use in the flat list on the same folder.
- **SC-006**: After any amount of browsing, the thumbnail store is never larger than 2 GB, and no file created by the gallery exists on the network drive or in any browsed folder.
- **SC-007**: In every test of an action on several images, including cancelled and failed ones, no file is lost and no file is overwritten.
- **SC-008**: A first-time user can switch to the gallery, mark five images and move them to a folder without reading any documentation.
- **SC-009**: After closing the viewer, the gallery shows the image the viewer stopped on in 100% of tests.
- **SC-010**: An image changed outside the app shows its new picture the next time its tile is displayed, in 100% of tests.
- **SC-011**: The existing list and tree views, existing actions, and the existing test suite do not regress.

## Assumptions

- The user is one person on a Linux desktop. There are no accounts or shared sessions.
- The owner approved on 2026-12-04: thumbnails are allowed as a view of the browser that loads only what is on screen (this replaces decision D5 "no thumbnails"); the gallery may add about 64 MB on top of the existing 150 MB memory limit; the thumbnail store is app-owned, local, and at most 2 GB.
- The memory limit, the 2 GB limit and the timing targets are to be confirmed by measurement during planning: listing time and memory at 481,000 images, thumbnail speed from the network drive, and memory per tile. If a target cannot be met, the owner decides whether to change the target or the design.
- Thumbnails are about 128 pixels on the longer side. A choice of tile size is out of scope.
- The gallery is a view of the central browser. The preview pane stays; no extra permanent pane is added.
- Viewing at full size, zoom and slideshow stay with the feh viewer. The gallery is for browsing and choosing.
- Marking several images is new: today the app has one selected image. The marked set lives for the session only and is not saved.
- Which view was last used is remembered in the same way as the app's other view choices.
- The stored thumbnails are small copies of the user's pictures. They stay on the local disk, are readable only by the user, and "clear thumbnails" removes them. When the app moves or quarantines an image, it removes the old path's stored thumbnail; external moves or edits outside the app are covered by the freshness check (FR-027), the 2 GB size limit, and the clear button.
- The "safe limit" for "mark all" is 1,000 images.
- Out of scope: building thumbnails for a whole folder ahead of time, sharing thumbnails with other programs, thumbnails for video, sorting by image content or metadata, drag and drop, deleting files, tile sizes, and action keys inside the viewer (a later feature).
- Depends on feature 021 for its background-job, progress and cancel behaviour. Build order: feature 021, then feature 022 (region editor), then this feature (023), then feature 024 (viewer action menu and keys). The shared marked set introduced here is also used by feature 024's "mark for batch" action.
- Owner constraints for planning: no new dependency, core logic outside the user-interface layer with tests, and thin interface glue. These bind the plan, not the user-visible behaviour.
