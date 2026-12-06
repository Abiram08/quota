# End-to-end check of the INSTALLED app, before a release.
# Real mouse and keyboard input for the tray, click-away and Esc; UI
# Automation (what screen readers use) for every screen; then the config file,
# the registry, a notification, and uninstall + reinstall. Uses a scratch profile, so your settings stay as
# they are. Your own Quota is stopped during the run and started again after.
#   powershell -File scripts\test-app.ps1 [-Installer target\installer\quota-setup-x64.exe]
param([string]$Installer = "$PSScriptRoot\..\target\installer\quota-setup-x64.exe")
$ErrorActionPreference = 'Stop'
$app = "$env:LOCALAPPDATA\Programs\Quota"
$exe = "$app\quota-tray.exe"
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$script:fails = 0

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class U {
  public delegate bool P(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(P p, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowLongPtr(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [StructLayout(LayoutKind.Sequential)] public struct NII { public uint cbSize; public IntPtr hWnd; public uint uID; public Guid guidItem; }
  [DllImport("shell32.dll")] public static extern int Shell_NotifyIconGetRect(ref NII id, out R r);
}
"@
[void][U]::SetProcessDPIAware()

function Check($name, $ok, $detail = '') {
    if ($ok) { "  PASS  $name $detail" } else { "  FAIL  $name $detail"; $script:fails++ }
}
# The popup's controls, as Windows UI Automation sees them.
function Ui-All {
    $w = Window; if (-not $w) { return @() }
    $e = [Windows.Automation.AutomationElement]::FromHandle($w)
    @($e.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition))
}
function Ui-Names { Ui-All | ForEach-Object { $_.Current.Name } }
function Ui-Find($like) { Ui-All | Where-Object { $_.Current.Name -like $like } | Select-Object -First 1 }
function Press($like) {
    # The control's own default action, as a screen reader would press it.
    # A label can share its button's name, so take the first that can be pressed.
    foreach ($e in (Ui-All | Where-Object { $_.Current.Name -like $like })) {
        foreach ($pat in [Windows.Automation.InvokePattern]::Pattern, [Windows.Automation.TogglePattern]::Pattern, [Windows.Automation.SelectionItemPattern]::Pattern) {
            $o = $null
            if ($e.TryGetCurrentPattern($pat, [ref]$o)) {
                if ($o -is [Windows.Automation.InvokePattern]) { $o.Invoke() } elseif ($o -is [Windows.Automation.TogglePattern]) { $o.Toggle() } else { $o.Select() }
                Start-Sleep -Milliseconds 500
                return $true
            }
        }
    }
    $false
}
function Rows { @(Ui-All | Where-Object { $_.Current.Name -match '(Click to show every limit|Open; click to close)\.$' }).Count }
function Config { Get-Content "$env:QUOTA_CONFIG_DIR\config.toml" -Raw }
function Window {
    $proc = Get-Process quota-tray -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $proc) { return $null }
    $script:found = $null
    [void][U]::EnumWindows({ param($h, $l)
        $id = 0; [void][U]::GetWindowThreadProcessId($h, [ref]$id)
        $s = New-Object Text.StringBuilder 64; [void][U]::GetWindowText($h, $s, 64)
        $c = New-Object Text.StringBuilder 64; [void][U]::GetClassName($h, $c, 64)
        # The popup only; the hidden tray window has the same title.
        if ($id -eq $proc.Id -and $s.ToString() -eq 'Quota' -and $c.ToString() -eq 'Window Class') { $script:found = $h }
        return $true }, [IntPtr]::Zero)
    $script:found
}
function Visible { $w = Window; $w -and [U]::IsWindowVisible($w) }
function At-Tray($r) {
    # Next to the notification area: on the taskbar's edge, over the icon
    # when Windows reports one, else in the right-hand corner. Never mid-screen.
    $wa = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $i = Tray-Icon
    $x = if ($i) { ($i.L + $i.Rt) / 2 -ge $r.L -and ($i.L + $i.Rt) / 2 -le $r.Rt } else { ($wa.Right - $r.Rt) -lt 120 }
    # Fully on screen, and within reach of the taskbar edge.
    $x -and $r.T -ge $wa.Top -and $r.B -le $wa.Bottom -and ($wa.Bottom - $r.B) -lt 120
}
# One standard width on every page (Theme.popup-width, 380), at the window's
# own display scale; only the height follows the content.
function Std-Width { $w = Window; $r = Rect; $want = [math]::Round(380 * [U]::GetDpiForWindow($w) / 96); [pscustomobject]@{ Ok = [math]::Abs(($r.Rt - $r.L) - $want) -le 1; Got = $r.Rt - $r.L; Want = $want } }
function Rect { $r = New-Object U+R; [void][U]::GetWindowRect((Window), [ref]$r); $r }
function Mouse-Click($x, $y) { [void][U]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 120; [U]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [U]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero) }
function Wait-For($block, $secs = 6) { $end = (Get-Date).AddSeconds($secs); while ((Get-Date) -lt $end) { if (& $block) { return $true }; Start-Sleep -Milliseconds 250 }; $false }
function Tray-Icon {
    # Windows' own answer for where the icon is: the tray library's hidden
    # window and its icon id. Returns $null while the icon is hidden behind ^.
    $proc = Get-Process quota-tray -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $proc) { return $null }
    $script:trayWnd = [IntPtr]::Zero
    [void][U]::EnumWindows({ param($h, $l)
        $id = 0; [void][U]::GetWindowThreadProcessId($h, [ref]$id)
        $c = New-Object Text.StringBuilder 64; [void][U]::GetClassName($h, $c, 64)
        if ($id -eq $proc.Id -and $c.ToString() -eq 'quota_tray') { $script:trayWnd = $h }
        return $true }, [IntPtr]::Zero)
    foreach ($uid in 1) {
        $n = New-Object U+NII; $n.cbSize = [Runtime.InteropServices.Marshal]::SizeOf($n); $n.hWnd = $script:trayWnd; $n.uID = $uid
        $r = New-Object U+R
        if ([U]::Shell_NotifyIconGetRect([ref]$n, [ref]$r) -eq 0 -and $r.Rt -gt $r.L) { return $r }
    }
    $null
}
function Click-Tray {
    # An auto-hidden taskbar sits below the screen: point at the bottom edge,
    # let it slide up, then ask Windows where the icon is now.
    $bottom = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Bottom - 1
    $i = Tray-Icon; if (-not $i) { return $false }
    [void][U]::SetCursorPos([int](($i.L + $i.Rt) / 2), $bottom); Start-Sleep -Milliseconds 900
    $i = Tray-Icon; if (-not $i) { return $false }
    Mouse-Click ([int](($i.L + $i.Rt) / 2)) ([int](($i.T + $i.B) / 2))
    # A hidden icon reports the ^ button. That click opened the panel of
    # hidden icons; the icon now has its own place there.
    Start-Sleep -Milliseconds 900
    $j = Tray-Icon
    if ($j -and ($j.L -ne $i.L -or $j.T -ne $i.T)) {
        Mouse-Click ([int](($j.L + $j.Rt) / 2)) ([int](($j.T + $j.B) / 2))
    }
    $true
}
function Promote-Icon {
    # The same switch as Settings > Personalization > Taskbar > Other system tray icons.
    Get-ChildItem 'HKCU:\Control Panel\NotifyIconSettings' -ErrorAction SilentlyContinue |
        Where-Object { (Get-ItemProperty $_.PSPath).ExecutablePath -eq $exe } |
        ForEach-Object { Set-ItemProperty $_.PSPath IsPromoted 1 -Type DWord }
}
function Stop-App {
    Get-Process quota-tray -ErrorAction SilentlyContinue | Stop-Process -Force
    [void](Wait-For { -not (Get-Process quota-tray -ErrorAction SilentlyContinue) } 10)
}
function Start-App($cfg, $data, $arg) {
    Stop-App; Start-Sleep 1
    $env:QUOTA_CONFIG_DIR = $cfg; $env:QUOTA_DATA_DIR = $data
    if ($arg) { Start-Process $exe -ArgumentList $arg } else { Start-Process $exe }
    [void](Wait-For { Tray-Icon -or (Window) } 10)
    Start-Sleep 2
}

