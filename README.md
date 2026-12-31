# PowerMate Redux

[![Windows build](https://github.com/tomhebbron/powermate-redux/actions/workflows/windows.yml/badge.svg)](https://github.com/tomhebbron/powermate-redux/actions/workflows/windows.yml)

A Windows tray app for the wired Griffin PowerMate. Turn the dial to change volume, press to mute, or give each app its own shortcuts. The blue ring can follow the system volume and pulse when muted.

## Get started on Windows 11

**For the dial and blue ring together, use libusbK.** Rust is built into the download. You do not need Rust, Visual Studio or a separate DLL download. Windows still needs a USB driver. These instructions cover the wired Griffin PowerMate, USB ID **077D 0410**. The Bluetooth model is unsupported.

### 1. Download the app

[**Download PowerMate Redux for Windows x64**](https://github.com/tomhebbron/powermate-redux/releases/latest/download/powermate-redux-windows-x64.zip) · [Release notes](https://github.com/tomhebbron/powermate-redux/releases/latest)

Right-click the ZIP, choose **Extract All**, and keep the extracted folder somewhere permanent. Keep **PowerMate.exe** and **powermate_core.dll** together. The app is unsigned and uses .NET Framework 4.8, included with Windows 11. You can [build from source](#build-and-test) instead.

### 2. Check the driver

Plug in the knob and close other PowerMate utilities. If you already have libusbK, skip to step 3. Unsure? Open PowerMate.exe and check **Toolbox → Device & firmware**. Close the app before changing drivers.

| You see | What to do |
| --- | --- |
| **libusbK** | Ready. No driver change needed. |
| **WinUSB** | The dial works. Switch to libusbK if you want ring lighting on revision 1.09. |
| **Mouse mode** or **USB Input Device** | Windows may move the pointer and send left clicks. Use libusbK to stop that behaviour and enable lighting. |

**One-time driver setup**

1. Keep a separate mouse connected. [Record the current driver and back up any third-party package](docs/drivers.md#before-changing-drivers) so you can switch back.
2. Download [Zadig from its official site](https://zadig.akeo.ie/) and run it as administrator. Choose **Options → List All Devices**.
3. Select the PowerMate. **Stop if USB ID is anything other than 077D 0410.** Never select your mouse, keyboard or USB hub.
4. Find the driver name **to the right of the green arrow**. Use the tiny **▲ ▼** beside that name until it reads **libusbK**. The dropdown beside the large install button only changes the installation action. Leave it on **Install Driver**.
5. Click **Replace Driver** or **Install Driver**. Wait for success, then close Zadig. If Windows blocks installation, leave security settings intact and see the [driver and rollback guide](docs/drivers.md).

### 3. Try it

Open **PowerMate.exe** normally. Turn the knob to change volume and press to mute. To test the blue ring without changing the sound, choose **Toolbox → Lighting → Steps**. For constant maximum light, return to **Home → Ring light → Steady • full brightness**.

Minimize to keep listening. Double-click the tray icon to reopen, or right-click to pause or exit. Closing the main window exits the app.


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
