# rust-feh

![rust-feh — central image browser with a resizable right preview](docs/assets/readme-screenshot.png)

Linux-first **feh orchestrator**: browse and select images at scale in a lightweight GUI; open and navigate via **feh**. Lightweight resize for common formats uses the in-process `image` crate; optional ImageMagick extends format coverage when installed.

**Not a feh replacement** — the GUI owns folder scan, filter, sort, and launch; **feh** owns the viewer.

## Why rust-feh? (Security)

rust-feh exists because the legacy **nfeh** (removed from the tree on 2026-11-23, see below) was both functionally obsolete and a security risk. The table below describes the removed archive: Codacy scanning of that codebase had revealed **4 HIGH-severity CVEs** in its 2016-era npm dependency tree — all in `minimatch@3.0.3`:

| CVE | Issue | Severity |
|-----|-------|----------|
| CVE-2026-26996 | Denial of Service via crafted glob patterns | HIGH |
| CVE-2026-27904 | Catastrophic backtracking / ReDoS in glob expressions | HIGH |
| CVE-2022-3517 | ReDoS via braceExpand function | HIGH |
| CVE-2026-27903 | Unbounded recursive backtracking via crafted glob patterns | HIGH |

Patching was infeasible — the entire dependency chain (Electron 1.x, React 15, MobX, webpack 2) is end-of-life and unmaintainable. Rather than patch holes in abandonware, rust-feh was written from scratch as a **modern, safe Rust application**:

- **Pure Rust** — no npm, no transitive JS dependency chains, minimal attack surface
- **No network access** — entire classes of vulnerabilities eliminated by design
- **Auditable deps** — eframe (re-exports egui), walkdir, image crate, rfd, which, arboard, serde, serde_json. All known, verifiable crates
- **Sandboxed feh integration** — external viewer runs as an unprivileged subprocess

