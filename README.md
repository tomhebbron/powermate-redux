# PowerMate Redux

[![Windows build](https://github.com/tomhebbron/powermate-redux/actions/workflows/windows.yml/badge.svg)](https://github.com/tomhebbron/powermate-redux/actions/workflows/windows.yml)

A Windows tray app for the wired Griffin PowerMate. Turn the dial to change volume, press to mute, or give each app its own shortcuts. The blue ring can follow the system volume and pulse when muted.

Tested on Windows 11 x64 with USB **077D:0410**, device release **1.09**, using libusbK. Bluetooth models are outside the scope of this build. Other USB revisions may behave differently.

## Get started

1. Read the [driver guide](docs/drivers.md) before changing anything. For full lighting control on the tested revision, use libusbK. If your PowerMate already works with libusbK, leave the driver alone.
2. Download the Windows artifact from a successful [Actions run](https://github.com/tomhebbron/powermate-redux/actions/workflows/windows.yml) or build locally. Extract the ZIP completely. Keep **PowerMate.exe** and **powermate_core.dll** in the same folder.
3. Close any other PowerMate utility. Launch PowerMate.exe as a normal user. Home shows the connection and the Windows output volume. The app requires .NET Framework 4.8 on x64 Windows. The build is unsigned.
4. Minimize to keep listening. Double-click the tray icon to reopen, or right-click to pause or exit. Closing the main window exits the app.

## Make it yours

**Home** lets you pause actions, choose a ring mode and opt into starting in the tray at sign-in. Turn off sign-in startup before moving or deleting the app. Settings live under `%LOCALAPPDATA%\PowerMateExplorer`. Profiles are stored in `desktop.txt`. Startup uses the current user's Run entry named PowerMate Desktop.

For a constant maximum, choose **Ring light → Steady • full brightness**. Follow volume maps 28% to 71/255. Toolbox → Full sends 255 but returning Home restores the selected mode. The last brightness sent is a command value, not a light measurement.

**Profiles** → **Add app** lists running windowed apps and lets you browse for an executable. Profiles match executable filenames. A new profile copies the default bindings and then changes independently. Select Custom shortcut and press a key combination. Changes save automatically.

| Gesture | Default |
| --- | --- |
| Clockwise / counterclockwise | Volume up / down |
| Press and release | Mute toggle |
| Hold for at least 600 ms, then release | Unassigned |
| Press and turn either way | Two independent assignments |

Turning while pressed consumes the click or hold. Each packet with movement triggers one action. A packet can contain several counts. Windows can block simulated keys sent to elevated applications.

**Toolbox** pauses automatic lighting while you inspect USB packets, export the last 2,000 events, test lighting or read descriptors. Return Home to restore volume lighting. Select **Use Toolbox settings** on Home to keep a manual pattern going. The two LEDs share one brightness command. Left and right presets refer to rotation direction. No firmware is flashed.

## Build and test

Use Windows x64, [stable Rust](https://rustup.rs/) and the .NET Framework x64 C# compiler. The default MSVC Rust toolchain needs Visual Studio C++ Build Tools and a Windows SDK. The x64 GNU Rust toolchain is also supported. No NuGet packages or external Rust crates are required.

```powershell
git clone https://github.com/tomhebbron/powermate-redux.git
cd powermate-redux
.\Build-Redux.ps1 -Test -Package
.\dist\PowerMate.exe
```

Close the app before rebuilding. The script writes the app and a portable ZIP to `dist`. Omit `-Package` for local development. Tests use simulated packets and a temporary settings folder. They do not send keystrokes or require hardware.

- [Rust core](src/lib.rs) handles report decoding, gestures, pulse encoding, brightness and patterns. Run `cargo test --locked` separately on any supported Rust host.
- [Windows shell](src/windows) uses WinForms, Core Audio, Raw Input and direct USB access. [Core.cs](src/windows/Core.cs) defines the versioned native boundary. Keep the executable and DLL from the same build.
- [Integration tests](tests/DesktopTests.cs) exercise the compiled DLL through the actual Windows code. [Architecture and hardware checks](docs/development.md) cover packet details and manual verification.

Independent project, unaffiliated with Griffin Technology. No proprietary Griffin software, USB drivers or firmware are distributed here.
