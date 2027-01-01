# Building Desktop Guardian

[Overview](../README.md) · [User guide](USER-GUIDE.md)

## Dashboard tests

The settings window hosts `src/ui` in WebView2. `src/window/dashboard.rs` supplies display snapshots and validates edits. Keep the matching x64 `WebView2Loader.dll` next to the executable. Run `cargo test --locked --release dashboard_windows -- --ignored` for the hidden WebView2 test with two simulated monitors. Set `APP_CAPTURE` to a temporary directory to save screenshots. This test does not rearrange desktop icons.

## Quick menu and sign-in

Left-click the blue owl to restore the window. Right-click to open the native text menu. The desktop command `/quick` opens a separate modeless tool window in `src/quick.rs`. Its UI thread receives a snapshot of the profile, language and theme. It hides the window before posting an action back to the main thread, which owns the desktop COM objects. Native dropdowns in the main window can run a nested message loop. The main thread defers commands received inside that loop until it can safely handle them.

On a fresh install or upgrade with startup enabled, the installer registers the quoted executable path with `/tray` in the current user's Run key. The startup switch checks the command against the running executable. If the taskbar is unavailable, the application retries registration every two seconds and listens for Explorer's `TaskbarCreated` notification.

## Background monitoring

The tray window skips frame construction while hidden. Dragging and hidden-icon selection protection keep their 55 ms response interval. After 15 seconds without input, a stationary pointer over the desktop uses a 220 ms interval instead of 55 ms. Away from the desktop the Explorer item count probe slows from 220 ms to once per second. A stable background session scans the full layout every 15 seconds instead of every 1.8 seconds. Item-count changes, a display notification or a completed drag can bring the next scan forward.

## Toolchain

Build on 64-bit Windows with Rust stable, Cargo and rustfmt. The tested toolchain uses the `x86_64-pc-windows-gnu` target. Resource compilation uses the Windows SDK `rc.exe` and the x64 .NET Framework 4 resource converter. MSI packaging uses the WiX 4 command-line tool. The installed app runs as a native executable.

Use a PowerShell session with Cargo, `rc.exe` and `wix.exe` on PATH. Alternatively, set `RC_EXE` to the full SDK compiler path. The release script also recognizes a local SDK in `tmp/sdk`, WiX in `tmp/wix` and project-local rustup and Cargo directories.

## Build and verify

From the repository root, run the following command in PowerShell.

```powershell
.\build\release.ps1 -TestUI
```

Add `-Offline` when all locked dependencies are cached. The script checks formatting, runs the test suite, builds the release executable and packages the MSI. It extracts the executable from the installer and compares the SHA-256 hashes before copying the verified package to `dist/`.

The optional UI test opens an isolated preview with sample positions. It checks the small and large window icon dimensions against the actual window DPI. It switches languages in both directions, checks the protection switch, selects a grid cell, edits rows and columns, changes icon size and creates a profile. It also checks hiding and showing icons, the Hidden filter, paging, a custom zone, the wallpaper preview and Undo and Redo for both draft and committed changes. The wallpaper toggle is simulated in preview mode. The search test checks accent-insensitive matching and filter changes. The move test returns one icon and uses Undo and Redo to repeat the operation. Test the New and Moved filters, simulated arrivals, the three color controls and settings profile creation in both languages. It writes screenshots to `tmp/screens/`. Preview mode does not move your icons, write user settings or register tray and desktop commands.

The smoke test hides the window, restores it with a left click and cancels the menu after right-click and keyboard context commands. It opens the Quick menu through the application command. It checks the translated labels, separate UI thread, close button, Escape, deactivation, system close and Open app. The final check closes the preview while the profile list is open.

For a full export and import through the native file dialogs, run the optional exchange test on a built executable. The test verifies grid dimensions, zone and icon size in layout JSON. It verifies the starting cell of a moved icon after a layout round trip. It also checks the Windows color and picture dialogs, confirms the picture bytes match, exports settings, imports them under a duplicate name and exercises Apply, Undo and Redo. The separate image round-trip test decodes a sample PNG in two temporary libraries and rejects invalid settings.

```powershell
.\build\smoke.ps1 -Executable "$env:CARGO_TARGET_DIR\release\desktop-guardian.exe" -TestExchange
```

To check the desktop integration without changing any positions, run the debug build from a console.

```powershell
cargo run --locked -- --probe
```

