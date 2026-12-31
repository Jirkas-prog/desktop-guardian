use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Cs,
    En,
}

// One row per message. The compiler requires both translations.
macro_rules! messages {
    ($($key:ident => $cs:literal, $en:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Text { $($key,)* }
        impl Language {
            pub fn get(self, key: Text) -> &'static str {
                match (self,key) {
                    $((Self::Cs, Text::$key) => $cs, (Self::En, Text::$key) => $en,)*
                }
            }
        }
        #[cfg(test)]
        #[test]
        fn all_labels_are_populated() {
            $(for s in [$cs, $en] {
                assert!(!s.trim().is_empty() && !s.contains('\0'), "{}", stringify!($key));
            })*
        }
    }
}

messages! {
    DisplayMismatch => "Připoj stejný počet monitorů jako v uloženém rozložení.", "Connect the same number of monitors as in the saved layout.";
    Landscape => "Na šířku", "Landscape";
    Portrait => "Na výšku", "Portrait";
    Monitor => "Monitor", "Display";
    PrimaryDisplay => "Hlavní", "Main";
    SetupHintShort => "Automatické přepínání", "Automatic switching";
    SetupHint => "Při otočení nebo připojení monitoru se rozložení přepne automaticky.", "Desktop Guardian switches layouts automatically when a display rotates or connects.";
    SetupChanged => "Sestava obrazovek se změnila. Zkontroluj aktivní rozložení.", "Display setup changed. Check the active layout.";
    PrimaryZone => "Nové ikony na hlavním monitoru", "New icons on the primary display";
    Title => "Strážce plochy", "Desktop Guardian";
    Templates => "Profily rozložení", "Layout profiles";
    PlanIntro => "Připravte rozložení i pro odpojený monitor.", "Design a layout even when the display is disconnected.";
    PlanHelp => "Použijí se obě rozložení podle natočení monitoru.", "Apply both layouts. The current orientation is selected automatically.";
    PlanName => "Nový profil rozložení", "New layout profile";
    PlanSeed => "Profil převezme ikony vybraného monitoru. Lze ho upravit i bez něj.", "Start with the selected display’s icons. Edit with the display disconnected.";
    PlanRatio => "Poměr stran", "Aspect ratio";
    PlanSave => "Profil uložený. Plocha zůstává beze změny.", "Profile saved. Your desktop is unchanged.";
    PlanApply => "Použít na monitoru", "Apply to display";
    PlanMismatch => "Pro použití připojte a vyberte monitor.", "Connect and select a display to apply this profile.";
    PlanDelete => "Odstranit tento profil rozložení? Plocha se nezmění.", "Delete this layout profile? The desktop will not change.";
    PlanCell => "Ikonu přetáhněte nebo vyberte cíl kliknutím.", "Drag an icon or click its destination.";
    PlanMove => "Přesunout", "Move icon";
    PlanApplied => "Rozložení je aktivní. Původní profil zůstal uložený.", "Layout applied. The previous profile is still saved.";
    Overview => "Přehled plochy", "Desktop overview";
    Settings => "Nastavení", "Settings";
    Undo => "Zpět", "Undo";
    Redo => "Dopředu", "Redo";
    Undone => "Poslední změna byla vrácena.", "Last change undone.";
    Redone => "Změna byla znovu použita.", "Change reapplied.";
    Nothing => "Žádné další změny.", "No further changes.";
    Limit => "Další změna rozměru není možná.", "Grid dimension limit reached.";
    GridPick => "Přetáhněte ikonu. Na obsazeném místě se ikony vymění.", "Drag an icon onto another to swap positions.";
    EmptyCell => "Volné políčko", "Empty cell";
    Column => "Sloupec", "Column";
    Row => "Řádek", "Row";
    LeftOf => "+ Vlevo", "+ Left";
    RightOf => "+ Vpravo", "+ Right";
    Above => "+ Nad", "+ Above";
    Below => "+ Pod", "+ Below";
    Remove => "Odebrat", "Remove";
    PreviewHint => "Obě rozložení se uloží společně. Zpět platí pro zvolenou orientaci.", "Both layouts save together. Undo affects the selected orientation.";
    Recheck => "Plocha se změnila. Otevřete mřížku znovu.", "The layout changed. Reopen the grid editor.";
    Visibility => "Ikony", "Icons";
    IconList => "Ikony na ploše", "Desktop icons";
    SearchIcons => "Hledat ikonu", "Find an icon";
    NoResults => "V této skupině nic neodpovídá hledanému názvu.", "No matching icons in this group.";
    PutBack => "Vrátit", "Put back";
    PutBackAll => "Vrátit vše", "Put back all";
    Returned => "Ikona je zpět na původním místě.", "Icon returned to its original cell.";
    ReturnedAll => "Přesunuté ikony jsou zpět na původních místech.", "Moved icons returned to their original cells.";
    NoOrigin => "Původní políčko není známé nebo bylo odebráno.", "The original cell is unknown or has been removed.";
    CellBusy => "Původní políčko je obsazené. Žádná ikona se nepřesunula.", "An original cell is occupied. No icons were moved.";
    MovedHint => "Šipka vede z původního políčka na nové. Čísla udávají sloupec a řádek.", "The arrow shows the move from one column and row to another.";
    SearchHint => "Ctrl+F vyhledá ikonu i bez diakritiky. Esc zruší hledání.", "Press Ctrl+F to find an icon. Esc clears the search.";
    OldPosition => "Původní poloha není dostupná", "Original position unavailable";
    LastChange => "Změněno", "Changed";
    All => "Všechny", "All";
    Hidden => "Skryté", "Hidden";
    HideIcon => "Skrýt", "Hide";
    ShowIcon => "Zobrazit", "Show";
    IconHidden => "Ikona je skrytá. Soubor zůstal na místě.", "Icon hidden. The file stays in its folder.";
    IconShown => "Ikona je opět na ploše.", "Icon restored to the desktop.";
    HiddenHint => "Ochrana Ctrl+A funguje, dokud běží Strážce nebo ochrana ikon.", "Keep the app or icon protection running to filter Ctrl+A.";
    OnlyGuard => "Jen ochrana skrytých ikon", "Hidden icon protection only";
    GuardMode => "Ochrana ikon", "Icons only";
    IconHint => "Skrytí platí pro tento profil a nemění soubory ve složce Plocha.", "Hiding affects this profile and leaves files in the Desktop folder.";
    NoHidden => "V tomto profilu nejsou skryté žádné ikony.", "This profile has no hidden icons.";
    Missing => "Nedostupná", "Unavailable";
    PreviousPage => "Předchozí", "Previous";
    NextPage => "Další", "Next";
    GridTitle => "Mřížka", "Grid";
    GridSetup => "Mřížka plochy", "Desktop grid";
    IconSize => "Velikost ikon", "Icon size";
    Apply => "Použít mřížku", "Apply grid";
    GridOk => "Mřížka je uložená v aktivním profilu.", "Grid saved to the active profile.";
    TooDense => "Ikony se nevejdou. Zmenšete ikony nebo počet polí.", "Icons do not fit. Reduce the icon size or grid dimensions.";
    SnapError => "Průzkumník nepovolil změnu mřížky nebo velikosti ikon.", "Explorer could not apply the grid or icon size.";
    AutoSize => "Ikony jsou dočasně menší, aby se vešly na plochu.", "Icons are temporarily smaller to fit this display.";
    GridHint => "Ikony z odebraného sloupce nebo řádku obsadí nejbližší volná místa.", "Icons in a removed row or column move to nearby free cells.";
    Import => "Importovat", "Import";
    Export => "Exportovat", "Export";
    Imported => "Importováno", "Imported";
    ImportOk => "Rozložení je v novém profilu.", "Layout added as a new profile.";
    ExportOk => "Rozložení bylo exportováno.", "Layout exported.";
    FileError => "Soubor se nepodařilo otevřít nebo uložit.", "Could not open or save the file.";
    ImportError => "Neplatný soubor rozložení Desktop Guardian.", "Invalid Desktop Guardian layout file.";
    NoMatch => "Žádná ikona ze souboru není na této ploše.", "None of the icons in this file are on this desktop.";
    LanguageLabel => "Jazyk", "Language";
    LanguageHelp => "Změna se projeví hned.", "Changes take effect immediately.";
    Appearance => "Vzhled", "Appearance";
    AppearanceHelp => "Vyberte barevný motiv aplikace.", "Choose a color theme for the app.";
    System => "Podle systému", "System";
    Blue => "Modrý", "Blue";
    Light => "Světlý", "Light";
    Dark => "Tmavý", "Dark";
    Protection => "Automatická obnova", "Auto-restore";
    ProtectionHelp => "Opraví změny poloh způsobené systémem.", "Undo unexpected changes made by Windows.";
    Zone => "Zóna", "Zone";
    ZoneTitle => "Nové ikony", "New icons";
    ZoneHelp => "Vlastní oblast vyznačte kliknutím na dva protilehlé rohy.", "Click two opposite corners to define a custom area.";
    ZoneEnd => "Teď klikněte na protilehlý roh oblasti.", "Now click the opposite corner of the area.";
    ZoneHint => "Nové ikony zaplní zónu a pak nejbližší volná místa kolem ní.", "New icons fill the zone first, then the nearest free cells.";
    RegionOk => "Oblast pro nové ikony je uložená.", "New icon placement saved.";
    Overflow => "Zóna je plná. Nová ikona je na volném místě vedle ní.", "Zone full. A new icon was placed outside the zone.";
    RightCorner => "Vpravo nahoře", "Top right";
    CenterZone => "Uprostřed", "Center";
    NearbyZone => "Podle Windows", "Near Windows placement";
    CustomZone => "Vlastní oblast", "Custom area";
    FirstCorner => "První roh určuje, odkud se oblast zaplňuje.", "The first corner is where new icons start.";
    ZoneFree => "Volná místa", "Free cells";
    ApplyZone => "Uložit zónu", "Save zone";
    Sorted => "Zařadit", "Mark sorted";
    SortedAll => "Zařadit všechny", "Mark all sorted";
    SortedOk => "Uloženo jako zařazené.", "Marked as sorted.";
    Background => "Pozadí", "Wallpaper";
    WaveTitle => "Barevné vlny", "Color waves";
    DisplayWaveHint => "Vzhled se ukládá pro každý monitor zvlášť. Zapnutí a vypnutí platí pro všechny.", "Customize each display separately. Apply and restore affect all displays.";
    Experimental => "Experiment", "Experimental";
    WaveHelp => "Vlny nebo obrázek se září podle stavu ikon.", "Waves or a picture with highlights for each icon state.";
    WaveHint => "Přesunuté ikony čekají na zařazení nebo uložení rozložení.", "Moved icons stay highlighted until you mark them sorted or save the layout.";
    WavePreview => "Náhled", "Preview";
    SortedLegend => "Zařazené", "Sorted";
    PendingLegend => "Nové", "New";
    MovedLegend => "Přesunuté", "Moved";
    ColorPage => "Barvy a obrázek", "Colors and picture";
    Saturation => "Sytost", "Saturation";
    Picture => "Obrázek", "Picture";
    ChoosePicture => "Vybrat obrázek", "Choose picture";
    UseWaves => "Použít vlny", "Use waves";
    ImageIssue => "Zvolte platný JPG, PNG nebo BMP do 20 MB a 100 Mpx.", "Choose a valid JPG, PNG or BMP up to 20 MB and 100 MP.";
    ShareImage => "Profil bude obsahovat všechny vybrané obrázky pozadí včetně metadat. Pokračovat?", "The profile will include all selected background pictures and their metadata. Continue?";
    ResetColors => "Výchozí barvy", "Reset colors";
    ApplyColors => "Uložit vzhled", "Save appearance";
    PaletteOk => "Vzhled pozadí je uložený.", "Wallpaper appearance saved.";
    PaletteHint => "Klikněte na barvu pro její změnu. Sytost upravíte tlačítky − a +.", "Select a color to change it. Adjust saturation with − and +.";
    ExportedSettings => "Profil nastavení byl exportován.", "Settings profile exported.";
    EmptyFilter => "Žádné ikony v této skupině.", "No icons in this group.";
    EnableWaves => "Nastavit pozadí", "Apply wallpaper";
    DisableWaves => "Vrátit původní pozadí", "Restore wallpaper";
    WavesOn => "Pozadí reaguje na stav ikon.", "Wallpaper now reflects icon status.";
    WavesOff => "Původní pozadí je zpět.", "Original wallpaper restored.";
    WallpaperIssue => "Změna pozadí se nezdařila. Zkontrolujte nastavení Windows.", "Could not change the wallpaper. Check Windows settings.";
    WallpaperChanged => "Pozadí bylo změněno ve Windows. Vlny jsou vypnuté.", "Windows wallpaper changed. Waves are now off.";
    Demo => "Simulace", "Simulation";
    LiveView => "Aktuálně", "Current";
    SampleHint => "Ukázkové ikony vidíte jen tady. Plocha se nezmění.", "Sample icons appear only here. Your desktop stays unchanged.";
    Unsorted => "Nové", "New";
    NoPending => "Žádné nové ikony.", "No new icons.";
    Presets => "Profily nastavení", "Settings profiles";
    CurrentSettings => "Aktuální nastavení", "Current settings";
    MySettings => "Moje nastavení", "My settings";
    SavePreset => "Uložit aktuální jako…", "Save current as…";
    NewPreset => "Nový profil nastavení", "New settings profile";
    PresetHelp => "Uloží nastavení aplikace a mřížky bez seznamu ikon.", "Save app and grid settings without the list of icons.";
    Contents => "Obsah profilu", "Profile details";
    ApplyPreset => "Použít profil", "Apply profile";
    ReplacePreset => "Přepsat", "Overwrite";
    RemovePreset => "Smazat", "Delete";
    ConfirmReplace => "Přepsat vybraný profil aktuálním nastavením?", "Overwrite the selected profile with current settings?";
    ConfirmRemove => "Smazat vybraný profil nastavení? Plocha zůstane beze změny.", "Delete the selected settings profile? This leaves the desktop unchanged.";
    PresetSaved => "Profil nastavení je uložený.", "Settings profile saved.";
    PresetApplied => "Nastavení profilu se použilo.", "Settings profile applied.";
    PresetRemoved => "Profil nastavení byl smazán.", "Settings profile deleted.";
    PresetImported => "Profil je načtený. Zkontrolujte jej a zvolte Použít profil.", "Profile imported. Review it and select Apply profile.";
    PresetHint => "Změny se projeví až po zvolení Použít profil.", "Settings take effect when you choose Apply profile.";
    BadPreset => "Neplatný profil nastavení. Rozložení ikon patří na kartu Rozložení.", "Invalid settings file. Import icon layouts on the Layouts tab.";
    FileImport => "Importovat profil nastavení", "Import settings profile";
    FileExport => "Exportovat profil nastavení", "Export settings profile";
    Startup => "Spouštět při přihlášení", "Start at sign-in";
    StartupHelp => "Aplikace se spustí skrytá u hodin.", "Start quietly in the system tray.";
    On => "Zapnuto", "On";
    Off => "Vypnuto", "Off";
    Protected => "Hlídání zapnuto", "Protected";
    Paused => "Obnova vypnutá", "Restore paused";
    Waiting => "Čekám na plochu", "Waiting for desktop";
    Blocked => "Nelze obnovit", "Restore unavailable";
    Preview => "Uložené rozložení", "Saved layout";
    ActiveProfile => "Aktivní profil", "Active profile";
    DefaultProfile => "Výchozí", "Default";
    SavedAt => "Uloženo", "Saved";
    NewProfile => "Nový profil", "New profile";
    ProfileName => "Název profilu", "Profile name";
    Create => "Vytvořit", "Create";
    Cancel => "Zrušit", "Cancel";
    Update => "Aktualizovat rozložení", "Update layout";
    Restore => "Obnovit rozložení", "Restore layout";
    History => "Historie", "History";
    NoHistory => "Zatím bez předchozích verzí", "No earlier versions yet";
    Empty => "Čekám na stabilní polohy ikon.", "Waiting for the icons to settle.";
    Open => "Otevřít Strážce plochy", "Open Desktop Guardian";
    ClosePanel => "Zavřít nabídku", "Close quick menu";
    OpenApp => "Otevřít aplikaci", "Open app";
    ResumeApp => "Obnovit všechny funkce", "Resume all features";
    NoLayout => "Bez uloženého profilu", "No saved profile";
    Quick => "Rychlá nabídka", "Quick menu";
    ExitAll => "Ukončit i ochranu Ctrl+A", "Exit and stop Ctrl+A protection";
    Exit => "Ukončit", "Exit";
    SaveOk => "Aktuální polohy ikon jsou uložené.", "The current icon positions have been saved.";
    RestoreOk => "Rozložení bylo obnoveno.", "Layout restored.";
    NewOk => "Nový profil je uložený a aktivní.", "New profile saved and selected.";
    BadName => "Zadejte jedinečný název profilu.", "Enter a unique profile name.";
    NoProfile => "Pro tuto obrazovku ještě není uložený profil.", "No profile has been saved for this display yet.";
    DesktopError => "Plocha není dostupná. Zkontrolujte, zda jsou zobrazené ikony.", "Desktop unavailable. Check that desktop icons are visible.";
    AutoArrange => "Na ploše vypněte Zobrazit → Automaticky uspořádat ikony.", "On the desktop, turn off View → Auto arrange icons.";
    NoSpace => "Málo políček. Přidejte sloupce nebo řádky.", "Too few cells. Add columns or rows.";
    MoveError => "Průzkumník nepřijal nové pozice. Zkontrolujte mřížku ikon.", "Explorer could not place the icons. Check the desktop grid.";
    Busy => "Uvolněte tlačítko myši a zkuste to znovu.", "Release the mouse button and try again.";
    ReadError => "Uložená data nelze načíst. Původní soubory zůstaly zachované.", "Could not read the saved layouts. The original files have been preserved.";
    WriteError => "Změnu se nepodařilo uložit. Zkontrolujte místo na disku.", "Could not save your changes. Check the available disk space.";
    RegistryError => "Systém Windows nepovolil změnu nastavení.", "Windows could not apply the setting.";
    Hint => "Přesunuté ikony uložíte tlačítkem Aktualizovat rozložení.", "Choose Update layout to save moved icons.";
    PausedHint => "Přichytávání k mřížce zůstává zapnuté.", "Grid snapping stays on while auto-restore is paused.";
    TrayHint => "Po zavření okna zůstane aplikace u hodin.", "Closing this window keeps the app in the system tray.";
    NewHint => "Nový profil uloží aktuální polohy ikon na ploše.", "The new profile will save the current positions of your icons.";
}

impl Language {
    pub fn icons(self, n: usize) -> String {
        let noun = match (self, n) {
            (Self::Cs, 1) => "ikona",
            (Self::Cs, 2..=4) => "ikony",
            (Self::Cs, _) => "ikon",
            (Self::En, 1) => "icon",
            (Self::En, _) => "icons",
        };
        format!("{n} {noun}")
    }
}

#[test]
fn icon_count_uses_local_forms() {
    assert_eq!(Language::Cs.icons(1), "1 ikona");
    assert_eq!(Language::Cs.icons(3), "3 ikony");
    assert_eq!(Language::Cs.icons(33), "33 ikon");
    assert_eq!(Language::En.icons(1), "1 icon");
    assert_eq!(Language::En.icons(0), "0 icons");
}
