param(
    [Parameter(Mandatory)][string]$Executable,
    [switch]$TestExchange,
    [switch]$Displays,
    [string]$Output = (Join-Path $PSScriptRoot '..\tmp\screens')
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class GuardianTest {
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls,string title);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hwnd,int cmd);
    [StructLayout(LayoutKind.Sequential)] struct GuiInfo {
        public int size, flags;
        public IntPtr active, focus, capture, menuOwner, moveSize, caret;
        public int left, top, right, bottom;
    }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref GuiInfo info);
    public static bool MenuOpen(IntPtr hwnd) {
        uint pid;
        var info = new GuiInfo { size = Marshal.SizeOf(typeof(GuiInfo)) };
        return GetGUIThreadInfo(GetWindowThreadProcessId(hwnd, out pid), ref info)
            && (info.flags & 4) != 0 && info.menuOwner == hwnd;
    }
    delegate bool Callback(IntPtr window,IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr window,Callback callback,IntPtr data);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr window,StringBuilder name,int len);
    [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr window);
    public static IntPtr Filename(IntPtr popup) {
        IntPtr found=IntPtr.Zero;
        EnumChildWindows(popup,delegate(IntPtr c,IntPtr data){
            if(!IsWindowVisible(c)) return true;
            StringBuilder cls=new StringBuilder(100);
            GetClassNameW(c,cls,100);
            if(cls.ToString()=="Edit"){
                if(GetDlgCtrlID(c)==1001 || GetDlgCtrlID(c)==1148 || GetDlgCtrlID(c)==1152){ found=c; return false; }
            }
            return true;
        },IntPtr.Zero);
        return found;
    }
    [DllImport("user32.dll")] public static extern IntPtr GetLastActivePopup(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpiContext);
    [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr window, int id);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr window,IntPtr dc,uint flags);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr window,out Box area);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window,int msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageW(IntPtr window,int msg,IntPtr w,StringBuilder l);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern int GetSystemMetricsForDpi(int index, uint dpi);
    [DllImport("user32.dll", EntryPoint="SendMessageW")] public static extern IntPtr GetIconMessage(IntPtr hwnd, int msg, IntPtr role, IntPtr dpi);
    [StructLayout(LayoutKind.Sequential)] public struct Box { public int x,y,width,height; }
}
'@
function Test-GuardianTray {
    $null=[GuardianTest]::ShowWindow($hwnd,0)
    if ([GuardianTest]::IsWindowVisible($hwnd)) {throw 'Expected hidden preview'}
    $null=[GuardianTest]::PostMessageW($hwnd,0x8001,1,0x202)
    for ($i=0; $i -lt 50 -and ![GuardianTest]::IsWindowVisible($hwnd); $i++) { Start-Sleep -Milliseconds 40 }
    if (![GuardianTest]::IsWindowVisible($hwnd) -or [GuardianTest]::MenuOpen($hwnd)) {throw 'Left click did not restore the window'}
    foreach ($click in 0x205,0x7b) {
        $null=[GuardianTest]::PostMessageW($hwnd,0x8001,1,$click)
        for ($i=0; $i -lt 50 -and ![GuardianTest]::MenuOpen($hwnd); $i++) { Start-Sleep -Milliseconds 40 }
        if (![GuardianTest]::MenuOpen($hwnd)) { throw "Tray menu did not open ($click)" }
        $null=[GuardianTest]::PostMessageW($hwnd,0x1f,0,0)
        for ($i=0; $i -lt 50 -and [GuardianTest]::MenuOpen($hwnd); $i++) { Start-Sleep -Milliseconds 40 }
        if ([GuardianTest]::MenuOpen($hwnd)) { throw "Tray menu did not close ($click)" }
    }
    "Left and right tray clicks passed."
}

