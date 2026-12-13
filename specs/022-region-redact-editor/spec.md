# Feature Specification: Region Editor for Cover, Mosaic and Blur

**Feature Directory**: `specs/022-region-redact-editor`

**Feature Branch**: not created yet (branch names follow `YYYYMMDD-HHMMSS-short-name`)

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "I want to include things like add mosaic pattern intelligently or blur or redact parts of an image." Owner decisions of 2026-12-04, after an architecture review: the region is chosen in the app's preview, not in feh; "intelligent" means automatic strength and repeating the last regions for now, with face detection as a later, separate feature; this editor is built before the thumbnail gallery.

## User Scenarios & Testing *(mandatory)*

The user is one person who browses large image folders and sometimes needs to hide part of a picture before sharing or keeping it: a face, a name, a number plate, a document. They must never lose or damage the original, and a hidden area must stay hidden.

### User Story 1 - Cover part of an image and save a safe copy (Priority: P1)

The user selects an image, opens the region editor, drags a rectangle over the part to hide, and saves. The app writes a new image file in which that area is a solid block. The original file is unchanged.

**Why this priority**: A solid cover is the only edit that reliably hides content. It is the smallest useful version of the feature, and it sets the safety rules that every other edit uses.

**Independent Test**: Open an image, cover one area, save. Confirm that a new file exists, that the covered area in it is one solid colour, that the original file is byte-for-byte unchanged, and that the new file has no embedded metadata.

**Acceptance Scenarios**:

1. **Given** a selected image, **When** the user drags a rectangle on the preview, **Then** the rectangle is shown on the image where the user dragged, and the user can move, resize or remove it before saving.
2. **Given** one cover region, **When** the user saves, **Then** a new file is written, the covered area in it is fully opaque, and the original file is unchanged.
3. **Given** a saved copy, **When** anyone inspects that file, **Then** nothing in it holds the original pixels of the covered area: no hidden layer, no embedded preview picture, and no camera or location data.
4. **Given** a file with the output name already exists, **When** the user saves, **Then** the app uses a different name and overwrites nothing.
5. **Given** the save fails part-way (for example, the disk is full), **When** the user looks at the folder, **Then** the original is unchanged and no partial output file is left behind.
6. **Given** an image that is displayed larger or smaller than its real size, **When** the user covers an area and saves, **Then** the covered area in the output is the same part of the picture that the user marked.

---

### User Story 2 - Soften an area with mosaic or blur (Priority: P2)

The user marks an area and chooses mosaic or blur instead of a solid cover, because the picture should still look natural. The app picks a strength that suits the size of the area, so the user does not have to tune numbers.

**Why this priority**: This is what the owner asked for by name. It comes after Story 1 because it reuses the same marking and saving steps, and because mosaic and blur hide less reliably than a solid cover.

**Independent Test**: Mark one small and one large area as mosaic, save, and confirm that both are unreadable without any strength setting by the user. Repeat with blur.

**Acceptance Scenarios**:

1. **Given** a marked region, **When** the user sets its type to mosaic or blur, **Then** the preview shows what the result will look like before saving.
2. **Given** regions of very different sizes, **When** the user saves with the automatic strength, **Then** each region is softened in proportion to its size, and no region is softened less than a fixed minimum.
3. **Given** a mosaic region, **When** the user saves, **Then** the mosaic blocks are whole blocks; the region is widened slightly where needed so no thin strip of clear picture remains at its edge.
4. **Given** the user wants a stronger or weaker effect, **When** they change the strength of a region, **Then** the preview updates, and the strength cannot go below the fixed minimum.
5. **Given** the editor, **When** the user reads the names of the three edit types, **Then** only the solid cover is called "redact", and mosaic and blur carry a note that they are for appearance and may not hide text or faces from a determined viewer.

---

### User Story 3 - Several regions, exact positions, and repeating the last regions (Priority: P3)

