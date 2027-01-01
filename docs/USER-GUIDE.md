# Desktop Guardian user guide

[Overview](../README.md) · [Grid](#choose-your-grid) · [Zones](#choose-where-new-icons-go) · [Wallpaper](#color-waves) · [Review moves](#review-and-reverse-moves) · [Visibility](#hide-and-show-icons) · [Undo and redo](#undo-and-redo) · [Layouts](#create-a-second-profile) · [Settings profiles](#settings-profiles) · [Import and export](#export-and-import-a-layout) · [Quick actions](#quick-actions) · [Recovery](#recover-an-earlier-layout) · [Troubleshooting](#troubleshooting)

## Find a layout

Press **Ctrl+K** to find a page. On the monitor overview, choose **Edit** below either orientation to open its grid. The active badge identifies the orientation Windows is using. The waves in the small overview are illustrative. Use the background preview to check your wallpaper. To plan for a display you do not have connected, create a layout profile.

## Design a layout offline

1. Maximize the window or drag an edge. Select **Layout profiles** on the left. **Layouts** controls the live desktop. **Settings profiles** stores preferences.
2. Select **New profile** and give it a name. The selected display supplies the initial grid and icons. Choose **Portrait** or **Landscape** above the preview and select an aspect ratio. Each orientation keeps its own aspect ratio, grid and icon positions. The app creates an initial arrangement for both, even if you only ever use one.
3. Select a cell before changing the row or column count. Drag an icon or select the icon and then its destination. Drop it on another icon to swap their positions. Changes save locally without rearranging Windows.
4. Use the arrows to switch designs. After connecting the destination display, select it and choose **Apply to display**. The app saves both grids and uses the orientation reported by the display. This creates a separate live profile and retains the previous layout. The ratio sets the preview proportions. Windows supplies the physical resolution. The app preserves icon ownership on other displays. Windows uses a shared icon size.

![A portrait layout with its own grid](layout-profiles.png)

## First launch

Run the x64 MSI for your Windows account. Search for **Desktop Guardian** in Start and open it. If the app is already running, this opens its window.

The first launch uses Czech. Select **Settings** at the bottom of the sidebar and choose **English** in the first row. The change applies immediately. Reopen any desktop or tray menu that was already on screen to see its translated labels. Names you give your profiles stay as you entered them.

![Settings with English selected and controls for appearance, automatic restoration, new icons and startup](settings.png)

### Set up the desktop

1. Right-click a blank area of your desktop and open **View**.
2. Turn on **Show desktop icons** and turn off **Auto arrange icons**.
3. Open **Layouts** and check the preview. On first launch the app uses the matching saved layout from the previous release, or measures the current desktop if there is no match.

## Rotate or connect a display

A monitor card shows landscape on the left and portrait on the right. The dot marks the current orientation. Rotating one monitor selects its other grid and keeps the remaining displays in place. When upgrading, Desktop Guardian looks for an existing arrangement under the same profile name. If it finds none, it prepares the second grid from the first one. Changing the resolution, scaling or position of a monitor keeps the same arrangement. Windows treats a duplicated desktop as one workspace.

1. Select **Update layout** on the laptop to accept its current arrangement.
2. Connect the other display and choose **Extend** in Windows, or rotate a display. Wait for Explorer to finish rearranging the desktop. Connecting a display keeps the primary monitor’s grid, new icon zone and positions. A new secondary display starts empty. A returning one restores the icons assigned to it.
3. In **Desktop overview**, click either preview or select **Edit grid** for the current orientation. **1** is the primary screen. Each preview shows its own grid dimensions and icon count.
4. Drag icons between screens on the Windows desktop. Choose **Update layout** to mark the icons on both screens as sorted. This records the current orientation of each screen. The other orientation keeps its saved coordinates. New items take free cells. Use **New profile** to keep an alternative arrangement for this setup.
5. Disconnect and reconnect the second display. Edits on the primary travel with it. When a screen is disconnected, its shortcuts use available cells on the remaining desktop. When it returns, those shortcuts go back to that screen. History, Undo and Redo follow that setup, including after a restart.

![Two screens with a separate grid on the portrait display](displays.png)

In **Icons**, M1 and M2 identify the screen before the column and row. Windows uses one icon size across the desktop. The new icon zone uses the primary display. [Color waves](#give-each-display-its-own-background) work separately on each display. If the primary grid fills up, the next icon can use a free cell on the other display.

When upgrading with a second display connected, Desktop Guardian uses the matching single-screen layout to repair the primary once. The previous extended layout remains in History if the repair changed it. Windows shows each shortcut on one screen at a time.

## Choose your grid

Choose **Landscape** or **Portrait** above the grid. Drag an icon onto a free cell to move it or onto another icon to swap their positions. Select [**Enlarge grid**](grid-portrait.png) for a larger workspace and press Esc to return to the controls.

Click a cell on the **Grid** map or use the arrow keys. The highlighted cross marks the selected column and row. The line under the map shows the coordinates and the name of the icon at that spot.

| To change the spacing | In the grid editor |
| --- | --- |
| Make a gap between two groups | Select the last column of the first group and choose **+ Right**. Use **+ Left** to insert on the other side. |
| Make space above or below a group | Select a cell in the row and choose **+ Above** or **+ Below**. |
| Close a gap | Click a cell in the gap and choose **Remove** beside **Column** or **Row**. |
| Remove an occupied column or row | Select it and choose **Remove**. Its icons move to the nearest free cells after the gap closes. The other rows and columns retain their order. |

Switch back and forth while editing. Each orientation has its own **Undo** and **Redo** steps. Select **Apply grid** or **Save layout** to save both drafts together. If you only edited the inactive orientation, your Windows desktop stays in place. Use **Cancel** to discard the drafts. If too few cells would remain for the visible icons, the editor rejects the removal.

![An editable grid with orientation controls and independent rows and columns](grid.png)

Each icon occupies a cell on its own display. For example, an icon in the third column and second row keeps that address when you change resolution. Desktop Guardian recalculates the pixel coordinates within the available work area, taking account of the taskbar and display scaling.

- **Move an icon** by dragging it on the desktop. It snaps to the nearest free cell and keeps the **Moved** status until you accept it. An occupied cell stays with its current icon.
- **Adjust the icon size** in steps of four. Windows applies display scaling. If a smaller screen cannot fit your preferred size, Desktop Guardian temporarily reduces it where possible. If even the smallest size cannot fit, use fewer rows or columns.
- **Keep snapping active** by leaving Desktop Guardian running. It manages alignment for custom grids and can temporarily disable the separate Windows **Align icons to grid** setting to prevent conflicting positions. It restores that setting when you exit with no hidden icons or remove the app.

## Choose where new icons go

Open **Zone**. Switch orientations above the preview to edit each zone independently. Orange and red markers identify moved and new icons. Dots are free cells. The highlighted rectangle is the preferred area for new items in the active profile.

| Option | How it fills |
| --- | --- |
| **Top right** | Starts at the upper-right cell and grows in square rings, using a block of up to four columns and four rows first. |
| **Center** | Starts at the middle of the grid and works outward. Use this to keep the edges for your own groups. |
| **Custom area** | Click a starting cell and then the diagonally opposite corner. The yellow marker identifies the starting cell. Click the same cell twice to use a single point. |
| **Near Windows placement** | Uses the nearest free cell to the position Windows chose, keeping the top-left cell for last. |

![A custom area with a highlighted starting corner and a count of the free cells](zone.png)

Check the available space and choose **Save zone**. This changes where future shortcuts arrive. Existing icons keep their cells, including icons already inside the zone. **Undo** and **Redo** work for a saved zone.

Within the zone, new arrivals prefer cells that leave room for moved icons to return. They can still use a return cell if the rest of the zone is full. A one-cell zone keeps its priority.

**When a zone fills up**, the app uses the nearest available cells outside it and shows a notice. A full grid needs another row or column, or you can hide an icon to free a cell. Windows may briefly draw a new shortcut in the upper-left corner before Desktop Guardian detects it.

## Color waves

Open **Settings → Color waves** or **Zone → Wallpaper**. The preview starts with your current icons. Select **+1**, **+5** or **+12** to simulate arrivals in the chosen zone. **Current** returns to the real layout. Simulation leaves the counts, files and applied wallpaper unchanged.

![The wallpaper preview distinguishes three icon states and offers simulated arrivals](waves.png)

| Default color | State | How it changes |
| --- | --- | --- |
| Blue | **Sorted** | Drag a sorted icon to a different cell to mark it as moved. |
| Orange | **Moved** | The app remembers the new cell across restarts. The highlight stays until you accept it. |
| Red | **New** | A newly detected shortcut stays red until you drag it to another cell or accept it. |

Open **Icons → New** or **Icons → Moved** and choose **Mark sorted** next to one icon. **Mark all sorted** on the wallpaper page accepts both groups on the selected screen. **Layouts → Update layout** saves the whole arrangement and clears both groups. Changes in screen resolution alone do not mark icons as moved.

### Give each display its own background

1. Set Windows to **Extend** with **Win+P**. In **Settings → Color waves**, open the display menu above the color key. Display 1 is the primary screen.
2. Choose a screen and check **Current**. The preview uses its full dimensions and shows only icons present there. An empty screen has no highlights. Drag a shortcut to the other monitor and its highlight follows it.
3. Open **Colors and picture** and save the appearance for this display. Return to the display menu and repeat for the other screen. For example, keep waves on the laptop and choose a photo on the external display.
4. **Apply wallpaper** and **Restore wallpaper** work across all connected displays. The pictures, colors and saturation stay with each monitor when you rotate it or change the primary display. The icon layout still follows the particular setup and orientation.

![The portrait preview of a monitor in Color waves](display-waves.png)

### Choose colors and a picture

![Color controls with separate saturation values and an example of all three highlights](colors.png)

1. Select **Colors and picture**. The three spots in this simulation show sorted, moved and new icons from left to right.
2. Select a color swatch to open the Windows color picker. Adjust saturation with **−** and **+** in five percentage point steps. At 0% the tint is gray. **Reset colors** restores the three defaults.
3. Choose **Choose picture** to use a JPG, PNG or BMP up to 20 MB and 100 megapixels. The app crops from the center to fill the selected screen. It keeps a local copy so you can move the source file later. Choose **Use waves** to return to the generated background.
4. Choose **Save appearance**. If the wallpaper is active, it updates immediately. Otherwise select **Apply wallpaper** to enable it. Desktop Guardian records the original Windows wallpaper or slideshow first.

The wallpaper updates after changes to the layout or colors. Select **Restore wallpaper** to turn it off. A normal exit or a switch to protection only restores the original background. Reopening the full app reapplies the effect if it is still enabled. Windows may resume a slideshow at a different image. If you choose a new wallpaper in Windows while waves are active, Desktop Guardian turns waves off when it detects the change and leaves your new picture in place.

## Review and reverse moves

Press **Ctrl+F** in the app to search for an icon by its display name. Search ignores case and Czech accents. For example, typing `skola` finds `Škola`. Switch between **All**, **New**, **Moved** and **Hidden** to narrow the results. Press **Esc** or select **×** to clear the search.

Select **Moved** on the **Layouts** page when changes are waiting, or go to **Icons → Moved**. Each pair of numbers gives the column first and the row second. In the example below, Projects moved from column 10, row 3 to column 13, row 4.

![Projects with its starting cell, new cell and actions for putting back or accepting the move](moved.png)

| What you want to do | Action |
| --- | --- |
| Keep the change | Select **Mark sorted**. The new cell becomes the starting point for the next move. |
| Reverse one move | Choose **Put back**. This returns the icon to its first cell even after several drags or a restart. Other edits stay in place. |
| Reverse several moves | Clear the search and open **Moved**. With at least two moved icons, **Put back all** restores the group in one step, including swaps. |
| Reverse a return | Select **Undo**. **Redo** repeats it. |
| Accept the entire desktop | Choose **Layouts → Update layout**. This also accepts all new arrivals. |

If another icon occupies a return cell, the app leaves the arrangement unchanged. Move the blocking icon or return both moves together. If the starting row or column was deleted, undo that grid edit first. A layout from an older release may have moved icons with no recorded starting cell. In that case the row shows the current position without a **Put back** button.

Putting back a new arrival restores its **New** status. Dragging a previously sorted icon back to its saved cell clears its **Moved** status automatically. The starting cells travel with exported icon layouts.

## Hide and show icons

1. Open **Icons**. Use **Previous** and **Next** to browse the alphabetical list. The two numbers next to a visible item give its column and row.
2. Select **Hide** to free the cell. The file or shortcut stays in the Desktop folder with its original name and attributes.
3. Select **Hidden** to see only the hidden items in the active profile. Choose **Show** to return one to its previous cell. If that cell is occupied, the app uses the nearest free one. Add a row or column first if the grid is full.

![Icons with Calendar hidden and its Show button highlighted](icons.png)

The app places hidden icons outside the visible desktop. The files stay in the same folder and remain selectable in File Explorer. Hiding gives no privacy or access protection.

| App state | Desktop selection and visibility |
| --- | --- |
| Running, including with the window closed | Desktop **Ctrl+A** selects visible icons. The app also checks for hidden items in the desktop selection. |
| Tray → **Hidden icon protection only** | Keeps only the visibility and selection checks running. The tray icon stays available. Click it to resume the full app. |
| Tray → **Exit and stop Ctrl+A protection** | The icons stay off-screen, but Windows takes over selection. Explorer may reposition them after a refresh, a display change or a restart. |

> **Before moving or deleting a selection**, check the count. With the app fully stopped, **Ctrl+A** can include off-screen items. If Windows is busy or another app owns the shortcut, the selection check may take a moment. Keep protection running when using hidden icons.

To show a hidden item after exiting, reopen the app and use **Icons → Hidden → Show**. Removing the app restores the icons to the visible work area.

## Undo and redo

While the app window has focus, press **Ctrl+Z** to undo and **Ctrl+Y** to redo, or use the buttons at the bottom of the window.

- While editing a grid, step through the preview without touching the actual desktop.
- Once you apply the grid, a single **Undo** reverses the whole edit. You can also undo icon moves, visibility changes, profile changes and imports.
- The app remembers up to 50 layout changes across restarts. A new edit clears the redo list. Unapplied previews are temporary.
- Undo changes the arrangement only. Files and installed applications stay on your computer.

## Create a second profile

Suppose you have a work desktop and want a separate arrangement for presentations.

1. Select **Update layout** to save your current desktop to your work profile.
2. Select **New profile**, enter **Presentation**, and select **Create**. The new profile becomes active.
3. Adjust the presentation grid or drag icons to new cells. The app saves the changes in **Presentation**.
4. Choose your original profile under **Active profile** to restore the work layout, including its grid and icon size.

Each profile holds two sets of grid dimensions and icon positions per display. The primary display also keeps a placement zone per orientation. Visibility and sorting status follow the icons. New profiles inherit the current visibility choices. An item that is missing from the desktop cannot be recreated by restoring a layout.

## Export and import a layout

**Export** includes both orientations of every monitor in the active profile, preferred icon sizes, placement zones, saved cells, sorting status and hidden items in a JSON file. Select **Layouts → Export**, choose a folder and file name, and select **Save**. Store the file somewhere private because icon identifiers can include full local paths.

**Import** adds a profile. Choose **Layouts → Import**, select a JSON file exported by Desktop Guardian, and open it. Connect the same number of displays as in the export. A two-display export includes four grids. When importing a paired layout, Desktop Guardian matches the saved sides to the current orientations. The app selects the imported profile and gives it a unique name when needed. Your current profiles stay available. Language and appearance settings stay unchanged.

Desktop Guardian matches icons by their Windows identifiers. A different resolution is fine. If you have moved files to another computer, their identifiers may differ. The app rejects invalid files, duplicate cells and imports with no matching icons. It never uses an export to recreate files.

## Settings profiles

Use **Settings → Settings profiles** to reuse a setup with different icon layouts. Each profile saves the language, theme, auto-restore, start at sign-in, grid dimensions, icon size, new icon zone, wallpaper switch and the three colors, saturation levels and picture for each connected display. Profiles use screen order with the primary display first. If a profile lacks a separate appearance for a connected display, that display uses the profile’s primary style.

![Settings profile for a studio workspace with a summary of the saved options](profiles.png)

| Goal | Steps |
| --- | --- |
| Save your setup | Select **Save current as…**, enter a unique name and select **Create**. |
| Switch setups | Choose a profile in the list. Review the details and select **Apply profile**. Use **Undo** to reverse the switch and **Redo** to repeat it. |
| Update a saved profile | Change the settings, return to **Settings profiles**, select the saved name and confirm **Overwrite**. |
| Remove a profile | Select its name and confirm **Delete**. The current desktop stays as it is. |
| Export | Select a name or **Current settings**, choose **Export** and save the JSON file. |
| Import | Select **Import** and open a settings JSON file. Duplicate names get a number. Review the values, especially **Start at sign-in**, before selecting **Apply profile**. |

Applying a settings profile keeps the current layout selected and updates the primary grid, shared icon size and new icon zone. Other displays keep their own row and column counts. Icons that no longer fit their cells move to nearby free cells. The app rejects a grid that cannot accommodate your icons. Switching to another layout later uses that layout's saved grids and zone.

**Before sharing** a settings export, check the backgrounds for every display. All selected pictures travel inside the file with their original metadata, even if the wallpaper switch is off. The app asks for confirmation before exporting a picture. Settings files omit icon identifiers, hidden items and the original Windows slideshow. Use **Layouts → Export** separately to save icon positions and visibility.

## Quick actions

Left-click the blue owl near the clock to open the window. Right-click for the text menu. **Start at sign-in** shows a check mark when enabled. **Exit** stops the app for this session and leaves that check mark unchanged.

For the blue panel, right-click an empty area of the desktop and choose **Quick menu**. The header shows the active profile and the number of saved icons. Choose **Update layout** to save your current positions, or **Restore layout** to move icons back to the saved positions. To switch profiles or change settings, choose **Open app**.

<img src="quick.png" width="316" alt="Quick menu with the Default profile, Update layout, Restore layout, Open app and Exit">

Close the panel with **×**, **Esc**, **Alt+F4** or a click outside it. Protection continues in the background. If you have hidden icons, the panel also offers [Hidden icon protection only](#hide-and-show-icons). Select **Resume all features** to return to normal operation.

| Where | Action |
| --- | --- |
| Tray icon, left-click | Open or restore the main window. |
| Tray icon, right-click | Open the text menu with layout commands, sign-in, settings and exit. |
| Desktop → **Update layout** | Save current positions in the active profile. |
| Desktop → **Quick menu** | Show the panel with the profile name and icon count. |
| Desktop → **Open Desktop Guardian** | Show the main window. |

On Windows 11, the desktop commands use the classic context menu. Right-click an empty area and select **Show more options** if the commands are absent from the first menu.

Closing or minimizing the main window leaves the app running. Choose **Exit** in the Quick menu to stop it for this session.

### Start at sign-in

A new installation enables **Settings → Start at sign-in** for your Windows account. Upgrades keep your choice. After you sign in, look for the blue owl near the clock or under the tray overflow arrow. The main window stays closed. If the taskbar is still loading, Desktop Guardian retries the tray icon automatically. Clear the check mark to disable automatic startup until you enable it again. If Windows has disabled the app separately, enable **Desktop Guardian** in **Task Manager → Startup apps**.

## Configure protection

| Setting | Effect |
| --- | --- |
| **Auto-restore** | Corrects unexpected changes made by Windows. Deliberate drags still update your profile. Turning this off keeps snapping active. |
| **Zone** | Choose where new icons arrive. Placement remains active when auto-restore is off. |
| **Appearance** | **System** follows Windows by default. **Dark** uses a navy interface. **Blue** uses a pale blue background and **Light** uses a neutral background. Saved profiles retain their choices. |
| **Start at sign-in** | Starts the app in the system tray when you sign in. |

## Recover an earlier layout

Choose the profile you want to recover, then open **History**. Select the timestamp you want to restore. The selected positions become current and the layout you replaced moves into history. The app keeps up to 50 earlier snapshots across your profiles.

### Local data and upgrades

The app keeps its data in `%LOCALAPPDATA%\StrazcePlochy` for compatibility with the first release.

| File | Purpose |
| --- | --- |
| `desktop-guardian.json` | Saved profiles, history, language and appearance |
| `backgrounds/` | Local copies of selected and imported pictures used by profiles and undo history |
| `waves-original.json` | Wallpaper and slideshow recovery data while the experiment is active |
| `waves-<display>-<number>.bmp` | Generated files for each screen. Older versions used `waves-0.bmp` and `waves-1.bmp` |
| `resume-alignment` | Reminder to restore the previous Windows grid alignment |
| `state.redb` | Local recovery copy of the validated layout library, including saved display setups, preferences and undo history |
| `desktop-guardian.json.bak` | Previous copy of the JSON file, once available |
| `rozlozeni.xml` | Original version 1 library, read on migration and left unchanged |

To make a separate backup, exit from the tray and copy the data folder to a safe location. The files include desktop item paths, so keep them private.

A valid JSON library takes priority, including edits made by an older version. The first read and subsequent saves update the recovery database. If the file is missing or fails validation, Desktop Guardian tries the database before loading a legacy library. Images remain separate, so keep the entire data folder together.

If automatic recovery fails, exit the app and preserve the entire folder first. Rename the damaged file, copy the backup into the same folder as `desktop-guardian.json`, and reopen the app. Keep the original backup until you have checked your layouts.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| An icon lands in a neighboring cell | Check whether the target cell is already occupied. Drag to a free cell and release the mouse button. |
| A new shortcut appears away from the mouse pointer | Choose **Zone → Near Windows placement → Save zone** to use a nearby free cell. |
| The app reports that icons will not fit | Open **Grid** and reduce the icon size or the number of rows or columns. |
| Windows refuses the saved positions | Turn off **Auto arrange icons** and leave Desktop Guardian running to manage grid alignment. |
| The app reports no free space | Add rows or columns. If the grid still contains shortcuts you have removed, **Update layout** refreshes the list. |
| The tray icon is missing | Check the hidden icons near the clock, then open the app from Start. |

To uninstall, open **Windows Settings → Apps → Installed apps**, find **Desktop Guardian** and select **Uninstall**. The installer leaves your layout files in your user profile.
