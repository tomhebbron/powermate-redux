# PowerMate USB drivers on Windows

For the wired USB model 077D:0410 only. The app does not install or change drivers. Use a separate working mouse during setup.

| Windows service | What to expect on revision 1.09 |
| --- | --- |
| HidUsb | Raw Input works, but Windows also handles rotation and presses as mouse movement and left clicks. |
| WinUSB | Direct packets without the mouse behaviour. LED requests can succeed while the ring stays dim. |
| libusbK | Direct packets and working LED brightness and patterns on the tested unit. Requires the x64 libusbK runtime supplied with the driver. |

## Why Rust still needs a driver

Rust decodes the reports and prepares commands. The Windows app calls the driver to exchange them with the USB device. The bundled powermate_core.dll contains the Rust code. It cannot replace libusbK.sys or the system libusbK.dll supplied by the driver installation. Do not copy DLLs from download sites. The tested setup used Windows 11 x64, release 1.09 and libusbK 3.1.0.0.

## Before changing drivers

In Device Manager open the PowerMate properties and check **Details → Hardware Ids** for `USB\VID_077D&PID_0410`. Record the current driver provider, INF and port. Disconnect other PowerMates. Keep a separate mouse available. Avoid a driver change if you cannot identify the device.

For a third-party package, save a backup in an elevated terminal before switching. Use the exact published OEM INF listed for this device. Replace the placeholder below. Windows already includes the original Microsoft input.inf.

```powershell
pnputil /enum-devices /connected /deviceid 'USB\VID_077D&PID_0410' /services
New-Item -ItemType Directory -Path .\PowerMateBackup
pnputil /export-driver oemNN.inf .\PowerMateBackup
```

## Install libusbK

1. Close PowerMate apps, including tray instances. Open [Zadig](https://zadig.akeo.ie/) as administrator.
2. Choose **Options → List All Devices**. Select the PowerMate and verify **077D 0410** again. Never select a hub, generic mouse, keyboard or another device.
3. Use the tiny **▲ ▼** beside the **right-hand driver name**, just after the green arrow to select **libusbK**. The menu on the install button selects the installation action. Leave it on the standard driver action. Avoid WCID or filter installation.
4. Replace the driver for that device. If Windows blocks installation, leave Windows security settings intact. After success, reopen PowerMate Redux. Check **Toolbox → Device & firmware** for libusbK, then try **Lighting → Steps**.

## Restore the previous binding

Close Redux. Reconnect on the original port. Check the same device ID in Device Manager. Use **Driver → Roll Back Driver** if available. Otherwise choose **Update driver → Browse my computer → Let me pick** and select the previous compatible entry. For a saved third-party package, use **Have Disk** and select the exported INF. For the original mouse binding, choose **USB Input Device** if offered.

If the old entry is unavailable, check the dedicated PowerMate package in Device Manager before removing it. Removing a shared package can affect other devices. Never delete input.inf, winusb.inf or a guessed OEM driver. After restoring, reconnect and verify the service with PnPUtil. Switching back to HID restores native mouse behaviour.

## Why WinUSB lighting differs

Griffin places a lighting parameter in the low byte of wIndex. For interface recipients [WinUSB substitutes the interface number](https://learn.microsoft.com/en-us/windows/win32/api/winusb/nf-winusb-winusb_controltransfer). On this unit that means zero. The [libusbK control API](https://libusbk.sourceforge.net/UsbK3/libusbk_8h.html) is used directly for its driver. Visual confirmation matters because there is no LED state readback.