The probe reports display keys, icon counts and proposed moves. On systems where the GNU linker has trouble with accented paths, use an ASCII-only directory for `CARGO_TARGET_DIR` and for the Rust sysroot. The release script uses a temporary target directory when the workspace path contains non-ASCII characters.

### Live Explorer check

The standard test run skips the two Windows integration tests. To run it on a test desktop with other layout managers stopped, use the commands below. The test creates one temporary text file, assigns its icon to a free cell and hides it using an isolated profile. It checks that the file still exists, exercises selection filtering on the disposable item, tests undo and redo, checks a normal exit and simulates uninstall cleanup before testing a custom position. It then removes the file and compares the original positions and alignment setting. Use an idle test desktop because interacting with Explorer during the check can affect its measurements.

```powershell
$env:GUARDIAN_TEST_DESKTOP = [Environment]::GetFolderPath('DesktopDirectory')
cargo test --locked live_grid_probe -- --ignored --nocapture
```

### Wallpaper checks

The following read-only check serializes the primary display's wallpaper settings, reconstructs the slideshow list in memory and verifies the paths, flags and interval. It never sets a wallpaper.

```powershell
cargo test --locked check_wallpaper_backup -- --ignored --nocapture
```

For a visual check, run `cargo test --locked render_local_wave_previews -- --ignored --nocapture`. This writes a full-size BMP for each connected display to `tmp/wave-preview/`. The diagnostic uses generated waves even when a photo is selected. Keep these files private because they show the location of your icons.

Run `--probe` to match Explorer displays to Windows wallpaper targets by full desktop rectangle, including negative offsets. The probe renders each frame in memory and reports its dimensions and glow count without changing the desktop. An empty display should report zero glows. Check both the laptop and a portrait monitor, then exchange their positions.

The renderer uses local grid cells and accounts for taskbars on the top or left. Each device has its own BMP names and palette. Settings exports use display order and embed pictures in format 2. Single-display exports retain format 1. The combined settings file limit is 56 MiB.

The tests in `src/waves/tests.rs` use a simulated Windows wallpaper service. They cover reversed enumeration, mirrored legacy backgrounds, manual changes, disconnects, rollback and slideshow recovery. On a dedicated Windows test account, apply different pictures, move an icon between screens, change the primary monitor and restore the original wallpapers or slideshow.

## Display setups

The read-only `--probe` command reports each work area in Explorer client coordinates and counts proposed moves. Use `--preview-displays` for a sample landscape and portrait pair. Run `build/smoke.ps1 -Executable <path> -Displays` to check the selector, grid edits, wallpaper controls, undo and both languages without moving desktop icons.

The primary monitor comes first. Sort the remaining monitors by a local fingerprint of the device interface. The setup key includes those fingerprints and orientations. Exclude pixel dimensions, DPI, taskbar size and desktop offsets. Wait for Explorer to stabilize before switching profiles. Keep the active group in the original relative slot and park inactive groups with their own history, undo and redo stacks.

On a topology change, `src/docking.rs` composes the active primary with saved secondary panels by device identity. Rebase move origins, retain the two orientations and return detached items to free cells. Only first-time setup or an explicit capture should learn positions from Explorer. The `linked_primary` field marks completion of the one-time upgrade for old docked profiles. Use `--probe` to check the proposed move count and the primary pending and moved counts before applying any changes.

Each screen reserves 80 column indices, the maximum supported grid width. Convert a stored cell with the helpers in `src/displays.rs` before drawing or editing a local grid. Each move origin includes its original screen. Single-display exports retain format 1. Format 2 adds the other grids and omits monitor identifiers.

## Paired monitor layouts

Each monitor has one live grid and an optional opposite orientation in `Layout.other`. The latter stores monitor-local cells. The active grid still uses the original bands. When loading older data, look up the same profile name on the rotated setup before creating a transposed starting grid. Offline templates retain both aspect ratios. An exported layout carries both grids without physical device identifiers.

Use the orientation-independent display sequence to find the last active configuration when reconnecting. On rotation, swap just the affected panels. Keep existing cells fixed while placing new items. Windows still shares a single icon size across the active panels. If a smaller work area cannot fit the requested spacing, check capacity before applying changes.

Use `editor_area` for both rendering and hit testing. Keep grid drafts and their undo stacks separate until the user saves. Saving only an inactive grid writes the profile without repositioning the desktop. Cache Windows icons only for local, present entries and release them when the main window hides.

