# Development notes

## Boundaries

The desktop and protocol logic are Rust. The GPUI view receives input through a USB worker. Each report queues a packet and signals a bounded wake channel. The UI drains pending packets together and can redraw before the next volume poll.

Toolbox measures the oldest queued USB report in the batch from completion of the read to the start of GPUI rendering. The value excludes hardware polling and display presentation. Test while the window is visible. The glow models the requested light level. Firmware pulse timing is approximate.

The raw HID path uses Windows mouse flags and an axis selected in the device tab. Direct USB reads endpoint 0x81. On the tested unit a packet is three bytes, button bit 0, signed rotation, and an additional byte retained for diagnostics. The reader requires at least three bytes and keeps the whole payload in the monitor. A release after a held turn cannot trigger a second shortcut.

The app posts USB data to the UI thread. Both input paths share the Rust state machine. The action IDs follow the six rows in Profiles. An action of -1 means no shortcut. Profiles match executable names case-insensitively.

## Live monitor

![Live USB event monitor in Night mode](events.png)

This Windows capture shows 336 events from a connected PowerMate. The displayed 19.9 ms covers a single batch up to render start. It is neither an average nor an end-to-end latency measurement.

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

1. Start the extracted executable with `--test` to disable actions initially. Test-mode settings do not persist. Treat exported logs as private.
2. Check the device release and packet size. Rotate both ways, press and release, hold for 600 ms, and rotate while held. Check there is no extra click on release.
3. Try Steps, Stop / Off and a steady brightness. Return to My dial and check volume tracking. Verify mute pulse and reconnect behaviour.
4. Launch normally. Create a profile for a benign test app. Check active-window switching, default mappings and persistence across restarts. Verify the tray menu and exit before upgrading.

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `.\Build-Redux.ps1 -Test -Package` before sharing a build. Windows CI builds the executable, runs tests and packages the ZIP. A CI pass does not establish compatibility with a particular knob.
