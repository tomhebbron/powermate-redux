# Development notes

## Boundaries

The Rust library is dependency-free. The C# application keeps the Windows-specific responsibilities, including device discovery, USB handles and I/O, Core Audio, input injection, foreground app selection, tray integration and WinForms.

The native ABI is version 1. Functions take values and return values. The desktop host owns all buffers, the monotonic clock and the gesture state. The layout of State (16 bytes) and Event (32 bytes) is tested by the Windows suite. If the ABI changes, update both the native version and Core.cs, then ship the pair together.

The raw HID path uses Windows mouse flags and an axis selected in the device tab. Direct USB reads endpoint 0x81. On the tested unit a packet is three bytes, button bit 0, signed rotation, and an additional byte retained for diagnostics. The reader requires at least three bytes and keeps the whole payload in the monitor. A release after a held turn cannot trigger a second shortcut.

The app posts USB data to the UI thread. Both input paths share the Rust state machine. The action IDs follow the six rows in Profiles. An action of -1 means no shortcut. Profiles match executable names case-insensitively.

## Lighting

The eight-byte control setup uses vendor interface request 0x41, request 1 and zero data length. Settings are encoded in wValue and wIndex. Changing the LED does not write firmware.

| Low byte of wValue | Role | Parameter |
| --- | --- | --- |
| 1 | Steady brightness | 0–255 |
| 2 | Pulse during suspend | 0 or 1 |
| 3 | Pulse while awake | 0 or 1 |
| 4 | Mode | Waveform 0–2 in the high byte of wValue. The high byte of wIndex carries the factor and the low byte selects divide, normal or multiply. |

The software patterns use elapsed time. Firmware pulse settings depend on hardware and power state. See the [Linux PowerMate driver](https://github.com/torvalds/linux/blob/master/drivers/input/misc/powermate.c) for protocol background, [PowerMateControl](https://github.com/tracer99/PowerMateControl) for the HID approach and [accolytebyte's project](https://github.com/accolytebyte/griffinpowermate) for another USB implementation.

## Manual checks

1. Start the extracted executable with `--test` to disable actions initially and record a short diagnostic trace beside the executable. Test-mode settings do not persist. Treat the trace as private.
2. Check the device release and packet size. Rotate both ways, press and release, hold for 600 ms, and rotate while held. Check there is no extra click on release.
3. Try Steps, Stop / Off and a steady brightness. Return Home and check volume tracking. Verify mute pulse and reconnect behaviour.
4. Launch normally. Create a profile for a benign test app. Check active-window switching, default mappings and persistence across restarts. Verify the tray menu and exit before upgrading.

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `.\Build-Redux.ps1 -Test -Package` before sharing a build. The Windows workflow performs the same checks. A CI pass does not establish compatibility with a particular knob.