$t = Join-Path $env:TEMP "quota-e2e-$(Get-Random)"
$userAutostart = (Get-ItemProperty $runKey -ErrorAction SilentlyContinue).quota

"== install"
$p = Start-Process $Installer -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/TASKS=desktopicon' -Wait -PassThru
Check 'installer exits 0' ($p.ExitCode -eq 0)
Check 'app and icon installed' ((Test-Path $exe) -and (Test-Path "$app\quota.ico"))
Check 'old command-line tool removed' (-not (Test-Path "$app\quota.exe"))
Check 'Start menu and desktop shortcuts' ((Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Quota.lnk") -and (Test-Path (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Quota.lnk')))

"== first run (empty profile)"
New-Item -ItemType Directory -Force "$t\new\cfg", "$t\new\data" | Out-Null
Stop-App; Start-Sleep 1
$env:QUOTA_CONFIG_DIR = "$t\new\cfg"; $env:QUOTA_DATA_DIR = "$t\new\data"
Start-Process $exe
$shownFirst = Wait-For { Visible } 8
Start-Sleep 1
# A flyout closes when another window takes the focus; reopen it the way
# the Start menu shortcut does, which still shows the welcome.
if (-not (Visible)) { Start-Process $exe -ArgumentList '--open'; [void](Wait-For { Visible } 5); Start-Sleep 1 }
Check 'opens by itself on the welcome' ($shownFirst -and (Ui-Find 'Get started')) "(visible=$shownFirst)"
$fr = Rect; $wa = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
Check 'first run opens at the tray, not mid-screen' (At-Tray $fr) "(right gap $($wa.Right - $fr.Rt), bottom gap $($wa.Bottom - $fr.B) px)"
$sw0 = Std-Width; Check 'welcome has the standard width' $sw0.Ok "($($sw0.Got) px, want $($sw0.Want))"
[void](Press 'Get started')
Check 'Get started opens Add account' (Wait-For { [bool](Ui-Find 'Nothing is connected yet.') } 5)
Check 'nothing is connected before Connect' ((Config) -match 'enabled_providers = \[\]')
$listed = @(Ui-All | Where-Object { $_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button' -and $_.Current.Name -match ', (Connected|Ready to connect|Not signed in|Not available|Older data|Not checked yet|Sign-in expired)' }).Count
Check '13 providers listed' ($listed -eq 13) "($listed)"
$betas = @(Ui-Names | Where-Object { $_ -eq 'Beta' }).Count
Check 'unverified providers say Beta' ($betas -eq 9) "($betas)"
Stop-App

"== tray flyout, click-away, Esc (real input)"
New-Item -ItemType Directory -Force "$t\cfg", "$t\data" | Out-Null
# A returning user: the welcome and Add account were seen before.
New-Item -ItemType File "$t\data\intro.seen", "$t\data\connect.seen" | Out-Null
Set-Content "$t\cfg\config.toml" "enabled_providers = [`"claude`", `"codex`", `"openrouter`"]`n`n[notifications]`nenabled = true`nsession_percent_left = 100`nweekly_percent_left = 100`nmonthly_percent_left = 100`nthresholds_percent_left = [100]`n"
$t0 = Get-Date
Start-App "$t\cfg" "$t\data"
Check 'starts hidden (as at sign-in)' (-not (Visible))
$icon = $null
if (-not (Wait-For { $script:icon = Tray-Icon; $script:icon } 5)) {
    "  info  the icon is hidden behind ^ (Windows' default for a new icon); showing it on the taskbar"
    Promote-Icon; [void](Wait-For { $script:icon = Tray-Icon; $script:icon } 10)
}
Check 'tray icon on the taskbar' ($null -ne $icon)
if ($icon) {
    $r = @{ X = $icon.L; Y = $icon.T; Width = $icon.Rt - $icon.L; Height = $icon.B - $icon.T }
    $sw = [Diagnostics.Stopwatch]::StartNew()
    [void](Click-Tray)
    $shown = Wait-For { Visible } 5
    Check 'left click opens the popup' $shown "($($sw.ElapsedMilliseconds) ms)"
    Start-Sleep 1  # settled and focused, as a person would be
    Mouse-Click 40 40; Check 'clicking elsewhere closes it' (Wait-For { -not (Visible) } 3)
    [void](Click-Tray); [void](Wait-For { Visible } 5); Start-Sleep 1  # placed and settled
    $before = Rect; $wa = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $sw1 = Std-Width; Check 'home has the standard width' $sw1.Ok "($($sw1.Got) px, want $($sw1.Want))"
    Check 'opens at the tray icon' (At-Tray $before) "(right gap $($wa.Right - $before.Rt), bottom gap $($wa.Bottom - $before.B) px)"
    $ex = [U]::GetWindowLongPtr((Window), -20).ToInt64()
    Check 'a flyout: no taskbar button or Alt+Tab entry' (($ex -band 0x40000) -eq 0 -and [U]::GetWindow((Window), 4) -ne [IntPtr]::Zero) ("(exstyle 0x{0:X})" -f $ex)
    # A flyout stays at the tray: pressing and pulling the top edge does not move it.
    $scale = [U]::GetDpiForWindow((Window)) / 96
    $hx = $before.L + [int](150 * $scale); $hy = $before.T + [int](6 * $scale)
    [void][U]::SetCursorPos($hx, $hy); Start-Sleep -Milliseconds 150; [U]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); Start-Sleep -Milliseconds 300
    foreach ($i in 1..10) { [void][U]::SetCursorPos($hx - 20 * $i, $hy - 10 * $i); Start-Sleep -Milliseconds 30 }
    [U]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero); Start-Sleep 1
    $after = Rect
    Check 'cannot be dragged away from the tray' ($after.L -eq $before.L -and $after.T -eq $before.T) "(moved $($before.L - $after.L), $($before.T - $after.T) px)"
    # Esc goes back one page, then closes. Before the first check ends the
    # popup can still be on Add account, so allow one step back.
    $escClosed = $false
    foreach ($k in 1..2) {
        [U]::keybd_event(0x1B, 0, 0, [IntPtr]::Zero); [U]::keybd_event(0x1B, 0, 2, [IntPtr]::Zero)
        if (Wait-For { -not (Visible) } 2) { $escClosed = $true; break }
    }
    Check 'Esc closes it' $escClosed
    # The Start menu shortcut, with the pointer in the middle of the screen.
    [void][U]::SetCursorPos([int]($wa.Width / 2), [int]($wa.Height / 2))
    Start-Process $exe -ArgumentList '--open'
    [void](Wait-For { Visible } 5); Start-Sleep 1
    $sr = Rect
    Check 'Start menu shortcut opens it at the tray' ((Visible) -and (At-Tray $sr)) "(right gap $($wa.Right - $sr.Rt), bottom gap $($wa.Bottom - $sr.B) px)"
    Check 'still one Quota process' (@(Get-Process quota-tray -ErrorAction SilentlyContinue).Count -eq 1)
    Mouse-Click 40 40; [void](Wait-For { -not (Visible) } 3)
}

"== data and notifications"
[void](Click-Tray); [void](Wait-For { Visible } 5)
Check 'first check finishes' (Wait-For { (Rows) -ge 1 } 30) "($([int]((Get-Date) - $t0).TotalSeconds) s, $(Rows) rows)"
Check 'limits saved' (Test-Path "$t\data\snapshot.json")
Check 'a notification fired (recorded per window)' (Wait-For { (Test-Path "$t\data\notified.json") -and ((Get-Content "$t\data\notified.json" -Raw) -match '\|') } 10)

"== every screen and setting (UI Automation)"
$row = Ui-Find '*Click to show every limit.'
$first = if ($row -and $row.Current.Name -match '^(\w+)') { $Matches[1] } else { '' }
[void](Press '*Click to show every limit.'); Start-Sleep 1
Check 'a row opens to its limits' ([bool](Ui-Find 'Pin to top'))
[void](Press 'Pin to top'); Start-Sleep 1
Check 'Pin saves' ((Config) -match 'pinned_providers = \["[a-z]+"\]')
[void](Press 'Unpin'); Start-Sleep 1
Check 'Unpin saves' ((Config) -match 'pinned_providers = \[\]')
[void](Press 'More'); [void](Press 'Settings'); Start-Sleep -Milliseconds 300
$sw2 = Std-Width; Check 'settings has the standard width' $sw2.Ok "($($sw2.Got) px, want $($sw2.Want))"
foreach ($c in @(@('Dark', 'theme = "dark"'), @('Light', 'theme = "light"'), @('Used', 'usage_mode = "used"'), @('Clock', 'reset_timers = "absolute"'), @('10m', 'poll_interval_secs = 600'), @('System', 'theme = "system"'), @('Left', 'usage_mode = "left"'), @('Countdown', 'reset_timers = "relative"'), @('3m', 'poll_interval_secs = 180'))) {
    [void](Press $c[0]); Start-Sleep -Milliseconds 300
    Check "Settings: $($c[0])" ((Config).Contains($c[1]))
}
[void](Press 'Notifications')
Check 'Notifications off saves' ((Config) -match '(?s)\[notifications\].*enabled = false')
[void](Press 'Notifications')
[void](Press 'Start with Windows')
$run = (Get-ItemProperty $runKey -ErrorAction SilentlyContinue).quota
Check 'Start with Windows writes the startup entry' ($run -eq "`"$exe`"") "($run)"
[void](Press 'Start with Windows')
Check 'and removes it' (-not (Get-ItemProperty $runKey -ErrorAction SilentlyContinue).quota)
[void](Press 'Accounts, *')
[void](Press 'ChatGPT, *'); [void](Press 'Disconnect')
Check 'Disconnect saves' (-not ((Config) -match 'enabled_providers = \[[^\]]*codex'))
if (-not (Ui-Find 'Connect')) { [void](Press 'ChatGPT, *') }; [void](Press 'Connect')
Check 'Connect saves' ((Config) -match 'enabled_providers = \[[^\]]*codex')
[void](Press 'Done'); [void](Press 'More'); [void](Press 'About Quota')
Check 'about screen renders' ([bool](Ui-Find '*AI coding limits*'))
$sw3 = Std-Width; Check 'about has the standard width' $sw3.Ok "($($sw3.Got) px, want $($sw3.Want))"
[void](Press 'Close')
Check 'home screen renders' ((Rows) -ge 1)
[void](Press 'More'); Start-Sleep -Milliseconds 300
Check 'the menu has Close, not Quit' ([bool](Ui-Find 'Close') -and -not (Ui-Find 'Quit'))
[void](Press 'Close')
Check 'menu Close hides the popup; Quota stays in the tray' ((Wait-For { -not (Visible) } 3) -and @(Get-Process quota-tray -ErrorAction SilentlyContinue).Count -eq 1 -and $null -ne (Tray-Icon))
[void](Click-Tray); [void](Wait-For { Visible } 5); Start-Sleep 1

"== cost while idle"
# UI Automation presses do not focus the window, so close it with a real click.
Mouse-Click 40 40
Check 'closing the popup destroys its window' (Wait-For { -not (Window) } 5)
Start-Sleep 15
$pr = Get-Process quota-tray
$cpu0 = $pr.CPU; Start-Sleep 10; $pr.Refresh()
"  info  memory $([int]($pr.PrivateMemorySize64 / 1MB)) MB private, $([int]($pr.WorkingSet64 / 1MB)) MB in RAM, 1 process; CPU over 10 s idle: $([math]::Round($pr.CPU - $cpu0, 2)) s"
Check 'idle memory under 40 MB' ($pr.PrivateMemorySize64 -lt 40MB)

"== quit (the tray icon's right-click menu)"
# The menu's Quit command, as choosing it sends it (WM_COMMAND 9).
function Tray-Quit { [void](Tray-Icon); [void][U]::PostMessage($script:trayWnd, 0x111, [IntPtr]9, [IntPtr]::Zero) }
Tray-Quit
Check 'Quit asks in the popup, with named buttons' ((Wait-For { [bool](Ui-Find 'Quit Quota') } 5) -and [bool](Ui-Find 'Cancel') -and -not (Ui-Find 'No'))
$qw = Std-Width; Check 'the quit question has the standard width' $qw.Ok "($($qw.Got) px, want $($qw.Want))"
[void](Press 'Cancel')
Check 'Cancel keeps Quota in the tray' ((Wait-For { -not (Visible) } 3) -and @(Get-Process quota-tray -ErrorAction SilentlyContinue).Count -eq 1)
Tray-Quit; [void](Wait-For { [bool](Ui-Find 'Quit Quota') } 5)
[void](Press 'Quit Quota')
Check 'Quit Quota quits and takes the icon away' (Wait-For { -not (Get-Process quota-tray -ErrorAction SilentlyContinue) } 5)

"== uninstall and reinstall"
Stop-App; Start-Sleep 1
$p = Start-Process "$app\unins000.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru; Start-Sleep 2
Check 'uninstall removes the app and shortcuts' ((-not (Test-Path $exe)) -and -not (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Quota.lnk"))
$p = Start-Process $Installer -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/TASKS=desktopicon' -Wait -PassThru
Check 'reinstall works' ($p.ExitCode -eq 0 -and (Test-Path $exe))

# Back to the user's own setup.
Stop-App
if ($userAutostart) { Set-ItemProperty $runKey quota $userAutostart }
$env:QUOTA_CONFIG_DIR = $null; $env:QUOTA_DATA_DIR = $null
Start-Process $exe
Remove-Item -Recurse -Force $t -ErrorAction SilentlyContinue
""
if ($script:fails) { "$($script:fails) check(s) FAILED"; exit 1 } else { "All checks passed" }