function Get-GuardianControl([int]$Id) {
    for ($i=0;$i -lt 20;$i++) {
        $button=[GuardianTest]::GetDlgItem($hwnd,$Id)
        if ($button -ne [IntPtr]::Zero -and [GuardianTest]::IsWindowVisible($button)) {return $button}
        Start-Sleep -Milliseconds 80
    }
    Save-GuardianScreen 'missing-control'
    throw "Missing control $Id"
}
function Invoke-GuardianButton([int]$Id) {
    $button=Get-GuardianControl $Id
    if (![GuardianTest]::PostMessageW($button,0xf5,0,0)) {throw "Button $Id did not respond"}
    Start-Sleep -Milliseconds 240
}
function Get-GuardianDialog {
    for ($i=0;$i -lt 50;$i++) {
        $popup=[GuardianTest]::GetLastActivePopup($hwnd)
        if ($popup -ne $hwnd -and [GuardianTest]::IsWindowVisible($popup)) {break}
        Start-Sleep -Milliseconds 100
    }
    $ownerId=[uint32]0
    $null=[GuardianTest]::GetWindowThreadProcessId($popup,[ref]$ownerId)
    if ($ownerId -ne $test.Id -or $popup -eq $hwnd) {throw 'Expected the test file dialog'}
    Start-Sleep -Milliseconds 450
    return $popup
}
function Invoke-GuardianExchange([int]$Id,[string]$Path,[switch]$WithTestImage) {
    Invoke-GuardianButton $Id
    if ($WithTestImage) {
        $message=Get-GuardianDialog
        $yes=[GuardianTest]::GetDlgItem($message,6)
        if ($yes -eq [IntPtr]::Zero) {throw 'Expected picture export confirmation'}
        $null=[GuardianTest]::PostMessageW($yes,0xf5,0,0)
        Start-Sleep -Milliseconds 400
    }
    $popup=Get-GuardianDialog
    $ok=[GuardianTest]::GetDlgItem($popup,1)
    if ($ok -eq [IntPtr]::Zero) {throw 'Missing file dialog action'}
    $combo=[GuardianTest]::GetDlgItem($popup,1148)
    $edit=[GuardianTest]::Filename($popup)
    if($edit -eq [IntPtr]::Zero) { $edit=[GuardianTest]::GetDlgItem($popup,1152) }
    if($edit -eq [IntPtr]::Zero) {throw "Missing file name field in dialog $popup, combo $combo"}
    $null=[GuardianTest]::SendMessageW($edit,12,0,[Text.StringBuilder]::new($Path))
    $check=[Text.StringBuilder]::new(2048)
    $null=[GuardianTest]::SendMessageW($edit,13,2048,$check)
    if ($check.ToString() -cne $Path) {throw 'Could not set test path'}
    Start-Sleep -Milliseconds 150
    $null=[GuardianTest]::PostMessageW($ok,0xf5,0,0)
    for ($i=0;$i -lt 50;$i++) {
        if (![GuardianTest]::IsWindowVisible($popup)) {break}
        Start-Sleep -Milliseconds 100
    }
    if ([GuardianTest]::IsWindowVisible($popup)) {
        $null=[GuardianTest]::PostMessageW($popup,16,0,0)
        throw 'File dialog did not close'
    }
    Start-Sleep -Milliseconds 300
}
function Assert-GuardianLabel([int]$Id,[string]$Expected) {
    $text=[Text.StringBuilder]::new(200)
    $null=[GuardianTest]::SendMessageW((Get-GuardianControl $Id),13,200,$text)
    if ($text.ToString() -cne $Expected) {throw "Expected $Expected, got $text"}
}
function Save-GuardianScreen([string]$Name) {
    $rect=[GuardianTest+Box]::new()
    $null=[GuardianTest]::GetClientRect($hwnd,[ref]$rect)
    $bmp=[Drawing.Bitmap]::new($rect.width,$rect.height)
    $g=[Drawing.Graphics]::FromImage($bmp)
    $dc=$g.GetHdc()
    try { if (![GuardianTest]::PrintWindow($hwnd,$dc,3)) {throw 'Could not render the preview'} }
    finally { $g.ReleaseHdc($dc); $g.Dispose() }
    $bmp.Save((Join-Path $Output "$Name.png"),[Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}
function Test-GuardianQuick([string]$Language) {
    $main=$hwnd
    [uint32]$owner=0
    $mainThread=[GuardianTest]::GetWindowThreadProcessId($main,[ref]$owner)
    foreach ($action in 'Close','Escape','Deactivate','AltF4','Open') {
        $null=[GuardianTest]::PostMessageW($main,0x8002,2,0)
        for ($i=0;$i -lt 50;$i++) {
            Start-Sleep -Milliseconds 40
            $hwnd=[GuardianTest]::FindWindowW('DesktopGuardianQuickPreview',[NullString]::Value)
            if ([GuardianTest]::IsWindowVisible($hwnd)) {break}
        }
        [uint32]$owner=0
        $thread=[GuardianTest]::GetWindowThreadProcessId($hwnd,[ref]$owner)
        if ($owner -ne $test.Id -or $thread -eq $mainThread -or ![GuardianTest]::IsWindowVisible($hwnd)) {
            throw "Quick window did not appear on its own thread ($action)"
        }
        if ($Language -eq 'cs') {
            Assert-GuardianLabel 3 'Aktualizovat rozložení'
            Assert-GuardianLabel 14 'Obnovit rozložení'
            Assert-GuardianLabel 22 'Zavřít nabídku'
            Assert-GuardianLabel 1 'Otevřít aplikaci'
            Assert-GuardianLabel 4 'Ukončit'
        } else {
            Assert-GuardianLabel 3 'Update layout'
            Assert-GuardianLabel 14 'Restore layout'
            Assert-GuardianLabel 22 'Close quick menu'
            Assert-GuardianLabel 1 'Open app'
            Assert-GuardianLabel 4 'Exit'
        }
        switch ($action) {
            'Close' {Save-GuardianScreen "quick-$Language"; Invoke-GuardianButton 22}
            'Escape' {$null=[GuardianTest]::PostMessageW((Get-GuardianControl 3),0x100,27,0)}
            'Deactivate' {$null=[GuardianTest]::PostMessageW($hwnd,6,0,0)}
            'AltF4' {$null=[GuardianTest]::PostMessageW($hwnd,0x112,0xf060,0)}
            'Open' {Invoke-GuardianButton 1}
        }
        for ($i=0;$i -lt 30 -and [GuardianTest]::IsWindowVisible($hwnd);$i++) {Start-Sleep -Milliseconds 40}
        if ([GuardianTest]::IsWindowVisible($hwnd) -or ![GuardianTest]::IsWindowVisible($main)) {
            throw "Quick window did not dismiss cleanly ($action)"
        }
    }
    "Quick window in $Language passed."
}
$null=New-Item -ItemType Directory -Force -Path $Output
$context=[GuardianTest]::SetThreadDpiAwarenessContext(-4)
$mode = if ($Displays) {'--preview-displays'} else {'--preview'}
$test=Start-Process -FilePath $Executable -ArgumentList $mode -PassThru -WindowStyle Hidden
try {
    for ($i=0;$i -lt 50;$i++) {
        $test.Refresh()
        if ($test.HasExited) {throw "Preview exited early ($($test.ExitCode))"}
        $hwnd=$test.MainWindowHandle
        if ($hwnd -ne [IntPtr]::Zero) {break}
        Start-Sleep -Milliseconds 100
    }
    if ($hwnd -eq [IntPtr]::Zero) {throw 'No preview window'}
    Start-Sleep -Milliseconds 300
    $dpi=[GuardianTest]::GetDpiForWindow($hwnd)
    foreach ($role in 0,1) {
        $size=[GuardianTest]::GetSystemMetricsForDpi(@(49,11)[$role],$dpi)
        $handle=[GuardianTest]::GetIconMessage($hwnd,0x7f,$role,$dpi)
        if ($handle -eq [IntPtr]::Zero) {throw "Missing window icon for role $role"}
        $icon=[Drawing.Icon]::FromHandle($handle)
        try {
            if ($icon.Width -ne $size -or $icon.Height -ne $size) {throw "Expected $size px icon, got $($icon.Width)"}
            $frame=$icon.ToBitmap()
            try { $frame.Save((Join-Path $Output "icon-$size.png"),[Drawing.Imaging.ImageFormat]::Png) }
            finally { $frame.Dispose() }
        } finally { $icon.Dispose() }
        "Window icon $role verified at $size px ($dpi DPI)."
    }
    if ($Displays) {
        Assert-GuardianLabel 122 'Edit grid'
        Assert-GuardianLabel 123 'Edit grid'
        Save-GuardianScreen 'displays'
        foreach ($card in 122,123) {
            Invoke-GuardianButton $card
            Assert-GuardianLabel 118 'Landscape'
            Assert-GuardianLabel 119 'Portrait'
            Assert-GuardianLabel 43 'Apply grid'
            $inactive = if ($card -eq 122) {119} else {118}
            Invoke-GuardianButton $inactive
            Assert-GuardianLabel 43 'Save layout'
            Invoke-GuardianButton 131
            Assert-GuardianLabel 131 'Shrink grid'
            Invoke-GuardianButton 131
            Invoke-GuardianButton 22
        }
        Invoke-GuardianButton 11
        Invoke-GuardianButton 69
        Assert-GuardianLabel 112 'Display 2/2  ·  Portrait'
        Save-GuardianScreen 'display-waves'
        Invoke-GuardianButton 90
        Invoke-GuardianButton 96
        Save-GuardianScreen 'display-colors'
        Invoke-GuardianButton 103
        Assert-GuardianLabel 112 'Display 2/2  ·  Portrait'
        Invoke-GuardianButton 10
        Invoke-GuardianButton 40
        Invoke-GuardianButton 45
        Invoke-GuardianButton 43
        Assert-GuardianLabel 123 'Edit grid'
        Invoke-GuardianButton 52
        Invoke-GuardianButton 53
        Invoke-GuardianButton 11
        Invoke-GuardianButton 16
        Invoke-GuardianButton 10
        Assert-GuardianLabel 123 'Upravit'
        Save-GuardianScreen 'displays-cs'
        Invoke-GuardianButton 11
        Invoke-GuardianButton 69
        Assert-GuardianLabel 112 'Monitor 2/2  ·  Na výšku'
        Save-GuardianScreen 'display-waves-cs'
        Invoke-GuardianButton 112
        if (![GuardianTest]::MenuOpen($hwnd)) {throw 'Display menu did not open'}
        $null=[GuardianTest]::PostMessageW($hwnd,0x1f,0,0)
        Start-Sleep -Milliseconds 250
        $null=[GuardianTest]::PostMessageW($hwnd,0x10,0,0)
        if (!$test.WaitForExit(3000) -or $test.ExitCode -ne 0) {throw 'Display preview did not exit'}
        'Display preview passed in English and Czech.'
        return
    }
    Assert-GuardianLabel 11 'Nastavení'
    Save-GuardianScreen 'layouts-cs'
    Test-GuardianTray
    Test-GuardianQuick 'cs'
    Invoke-GuardianButton 11
    Save-GuardianScreen 'settings-cs'
    Invoke-GuardianButton 17
    Assert-GuardianLabel 11 'Settings'
    Assert-GuardianLabel 19 'On'
    Save-GuardianScreen 'settings'
    Test-GuardianTray
    Test-GuardianQuick 'en'
    Invoke-GuardianButton 19
    Assert-GuardianLabel 19 'Off'
    Invoke-GuardianButton 19
    Invoke-GuardianButton 10
    Assert-GuardianLabel 3 'Update layout'
    Save-GuardianScreen 'layouts'
    Invoke-GuardianButton 20
    Assert-GuardianLabel 65 'Top right'
    Invoke-GuardianButton 66
    Save-GuardianScreen 'center'
    $client = [GuardianTest+Box]::new()
    $null=[GuardianTest]::GetClientRect($hwnd,[ref]$client)
    foreach($point in @(@(430,180),@(355,270))){
        $cx=[int]($point[0]*$client.width/784)
        $cy=[int]($point[1]*$client.height/574)
        $null=[GuardianTest]::PostMessageW($hwnd,0x201,1,($cx+($cy -shl 16)))
        Start-Sleep -Milliseconds 140
    }
    Save-GuardianScreen 'zone'
    Invoke-GuardianButton 68
    Invoke-GuardianButton 52
    Invoke-GuardianButton 53
    Invoke-GuardianButton 11
    Invoke-GuardianButton 69
    Assert-GuardianLabel 70 'Apply wallpaper'
    Save-GuardianScreen 'waves'
    Invoke-GuardianButton 80
    Save-GuardianScreen 'simulation'
    Invoke-GuardianButton 78
    Invoke-GuardianButton 90
    Assert-GuardianLabel 92 '#FF8A15'
    Invoke-GuardianButton 96
    Save-GuardianScreen 'colors'
    if ($TestExchange) {
        Invoke-GuardianExchange 100 (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..\docs\guardian.png')).FullName
        Save-GuardianScreen 'picture'
        Invoke-GuardianButton 101
    }
    Invoke-GuardianButton 103
    Invoke-GuardianButton 11
    Invoke-GuardianButton 82
    Assert-GuardianLabel 83 'Current settings'
    Invoke-GuardianButton 84
    $null=[GuardianTest]::SendMessageW((Get-GuardianControl 24),12,0,[Text.StringBuilder]::new("Studio"))
    Invoke-GuardianButton 23
    Assert-GuardianLabel 83 'Studio'
    Save-GuardianScreen 'profiles'
    if ($TestExchange) {
        $profileFile=Join-Path (Get-Item -LiteralPath $Output).FullName ("profile-"+[Guid]::NewGuid().ToString('N')+'.json')
        Invoke-GuardianExchange 87 $profileFile
        $saved=Get-Content -LiteralPath $profileFile -Raw -Encoding utf8 | ConvertFrom-Json
        if ($saved.desktop_guardian_settings -ne 1 -or $saved.profile.settings.style.colors[1].saturation -ne 95 -or $saved.profile.settings.language -ne 'en') {throw 'Exported settings differ'}
        Invoke-GuardianButton 11
        Invoke-GuardianButton 19
        Assert-GuardianLabel 19 'Off'
        Invoke-GuardianButton 82
        Invoke-GuardianExchange 86 $profileFile
        Assert-GuardianLabel 83 'Studio (2)'
        Invoke-GuardianButton 85
        Invoke-GuardianButton 11
        Assert-GuardianLabel 19 'On'
        Invoke-GuardianButton 52
        Assert-GuardianLabel 19 'Off'
        Invoke-GuardianButton 53
        Assert-GuardianLabel 19 'On'
        Remove-Item -LiteralPath $profileFile
        'Settings profile, file exchange, apply and undo passed.'
    }
    if ($TestExchange) {
        Invoke-GuardianButton 11
        Invoke-GuardianButton 69
        Invoke-GuardianButton 90
        Invoke-GuardianButton 92
        $dialog=Get-GuardianDialog
        foreach ($field in 706,707,708) {
            $number=[GuardianTest]::GetDlgItem($dialog,$field)
            if ($number -eq [IntPtr]::Zero) {throw "Missing RGB field $field"}
            $null=[GuardianTest]::SendMessageW($number,12,0,[Text.StringBuilder]::new('68'))
        }
        $null=[GuardianTest]::PostMessageW([GuardianTest]::GetDlgItem($dialog,1),0xf5,0,0)
        Start-Sleep -Milliseconds 500
        Assert-GuardianLabel 92 '#444444'
        $samplePhoto=(Get-Item -LiteralPath (Join-Path $PSScriptRoot '..\docs\guardian.png')).FullName
        Invoke-GuardianExchange 100 $samplePhoto
        Invoke-GuardianButton 103
        Invoke-GuardianButton 11
        Invoke-GuardianButton 82
        $imageFile=Join-Path (Get-Item -LiteralPath $Output).FullName ("picture-"+[Guid]::NewGuid().ToString('N')+'.json')
        Invoke-GuardianExchange 87 $imageFile -WithTestImage
        $photo=Get-Content -LiteralPath $imageFile -Raw | ConvertFrom-Json
        if($photo.image_base64 -cne [Convert]::ToBase64String([IO.File]::ReadAllBytes($samplePhoto))) {throw 'Picture in profile differs'}
        Invoke-GuardianButton 52
        Invoke-GuardianExchange 86 $imageFile
        Invoke-GuardianButton 85
        Invoke-GuardianButton 11
        Invoke-GuardianButton 69
        Invoke-GuardianButton 90
        Assert-GuardianLabel 92 '#444444'
        Invoke-GuardianButton 22
        Invoke-GuardianButton 52
        Remove-Item -LiteralPath $imageFile
        'Color picker, embedded image confirmation, photo export, import and undo passed.'
    }
    Invoke-GuardianButton 11
    Invoke-GuardianButton 69
    Invoke-GuardianButton 70
    Assert-GuardianLabel 70 'Restore wallpaper'
    Invoke-GuardianButton 70
    Invoke-GuardianButton 71
    Invoke-GuardianButton 52
    Invoke-GuardianButton 10
    Assert-GuardianLabel 41 'Import'
    Assert-GuardianLabel 42 'Export'
    Invoke-GuardianButton 104
    Assert-GuardianLabel 77 'New (3)'
    Assert-GuardianLabel 104 'Moved (1)'
    Assert-GuardianLabel 105 'Put back'
    Save-GuardianScreen 'moved'
    Invoke-GuardianButton 105
    Assert-GuardianLabel 104 'Moved (0)'
    Invoke-GuardianButton 52
    Assert-GuardianLabel 104 'Moved (1)'
    Invoke-GuardianButton 53
    Assert-GuardianLabel 104 'Moved (0)'
    Invoke-GuardianButton 52
    Assert-GuardianLabel 72 'Mark sorted'
    Invoke-GuardianButton 72
    Assert-GuardianLabel 104 'Moved (0)'
    Invoke-GuardianButton 52
    Invoke-GuardianButton 77
    Assert-GuardianLabel 72 'Mark sorted'
    Invoke-GuardianButton 55
    Assert-GuardianLabel 60 'Hide'
    Invoke-GuardianButton 60
    Assert-GuardianLabel 60 'Show'
    Invoke-GuardianButton 52
    Assert-GuardianLabel 60 'Hide'
    Invoke-GuardianButton 53
    Assert-GuardianLabel 60 'Show'
    Save-GuardianScreen 'icons'
    $search=Get-GuardianControl 25
    $null=[GuardianTest]::SendMessageW($search,12,0,[Text.StringBuilder]::new('CÁMĚRA'))
    Start-Sleep -Milliseconds 250
    Assert-GuardianLabel 60 'Hide'
    if ([GuardianTest]::IsWindowVisible([GuardianTest]::GetDlgItem($hwnd,61))) {throw 'Expected one search match'}
    Save-GuardianScreen 'search'
    Invoke-GuardianButton 56
    if ([GuardianTest]::IsWindowVisible([GuardianTest]::GetDlgItem($hwnd,60))) {throw 'Search ignored hidden filter'}
    Invoke-GuardianButton 111
    Assert-GuardianLabel 25 ''
    'Search, filters, selective move reversal and undo passed.'
    Assert-GuardianLabel 60 'Show'
    Invoke-GuardianButton 60
    Invoke-GuardianButton 55
    Assert-GuardianLabel 60 'Hide'
    Invoke-GuardianButton 58
    Invoke-GuardianButton 57
    Invoke-GuardianButton 40
    Assert-GuardianLabel 43 'Apply grid'
    $client = [GuardianTest+Box]::new()
    $null=[GuardianTest]::GetClientRect($hwnd,[ref]$client)
    # Select a central cell inside the aspect-fitted grid at any scale.
    $cx=[int](0.35*$client.width)
    $cy=[int](0.48*$client.height)
    $null=[GuardianTest]::PostMessageW($hwnd,0x201,1,($cx+($cy -shl 16)))
    $null=[GuardianTest]::PostMessageW($hwnd,0x202,0,($cx+($cy -shl 16)))
    Start-Sleep -Milliseconds 100
    Invoke-GuardianButton 50
    Invoke-GuardianButton 52
    Invoke-GuardianButton 53
    Invoke-GuardianButton 52
    Invoke-GuardianButton 44
    Invoke-GuardianButton 47
    Invoke-GuardianButton 48
    Save-GuardianScreen 'grid'
    Invoke-GuardianButton 43
    Assert-GuardianLabel 12 'Default'
    Invoke-GuardianButton 52
    Invoke-GuardianButton 53
    if ($TestExchange) {
        $exchange=Join-Path (Get-Item -LiteralPath $Output).FullName ("sample-"+[Guid]::NewGuid().ToString('N')+'.json')
        Invoke-GuardianExchange 42 $exchange
        $saved=Get-Content -LiteralPath $exchange -Raw -Encoding utf8 | ConvertFrom-Json
        if ($saved.layout.grid.region.Custom.start[0] -ne 17 -or $saved.layout.grid.region.Custom.end[0] -ne 13) {throw 'Exported zone differs'}
        if ($saved.layout.grid.columns -ne 18 -or $saved.layout.grid.rows -ne 9 -or $saved.layout.grid.size -ne 44) {throw 'Exported grid differs'}
        Invoke-GuardianExchange 41 $exchange
        Assert-GuardianLabel 12 'Imported'
        if ($null -eq $saved.layout.origins.'12-3'.cell) {throw 'Export lost the start of the move'}
        Invoke-GuardianButton 104
        Assert-GuardianLabel 105 'Put back'
        Invoke-GuardianButton 105
        Assert-GuardianLabel 104 'Moved (0)'
        Invoke-GuardianButton 52
        Invoke-GuardianButton 10
        # Simulate two moved shortcuts whose destinations are each other's origins.
        $saved.layout.name='Swap'
        $saved.layout.moved=@('0-0','0-1')
        $saved.layout.origins=@{'0-0'=@{cell=$saved.layout.icons.'0-1';was_new=$false};'0-1'=@{cell=$saved.layout.icons.'0-0';was_new=$false}}
        $saved|ConvertTo-Json -Depth 15|Set-Content -LiteralPath $exchange -Encoding utf8NoBOM
        Invoke-GuardianExchange 41 $exchange
        Assert-GuardianLabel 12 'Swap'
        Invoke-GuardianButton 11
        Invoke-GuardianButton 16
        Invoke-GuardianButton 10
        Invoke-GuardianButton 104
        Assert-GuardianLabel 110 'Vrátit vše'
        Assert-GuardianLabel 105 'Vrátit'
        Save-GuardianScreen 'moved-cs'
        Invoke-GuardianButton 105
        Assert-GuardianLabel 104 'Přesunuté (2)'
        Invoke-GuardianButton 110
        Assert-GuardianLabel 104 'Přesunuté (0)'
        Invoke-GuardianButton 52
        Assert-GuardianLabel 104 'Přesunuté (2)'
        Invoke-GuardianButton 11
        Invoke-GuardianButton 17
        Invoke-GuardianButton 10
        Remove-Item -LiteralPath $exchange
        'Export and import through native file dialogs passed.'
    }
    # The New profile command now lives in the active profile menu.
    $null=[GuardianTest]::PostMessageW($hwnd,0x8002,13,0)
    Assert-GuardianLabel 23 'Create'
    $null=[GuardianTest]::SendMessageW((Get-GuardianControl 24),12,0,[Text.StringBuilder]::new("Studio"))
    Invoke-GuardianButton 23
    Assert-GuardianLabel 12 'Studio'
    Invoke-GuardianButton 11
    Invoke-GuardianButton 16
    Invoke-GuardianButton 54
    Save-GuardianScreen 'icons-cs'
    Invoke-GuardianButton 11
    Invoke-GuardianButton 69
    Save-GuardianScreen 'waves-cs'
    Invoke-GuardianButton 90
    Assert-GuardianLabel 103 'Uložit vzhled'
    Save-GuardianScreen 'colors-cs'
    Invoke-GuardianButton 22
    Invoke-GuardianButton 20
    Save-GuardianScreen 'zone-cs'
    Invoke-GuardianButton 40
    Assert-GuardianLabel 43 'Použít mřížku'
    Save-GuardianScreen 'grid-cs'
    Assert-GuardianLabel 11 'Nastavení'
    Invoke-GuardianButton 10
    Assert-GuardianLabel 12 'Studio'
    Assert-GuardianLabel 3 'Aktualizovat rozložení'
    Invoke-GuardianButton 12
    $null=[GuardianTest]::PostMessageW($hwnd,0x10,0,0)
    if (!$test.WaitForExit(3000) -or $test.ExitCode -ne 0) {throw 'Closing with the profile list open failed'}
    'Preview closed while the profile list was open.'
    'Preview passed. Languages, zone edits, wallpaper preview, grid edits, icon visibility, undo, redo, protection and profile creation passed.'
}
finally {
    if (!$test.HasExited -and $hwnd -ne [IntPtr]::Zero) { $null=[GuardianTest]::PostMessageW($hwnd,0x8002,4,0) }
    if (!$test.WaitForExit(3000)) { $test.Kill() }
    $null=[GuardianTest]::SetThreadDpiAwarenessContext($context)
}