## Layout invariants

- Each visible icon has one distinct cell. An idle desktop keeps the same cells across resolution changes. Incoming items claim free cells after existing icons have been placed, even if Explorer displaced the existing icons first.
- Hidden entries keep a preferred cell, which another icon may occupy. Store visibility in the profile and in exported layouts. Keep files and file attributes unchanged. The Explorer adapter positions hidden items beyond the leftmost monitor. Normal exit leaves them parked. The MSI removal action uses `/remove` to bring them back and restore alignment.
- Register the desktop selection shortcut only while the desktop list has focus and the profile has hidden icons. The tray's protection-only mode keeps checking hidden positions and selection without managing the visible grid.
- A custom region stores an anchor and a second corner in grid cells. Resize it with grid edits. Rank free cells by membership in the region, square ring and distance from the anchor. Keep the pending and moved sets disjoint. They must be subsets of the visible cells. A deliberate drop into another cell changes the icon to moved. Reflow leaves its status intact. Mark sorted removes either flag. Capture clears both sets.
- Keep the first cell and prior New status in `origins` for the duration of a move. Earlier files may omit this map. Validate that each origin belongs to a moved icon and falls within the grid. Check the complete map before returning a group so swaps succeed and collisions fail atomically. Preserve the starting cells when inserting strips and remove origins that fall in a deleted strip.
- Apply a row or column edit to a copy. Move unaffected icons first and assign any displaced icons to nearby free cells. Reject a change that cannot fit.
- Grid previews keep temporary undo and redo lists. Confirmed edits store up to 50 snapshots of the profile group in the local library. Settings application adds its prior values to one undo step. Validate the new grid before changing the desktop. Compensate for failed updates to Windows settings or local storage. Check new changes against the saved language, legacy profiles, hidden items, full grids and restart tests.

## Source map

| Path | Responsibility |
| --- | --- |
| `src/desktop.rs` | Read Explorer's folder view and apply positions, alignment and icon size |
| `src/displays.rs` | Switch display setups and map between saved positions and individual grids |
| `src/grid.rs` | Map cells across work areas, resolve collisions and handle grid changes |
| `src/settings.rs` | Validate settings profiles and JSON exchange, adapt cell assignments to a smaller grid |
| `src/style.rs` | Mix saturation, validate and scale images with Windows Imaging Component, store pictures and encode them for profile exchange |
| `src/waves.rs` | Render the preview and desktop bitmap and save or restore Windows wallpaper settings |
| `src/engine.rs` | Coordinate manual actions, automatic checks and preview mode |
| `src/model.rs` | Persist settings and history, migrate the XML library and validate layout exchanges |
| `src/i18n.rs` | Pair English and Czech messages and format icon counts |
| `src/view.rs` | Draw the native interface, including theme and DPI handling |
| `src/window.rs` and `src/shell.rs` | Handle window events, single-instance commands, tray menus and desktop integration |
| `build/` and `installer/` | Application resources, tests, release script and WiX source |

## Change a label

Add one row to the message table in `src/i18n.rs` with both language variants. Use its key in the interface and menus. Check both languages in the preview and keep all documentation in English. Use sample data for screenshots so no real desktop paths appear in the repository.

## Rebuild the owl icon

The application, tray, Start shortcut and MSI use [the Windows icon](../build/app.ico). The README shows [the 512-pixel preview](guardian.png). The top bar uses the same embedded resource. The vector paths and pixel alignment rules live in `build/icon.ps1`. Rebuild the ICO from the repository root on Windows with PowerShell.

```powershell
.\build\icon.ps1 -Preview "$PWD\docs\guardian.png"
```

The file contains 19 transparent sizes from 16 to 256 pixels. Frames up to 48 pixels use 32-bit DIBs with matching masks. Larger frames use PNG. Run the UI test after changing the design and inspect the small and large icons in `tmp/screens`. The app requests the caption and taskbar sizes using the window DPI and the notification icon using the taskbar DPI.

## Prepare a release

Keep the package version in `Cargo.toml`, the file and product versions in `build/app.rc` and the MSI version in `installer/DesktopGuardian.wxs` in sync. Preserve the upgrade code to retain the upgrade path.

Keep build caches and logs under `tmp/`, retired installers under `archive/` and the current MSI and checksum under `dist/`. These directories are excluded from Git. Commit source, tests, documentation and `Cargo.lock` together. Publishing is a separate step.