The user marks several areas on one image, each with its own type. For exact work they type a position and size. For a run of similar pictures (for example, screenshots of the same window) they apply the regions of the last saved image to the next one with one action.

**Why this priority**: These make the editor fast for real batches. Stories 1 and 2 are useful without them.

**Independent Test**: Mark three regions with three different types on one image and save. Select another image with the same pixel size, use "repeat last regions", and confirm the same three regions are applied. Select an image with a different pixel size and confirm the repeat is refused with a reason.

**Acceptance Scenarios**:

1. **Given** an image, **When** the user marks several regions and gives each a type, **Then** the saved copy has every region applied.
2. **Given** a region, **When** the user types its width, height and position, **Then** the region moves to exactly those values, and values outside the image are rejected with a message.
3. **Given** regions that overlap, **When** the user saves, **Then** a cover always wins over mosaic and blur in the overlapping part.
4. **Given** a saved edit, **When** the user selects another image of the same pixel size and chooses "repeat last regions", **Then** the same regions and types are placed on it, shown for review, and applied only when the user saves.
5. **Given** a saved edit, **When** the user chooses "repeat last regions" on an image of a different pixel size, **Then** nothing is placed and the status says why.

---

### Edge Cases

- A region is partly outside the image. It is clipped to the image.
- A region is too small to see (a stray click). It is not created.
- The user saves with no region. Nothing is written and the status says so.
- The user selects another image, or closes the editor, with unsaved regions. The regions are discarded after a warning; nothing is written.
- The image is animated. The editor refuses it with a reason, because an edit to one frame would leave the others visible.
- The image is very large. Saving does not freeze the window; the user sees that work is in progress and can keep browsing.
- The image is stored rotated (the camera recorded a turn instead of turning the pixels). The regions land on the part of the picture the user marked, and the output is not turned unexpectedly.
- The image cannot be decoded, or its type cannot be written. The editor refuses it with a reason and writes nothing.
- The original file changed or disappeared between marking and saving. The save is refused with a reason.
- The folder is read-only or full. The save fails with a clear message and the original is unchanged.
- The image is on a network folder. The same rules apply; a slow write shows as work in progress.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The user MUST be able to open a region editor for the selected image from the app's image actions.
- **FR-002**: The user MUST be able to mark a rectangular region by dragging on the image preview, and to move, resize and remove a region before saving.
- **FR-003**: The user MUST be able to set and read a region's width, height and position as numbers, in the image's own pixels.
- **FR-004**: The user MUST be able to mark more than one region on one image, each with its own type.
- **FR-005**: Each region MUST have one type: solid cover, mosaic, or blur.
- **FR-006**: The preview MUST show the effect of every region before the user saves.
- **FR-007**: For mosaic and blur, the app MUST choose a default strength from the size of the region. The user MAY change it. The strength MUST NOT go below a fixed minimum.
- **FR-008**: A mosaic region MUST be made of whole blocks. The app MUST widen the region where needed so that no unsoftened strip remains inside the area the user marked.
- **FR-009**: Where regions overlap, a solid cover MUST take priority over mosaic and blur.
- **FR-010**: Saving MUST write a new file. The app MUST NOT change, replace or delete the original file.
- **FR-011**: Saving MUST NOT overwrite any existing file. When the output name is taken, the app MUST choose another name.
- **FR-012**: A failed save MUST leave the original unchanged and MUST leave no partial output file.
- **FR-013**: The saved file MUST contain only the edited picture. It MUST NOT contain the original pixels of an edited region in any form, including layers, embedded preview pictures, or edit history.
- **FR-014**: The saved file MUST NOT carry the original's embedded metadata (camera data, location, embedded preview picture, comments).
- **FR-015**: The region in the saved file MUST cover the same part of the picture that the user marked on the preview, for every display size and for images stored rotated.
- **FR-016**: The editor MUST name only the solid cover "redact". It MUST tell the user that mosaic and blur change appearance and may not hide text or faces from a determined viewer.
- **FR-017**: Inside the region editor, the user MUST be able to place the regions of the last saved edit on another image when both have the same pixel size; the placed regions MUST be shown for review and applied only when the user saves. For a different pixel size, the app MUST refuse and say why. (When invoked from a viewer number key in feature 024, "repeat last regions" writes a new edited copy directly if the pixel size matches, keeping the original untouched.)
- **FR-018**: The app MUST refuse animated images, images it cannot decode, and images whose type it cannot write, each with a reason, and MUST write nothing for them.
- **FR-019**: Saving MUST NOT freeze the window. The user MUST see that the save is in progress and MUST be able to keep browsing.
- **FR-020**: Each save, refusal and failure MUST appear in the status and the Activity log, with the output file name when one was written.
- **FR-021**: The app MUST refuse to save when the original file changed or disappeared after the regions were marked.
- **FR-022**: The feature MUST work without a network connection and MUST NOT send any image data anywhere.
- **FR-023**: The feature MUST NOT detect faces, text or other content automatically. Every region comes from the user or from "repeat last regions".

