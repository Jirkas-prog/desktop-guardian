<img align="right" src="docs/guardian.png" width="82" height="82" alt="Desktop Guardian owl">

# Desktop Guardian

**[Download for Windows x64](https://github.com/Jirkas-prog/desktop-guardian/releases/download/v2.12.3/DesktopGuardian-2.12.3-x64.msi)** · [Release notes](https://github.com/Jirkas-prog/desktop-guardian/releases/tag/v2.12.3) · [SHA-256](https://github.com/Jirkas-prog/desktop-guardian/releases/download/v2.12.3/DesktopGuardian-2.12.3-x64.msi.sha256) · [Jirka Hub](https://github.com/Jirkas-prog/jirka-store#readme)

In [Jirka Hub](https://github.com/Jirkas-prog/jirka-store), select **Install** or **Update** on the Desktop Guardian card. The dashboard uses the Microsoft Edge WebView2 Runtime.

**Keep your Windows desktop in order.** Make space between groups of icons, hide shortcuts for a presentation and undo a change in one click. Desktop Guardian remembers separate layouts for landscape, portrait and multiple displays. Each monitor can have its own wallpaper.

[Quick start](#quick-start) · [Grid](docs/USER-GUIDE.md#choose-your-grid) · [New icons](docs/USER-GUIDE.md#choose-where-new-icons-go) · [Color waves](docs/USER-GUIDE.md#color-waves) · [Review moves](docs/USER-GUIDE.md#review-and-reverse-moves) · [Settings profiles](docs/USER-GUIDE.md#settings-profiles) · [Layout files](docs/USER-GUIDE.md#export-and-import-a-layout) · [Build and test](docs/DEVELOPMENT.md)

![Resizable window and two example monitors](docs/displays.png)

**Ctrl+K** opens a searchable menu. The resizable WebView2 window uses a compact navigation rail at smaller sizes. When you close the window, the Rust tray monitor continues without the dashboard.

Each monitor card has two previews. **Landscape** is on the left and **Portrait** is on the right. The dot marks the orientation currently in use. Click either preview to edit its grid and drag icons. You can also [design a layout for a disconnected monitor](docs/USER-GUIDE.md#design-a-layout-offline). The **Wallpaper** page previews your actual background settings.

Hover over a navigation icon to see its name. Press **Ctrl+K** to find a page or a saved layout profile. Select a result with the arrow keys and press Enter. Press Esc to dismiss the search. **Ctrl+F** still searches individual desktop icons.

**2.12.3** · Connecting an extended display keeps the current primary grid and its saved positions. The other screen restores its own icons. The first launch repairs older docked layouts when a matching single-display layout exists.

## Quick start

1. Run `DesktopGuardian-2.12.3-x64.msi` and open **Desktop Guardian** from Start.
2. To switch from Czech to English, select **Settings** at the bottom of the sidebar, then choose **English** in the first row.
3. Right-click a blank spot on the desktop. Under **View**, enable **Show desktop icons** and turn off **Auto arrange icons**.
4. Open **Grid** and click a cell. Insert a column to its left or right, add a row above or below, or remove the selected row or column. Check the preview and select **Apply grid**.

Drag an icon to a new location. When you release it, the app snaps it to the nearest free cell and remembers the move. Choose **Update layout** to accept the arrangement. When an installer adds a shortcut, existing icons keep their cells. New icons fill a compact area at the top right by default.

## Switch between displays

Rotate the laptop or connect a second display in **Extend** mode. Desktop Guardian remembers both orientations for each monitor in a profile. Each orientation has its own row count, column count and icon positions. The primary layout follows the same monitor across connections. Place an icon on the external display by dragging it there. Changing resolution or scaling keeps the same layout.

In **Desktop overview**, choose **Edit grid** to start with the current orientation. Switch above the preview to edit the other one. Use **Enlarge grid** for more room. Drop an icon on an occupied cell to swap the two icons. Drag icons between displays in Windows. Choose **Update layout** to accept the arrangement on both screens. [Display setup guide](docs/USER-GUIDE.md#rotate-or-connect-a-display)

![Editing the portrait grid](docs/grid-portrait.png)

## Make room for new shortcuts

Use **Zone** to choose the center or click two opposite corners to draw a custom rectangle. The first click tells Desktop Guardian where to start. Existing icons keep their cells. Save a separate zone for each profile.

![Custom placement area at the top right with five occupied cells](docs/zone.png)

## See what changed

Open **Settings → Color waves**. **Blue** marks sorted icons, **orange** marks icons you moved and **red** marks untouched arrivals. Choose **Icons → Mark sorted** for one item or **Update layout** for the whole desktop. The preview can simulate new arrivals without adding files to your desktop.

![The wallpaper preview shows three new icons, one moved icon and the remaining sorted icons](docs/waves.png)

Choose a display above the color key. Each screen highlights only the icons on that screen. An empty monitor shows clean waves or your chosen picture. Select **Colors and picture** to set a different JPG, PNG or BMP, colors and saturation for each display. Select **Save appearance**, then **Apply wallpaper** if the feature is off. [Set up both screens](docs/USER-GUIDE.md#give-each-display-its-own-background)

## Undo one move without losing later work

Press **Ctrl+F** to find an icon by name. Open **Icons → Moved** to compare each starting cell with its current location. Choose **Put back** to return one icon or **Mark sorted** to keep its new place. **Put back all** can reverse a swap in one step. If another icon blocks the return, Desktop Guardian leaves the arrangement intact.

![The Moved filter shows the starting and current cell for Projects](docs/moved.png)

## Save a workspace setup

Open **Settings → Settings profiles → Save current as…**. Save a setup for work and another for presentations. Each one remembers language, theme, auto-restore, startup, grid, icon size, placement zone and wallpaper choices. Export a profile to JSON and review an imported one before choosing **Apply profile**. [See how profiles work](docs/USER-GUIDE.md#settings-profiles).

## A layout for each task

| Goal | Action |
| --- | --- |
| Keep a spare copy of your working desktop | Select **Export** to save the active layout as JSON. |
| Try a different arrangement | Select **New profile** before moving icons. Give it a name, then rearrange the desktop. |
| Recover from a shuffle | Select **Restore layout** to return to the saved cells. |
| Reverse or repeat an edit | Use **Undo** and **Redo** or press **Ctrl+Z** and **Ctrl+Y** in the app. |
| Keep a file in the Desktop folder without displaying its icon | Open **Icons** and select **Hide**. Use **Hidden → Show** to bring it back. |
| Protect hidden items from desktop **Ctrl+A** | Keep the app running or choose **Hidden icon protection only** in the tray. See [visibility limits](docs/USER-GUIDE.md#hide-and-show-icons) before exiting. |
| Bring back an exported arrangement | Select **Import** and choose the JSON file. It opens in a new profile. |

## Windows integration

- **System tray** · Left-click the blue owl to open the app. Right-click for a [short text menu](docs/USER-GUIDE.md#quick-actions). Open the app, update or restore your layout, change startup or exit.
- **Start at sign-in** · The installer sets up a quiet start in the system tray. Toggle it in the tray menu or **Settings**. Upgrades keep your choice.
- **Desktop menu** · Right-click an empty area. On Windows 11, select **Show more options** to reach the classic menu.
- **Settings → Appearance** follows Windows by default. Choose **Dark** for navy panels and light text, **Blue** for a pale blue background or **Light** for a neutral header. Your choice is saved with each settings profile.

- **Local storage** · Layouts and preferences stay in your Windows user profile. The app keeps a local recovery database for the layout library, display profiles and undo history. Layout exports may include local paths. Settings exports include the selected picture and its metadata when you use a custom background.

Desktop Guardian is a native Rust application for 64-bit Windows. See the [user guide](docs/USER-GUIDE.md) for grid limits, backups and recovery.

## Install, update or remove

The MSI installs for the current Windows user. The installer and application are unsigned. Windows may show an unknown publisher warning. Download both files from this release and compare the checksum before running the installer. In PowerShell, open the folder containing the two files and run the following command.

```powershell
$msi = 'DesktopGuardian-2.12.3-x64.msi'
$expected = (Get-Content -LiteralPath "$msi.sha256" -Raw).Split(' ')[0]
if ((Get-FileHash -LiteralPath $msi -Algorithm SHA256).Hash -ne $expected) {
    throw 'The downloaded file differs from the release.'
}
```

Export the active layout and settings profile first. Close the app using **Exit** in the tray, then run the new MSI with the same Windows account. To remove the app, open **Settings → Apps → Installed apps** and choose **Desktop Guardian**.

## Project and credits

The [release checklist](docs/RELEASING.md) explains how to verify a build and update its Store listing. Screenshots use the built-in demo and the app icon comes from this project's [icon source](build/icon.ps1). The project does not specify a separate open-source license for its own code or artwork. Dependencies retain their [original licenses](THIRD-PARTY-NOTICES.txt).
