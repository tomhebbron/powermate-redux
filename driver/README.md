# Experimental PowerMate Redux driver

**Unsigned lab build. Keep using libusbK on your normal Windows installation.**
The public preview app only supports the existing drivers. Use the desktop build from this branch for Redux KMDF. Nothing here changes the device firmware.

## What the driver does

The Rust entry point and callbacks in driver.rs validate the device and buffered requests. framework.c adapts the KMDF dispatch table, handles framework object creation and issues USB transfers. The KMDF queue runs sequentially at passive level with power management. An exclusive device interface exposes three operations from protocol.rs.

- INFO returns the 18-byte USB device descriptor followed by the active configuration descriptor.
- INPUT reads the first interrupt pipe (0x81) with a 40 ms timeout. Zero returned bytes mean idle.
- LED accepts only the eight-byte setup packets for brightness, pulse while asleep, pulse while awake and waveform/rate. No arbitrary control transfers.

The service binds to the whole wired USB device, replacing the mouse binding. It cannot coexist with libusbK on the same instance. Windows selects the active driver. The desktop app discovers the corresponding interface on reconnect. If KMDF fails, switch the device back before expecting the libusbK backend to work.

## Build and check

Use an x64 Visual Studio Native Tools prompt with a Windows SDK, NuGet CLI and stable Rust MSVC. Run `pwsh -File driver/build.ps1`. The script fetches the pinned Microsoft WDK package, runs the host tests, builds the x64 driver, validates the INF and makes an unsigned catalog in driver/target/package. It does not install anything. Target Windows 11 x64 build 22621 or newer. A CI pass does not validate kernel behaviour.

## Before a signed hardware trial

1. Use a separate lab PC with a recovery plan and a separate working mouse. Connect one PowerMate. Close Redux and any other app accessing the device.
2. From the repo root run `.\driver\Binding.ps1 Status`. Confirm libusbK and the expected device. Run `.\driver\Binding.ps1 Backup` once, then `.\driver\Binding.ps1 CheckRestore`. The backup stays under `%LOCALAPPDATA%\PowerMateRedux\libusbK-backup`. Keep it private. The script never removes a package, installs a certificate or rebinds a device.
3. Verify that the existing libusbK entry is available in Device Manager. Keep the driver package in the driver store. Keep the original port and existing trust configuration. Hash verification checks backup integrity only.
4. **Stop until the package has a trusted driver signature accepted by the test machine.** Do not change Windows security settings. On a lab machine with an approved build, verify Hardware Ids contains USB\VID_077D&PID_0410. Use Device Manager → Update driver → Browse my computer → Let me pick → Have Disk to choose the signed PowerMateRedux.inf. Do not force an incompatible entry.
5. Reopen the matching app. Check Redux KMDF, descriptors, idle behaviour, both directions, press, held turns, brightness 0/1/128/255 and pulse. Test unplug while reading, reconnect, sleep/resume and exit while pulsing. Record any errors and verify no mouse movement. Repeat the rollback below before claiming compatibility.

## Switch back to libusbK

Exit Redux. On the original port check the same hardware ID. Use Properties → Driver → Roll Back Driver if the prior driver was libusbK. Otherwise use Update driver → Browse my computer → Let me pick and select the existing libusbK entry. If needed, choose Have Disk and select the original INF printed by CheckRestore. If Windows rejects it, use the [Zadig guide](../docs/drivers.md) for that exact ID. Never uninstall shared driver packages. Reconnect, run Status and confirm libusbK and OK, then reopen Redux and test input and lighting.

Hardware deployment, physical rollback and production signing remain unverified.