### Key Entities

- **Region**: One rectangle on an image: position and size in the image's own pixels, a type (cover, mosaic, blur), and a strength for mosaic and blur.
- **Region set**: The regions marked on one image. The last saved set is remembered for the session so it can be repeated.
- **Edited copy**: The new file written by a save. It is linked to its original only by its name and folder.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A user can cover one area of a selected image and save a copy in under 30 seconds, with no typed numbers.
- **SC-002**: In 100% of saves, successful or failed, the original file is byte-for-byte unchanged.
- **SC-003**: In 100% of saved copies, every pixel inside a solid cover region has the cover colour, and the file contains no embedded metadata or embedded preview picture.
- **SC-004**: In tests with small, medium and large regions, text at normal reading size inside a mosaic or blur region with the automatic strength cannot be read by a person.
- **SC-005**: In tests at several display sizes and with images stored rotated, the saved region is within 1 pixel of the marked region on every side, apart from the widening that mosaic blocks need.
- **SC-006**: "Repeat last regions" places the same regions on an image of the same pixel size in one action, and is refused in 100% of tests on an image of a different pixel size.
- **SC-007**: The window stays responsive while a copy of a 50-megapixel image is saved.
- **SC-008**: No existing file is overwritten in any test, including when the output name is already taken.
- **SC-009**: Existing image actions, folder listing and the existing test suite do not regress.

## Assumptions

- The user is one person on a Linux desktop. There are no accounts or shared sessions.
- The edited copy is written next to the original, in the same image type, with a name that marks it as edited. It appears in the list like any new file. A choice of output folder is out of scope.
- The solid cover is black. A choice of colour is out of scope.
- Regions are rectangles aligned with the image. Free shapes, ellipses and rotated rectangles are out of scope.
- "Intelligent" means: automatic strength from region size, whole-block mosaic with a safety margin, and "repeat last regions". The owner accepted this on 2026-12-04.
- Automatic face or text detection is a later, separate feature. It would need a new dependency and an owner decision, and would only suggest regions for the user to confirm.
- The last region set is kept for the session only. Nothing new is saved between sessions.
- The viewer (feh) cannot mark a region. Action keys in the viewer that open this editor or repeat the last regions belong to the later viewer-actions feature, not to this one.
- Editing happens in the app because the viewer has no region selection; viewing, zoom and navigation stay with the viewer.
- Batch editing of many images in one step, undo after saving, and editing in place are out of scope.
- Owner constraints for planning: no new dependency, core logic outside the user-interface layer with tests, and thin interface glue. These bind the plan, not the user-visible behaviour.
- Order agreed with the owner: feature 021 (duplicate scan progress), then this feature (022), then feature 023 (thumbnail gallery), then feature 024 (viewer action menu and keys).