The original nfeh code was removed on 2026-11-23 and is preserved at git tag `archive-original-nfeh-final` (first commit containing it: repository root commit `13f90b1`; upstream https://github.com/fa7ad/nfeh, MIT, © 2016 Fahad Hossain). See [issue #35](https://github.com/kairin/000-222-rust-feh/issues/35) for the full audit trail.

## Status

From-scratch Rust successor to the retired **nfeh** — same broad idea (pick from a folder, act on images), different architecture: feh is actually invoked, lists scale to 10k+ images, and the runtime is a single native binary (eframe, which re-exports egui; no Electron).

- The original nfeh code was removed on 2026-11-23; it is preserved at git tag `archive-original-nfeh-final`.
- **Active product and UX requirements:** [docs/UI-UX-REDESIGN.md](docs/UI-UX-REDESIGN.md) · **Shipped outcomes and retained evidence:** [docs/PROJECT-HISTORY.md](docs/PROJECT-HISTORY.md)

## Requirements

- Rust (stable) — **install via rustup** (see below)
- `feh` (for viewing): `sudo apt install feh`
  - RHEL 10: no `feh` package exists in the standard, EPEL or RPM Fusion repositories (checked 2026-11-23); build feh from source or put any `feh` on PATH.
- For the dev scripts in `scripts/`: ripgrep (`sudo apt install ripgrep`; RHEL 10: `sudo dnf install ripgrep`, verified with `dnf repoquery ripgrep`)
- Optional: `magick` or `convert` (ImageMagick) for more format options in image tools (RHEL 10: `sudo dnf install ImageMagick`, from EPEL)
- Optional: `magick-cache` (ImageMagick 7+) for persistent cache and **Prepare Fast feh** (see below)

### Image Tools & Magick Cache

The existing Image Tools panel:

- **Single / Batch**: resize (fit modes, filter, quality), numeric crop with live preview, format convert; safe output to subfolder or suffix; in-place requires double confirmation + backup.
- **Rename**: pattern tokens `{original}`, `{ext}`, `{counter:03}`, `{date:YYYYMMDD}` with live preview.
- **Cache**: enable cache (root, passkey, TTL); automatic put/get on ops; **Pre-cache folder** and **Prepare Fast feh** (background jobs); **Launch feh on optimized** after prepare-fast.

`magick-cache` is optional but required for persistent cache and prepare-fast acceleration. It is **not** in the default `imagemagick` apt package — build from source. Full install, passkey setup, in-app configuration, verification, and troubleshooting:

**→ [docs/MAGICK-CACHE-SETUP.md](docs/MAGICK-CACHE-SETUP.md)**

Quick reference after install:

```bash
# One-time (external; rust-feh does not run create for you)
mkdir -p ~/.cache/rust-feh-magick
echo -n "your-secret-passkey" > ~/.magick-cache-passkey
chmod 600 ~/.magick-cache-passkey
magick-cache -passkey ~/.magick-cache-passkey create ~/.cache/rust-feh-magick

# In app: Image Tools → Cache → enable, pick root + passkey, Apply cache settings
# Verify: cargo test --test integration_image_tools cache_repeat_resize_faster_when_cache_available -- --nocapture
```

### Install Rust (do this first)

If `cargo` is not found, install the official toolchain with **rustup** (newer than the cargo in most distro packages):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Follow the prompts (default is fine).

Then either open a **new terminal** or run:

```bash
source ~/.cargo/env
```

Verify:

```bash
cargo --version
rustc --version
```

### Optional: system libraries for GUI on Ubuntu/Debian

```bash
sudo apt update
sudo apt install -y build-essential pkg-config libssl-dev \
    libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev
```

### Optional: system libraries on RHEL 10 (dnf)

Package names below were checked with `dnf repoquery` on RHEL 10.3. `ImageMagick` and `ImageMagick-devel` (7.1.2.35) come from EPEL.

```bash
sudo dnf install gcc pkgconf-pkg-config openssl-devel libxcb-devel
# Optional tools: make, git, cargo, clippy, rustfmt, ImageMagick, ImageMagick-devel
sudo dnf install make git cargo clippy rustfmt ImageMagick ImageMagick-devel
```

RHEL 10: no `feh` package exists in the standard, EPEL or RPM Fusion repositories (checked 2026-11-23); build feh from source or put any `feh` on PATH. For the MagickCache autotools packages (`automake autoconf libtool`), see [docs/MAGICK-CACHE-SETUP.md](docs/MAGICK-CACHE-SETUP.md).

## Libraries & tools

### In-process (Rust crates)

| Crate | Role |
|-------|------|
| **eframe** (re-exports egui) | Native GUI (OpenGL/glow backend) |
| **walkdir** | Recursive folder scan |
| **image** | Resize/convert for jpg/png/webp (Image Tools) |
| **which** | Detect `feh` / `magick` on PATH |
| **rfd** | Native “Choose folder” dialog |
| **arboard** | Clipboard (Copy path, Copy image) |
| **serde** + **serde_json** | Save and load launch entries and action preferences as JSON |

Core modules: `scanner`, `ui_logic`, `tool_caps`, `image_proc`, `types` (GUI in `main.rs`).

### External tools (PATH)

The current UI layout and redesign are documented in [UI-UX-REDESIGN.md](docs/UI-UX-REDESIGN.md).

| Tool | Required? | Role |
|------|-----------|------|
| **feh** | Yes | Open images, slideshow, navigate the filtered filelist (existing Image actions) |
| **ImageMagick** (`magick` / `convert`) | Optional | Magick-detect unlisted formats at scan; convert/view exotic types |
| **magick-cache** | Optional | Persistent image cache + Prepare Fast feh ([setup guide](docs/MAGICK-CACHE-SETUP.md)) |
| **image crate** | Built-in | Resize supported, decodable image selections |

After installing a missing tool, use the existing **Recheck tools on PATH** action.

## Resource usage

There is no in-app RAM/CPU meter. Use the scripts below (or `ps` / `/proc`) from a second terminal while rust-feh is running.

![Automated resource measurement script output (pre-019 capture)](docs/assets/readme-resource-measure.png)

```bash
# Full protocol: 10k fixture, 60s of samples, PASS/FAIL vs 150 MB goal
./scripts/measure-resources.sh 10000 60

# One-shot RSS in KB
./scripts/sample-rss.sh

# Live watch
watch -n 1 'ps -o pid,rss,vsz,%cpu,%mem,cmd -p $(pgrep -x rust-feh)'
```

![Quick RSS / ps check while 500 images are loaded (pre-019 capture)](docs/assets/readme-resource-ps.png)

**Measured on this machine before feature 019 (metadata-only list, no thumbnails):**

| Images loaded | RSS peak | SC-004 goal |
|---------------|----------|-------------|
| 1,000 | ~124 MB | < 150 MB — pass |
| 10,000 | ~126 MB | < 150 MB — pass |

**2026-10-05, after feature 019:** the validation recorded about 108.5 MiB (111,072 KiB) after U3 for a load-only fixture of invalid JPEGs. This is not image-preview decode cost. See [validation-results.md](specs/019-browser-first-ux/validation-results.md).

**Note:** `feh` runs as a **separate process** when you open an image — its memory is not included in `rust-feh` RSS.

Test hook for scripts: `RUST_FEH_START_FOLDER=/path/to/images ./rust-feh` auto-loads a folder on startup.

## Build & Run

```bash
cargo run --release
```

The binary ends up at `target/release/rust-feh`.

To place a copy at the project root:

```bash
./build-and-place.sh
```

Then you can run `./rust-feh` from the root.

## Current workspace

- The active browser-first layout and acceptance criteria are described in [UI-UX-REDESIGN.md](docs/UI-UX-REDESIGN.md).
- **Virtualized browsing**: `show_rows` for flat list and folder tree — smooth on 10k+ images (metadata only)
- **Flat list**: Folder + Filename + **Status** columns (`native`, `magick · awaiting convert`, `converted`)
- **Folder tree**: toggle Flat list / Folder tree; expand/collapse folders with per-folder counts
- **Scan inventory**: native listed, magick-detected, converted, awaiting convert, and non-image skipped counts are available in Tools → Session status and inventory.
- **Filter and sort**: visible above the central list; Path / Name / Folder sort with scroll reset. Up, current path, List/Tree, and subfolder navigation stay with the browser.
- **Open folder** loads a folder; native formats (jpg, png, webp, gif, bmp) plus optional ImageMagick identify for unlisted types
- Select image in list; first image auto-selected on load — **feh does not auto-launch**
- **Open in feh** and **More** are visible for the current selection; More reuses existing Save a copy, Move to, Resize, Convert, Copy path, and Copy image actions. Open in feh is a round-trip: closing it returns the viewed image to the preview. In a feh window opened with **Open in feh**, key `1` copies the shown image to `~/Pictures/picked` (created if missing; `cp -n`, so it never overwrites). Key `1` does not work in Saved feh launches, **Launch feh on optimized**, or **Open group in feh**. Those standalone `feh` windows do not update the right Preview when you close them.
- The selected image appears in a resizable right Preview; narrow windows switch to the same preview body with a Back to list control. Preview decoding remains asynchronous.
- Graceful degradation when `feh` is missing (disabled buttons, clear status message)
- Existing scan settings, Image Tools and pinning, saved feh launches, status/inventory, activity log, format support, and installed-tool recovery are available on demand from **Tools**.
- **Feh-first scanning**: extension-only scan by default (~milliseconds on large photo folders); list fills incrementally; **Open in feh** works while scan runs; optional “Detect exotic formats (slow)” for ImageMagick deep scan
- **Background scanning**: UI stays responsive on large or network paths; NAS/GVFS never run per-file ImageMagick identify
- **Session status**: during a scan the pulse colour changes and a `| / - \` spinner turns

### Exact duplicate detection

Open a folder, wait for it to finish loading, then click **Scan for exact duplicates** next to **Open folder** in the main window. The scan checks the loaded images for byte-identical files and opens the Duplicates results window. You can reopen the results from **Tools → Duplicates…**. The scan uses Rust’s standard library and runs on demand.

During a scan, the Duplicates window and Session status show three monotonic phases in order. The phases check file metadata, compare file starts, and compare file contents. Progress also shows bytes read, groups found, skipped files, elapsed time, and time since the last completed read.

When a scan ends, the app logs one outcome to the Activity log: completed, cancelled, or failed. A scan fails if the worker stops or if the open folder changes during the scan.

Click `Cancel` to stop an active scan. The status changes to `Cancelling after the current read…`. You cannot start a new scan until the current read finishes. If the time since the last completed read keeps growing on an unresponsive share, restart `rust-feh`.

When groups appear, toggle `Duplicates only` in the browser bar to filter the workspace. This toggle works in both Flat list and Folder tree views.

Click a duplicate candidate row to select that image in the right Preview, which shows its pixel dimensions after decode. Click **Open group in feh** to check one group at full resolution in a standalone `feh --filelist` window.

Mark each copy to retain with `Keep`, then click `Move to quarantine` to move the extra copies to the displayed destination. The default is `duplicates/` inside the open folder. To save a different destination or restore the default, use **Tools → Quarantine settings**. At least one file per group stays marked `Keep`. Quarantine moves are collision-safe and verify copied byte lengths.

Before `Move to quarantine` creates the quarantine folder, the app rechecks each group member. It checks regular-file status, size, and modification time against the scan record. If only the modification time changed, the app compares file bytes again so touched identical files still move. If external changes rewrote or replaced a file, the app skips it or blocks the group with a warning.

Further work is possible in areas such as thumbnail grid, richer tools, or config, but no specific features are committed.

## Architecture (high level)

See [the active UX plan](docs/UI-UX-REDESIGN.md) for current requirements and the [project history](docs/PROJECT-HISTORY.md) for shipped outcomes. Core modules (`scanner`, `image_proc`, `tool_caps`, `ui_logic`, `types`) are independent of the egui GUI; `main.rs` handles rendering and feh subprocess spawn.

## Documentation

- [Active product and UX plan](docs/UI-UX-REDESIGN.md)
- [Shipped outcomes and historical evidence](docs/PROJECT-HISTORY.md)
- [Magick-cache setup](docs/MAGICK-CACHE-SETUP.md)

## Verification

```bash
./scripts/validate-feature-001.sh
./scripts/validate-gui-performance.sh
```

The feature 003 script runs its automated checks and prepares the existing fixture. For the
manual interaction/performance protocol, use U4 in the active UX plan. Historical results
remain at [feature 003 validation results](specs/003-gui-performance-validation/validation-results.md);
see also the [feature 001 report](specs/001-persistent-ui-virtual-browsing/validation-results.md).

## License

This project is licensed under the MIT License. See [LICENSE](LICENSE).

The original nfeh code (MIT, © 2016 Fahad Hossain, https://github.com/fa7ad/nfeh) was removed from the tree on 2026-11-23. It keeps its own MIT license and is preserved at git tag `archive-original-nfeh-final`.
