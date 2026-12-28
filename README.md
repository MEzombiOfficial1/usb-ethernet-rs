# USB Ethernet

Use your Windows PC's wired connection on an Android phone or tablet. Plug in a USB data cable and leave the app running while you play. This can help if Wi-Fi is the part of your connection that keeps dropping. It won't fix a slow internet line or put you closer to a game server.

**[Download setup.exe](https://github.com/MEzombiOfficial1/usb-ethernet-rs/releases/latest/download/setup.exe)** · [Releases and checksums](https://github.com/MEzombiOfficial1/usb-ethernet-rs/releases)

## What you need

* A 64-bit x86 PC running Windows 10 version 1809 or later, or Windows 11. The PC must use Ethernet as its main internet connection.
* An Android phone or tablet with USB debugging available. Gnirehtet requires Android 5.0 or later. Some manufacturers restrict USB installs.
* A data cable. A charge-only cable will power the phone but won't connect it to the app.

## First connection

1. Plug Ethernet into your PC. Check that you can open a website.
2. Download **setup.exe** from Releases. It's unsigned. Check its SHA-256 against the release file with `Get-FileHash .\setup.exe` in PowerShell, or build it yourself below. Review the [Google SDK terms](https://developer.android.com/studio/terms) and [Gnirehtet license](https://github.com/Genymobile/gnirehtet/blob/v2.5.1/LICENSE) before choosing **Yes**.
3. On Android, open **Settings > About phone** or **About tablet**. Tap **Build number** seven times. Samsung puts it under **Software information**. Xiaomi uses **OS version** or **MIUI version**. Enter your screen lock if asked.
4. Search Settings for **Developer options**. Turn on **USB debugging** and confirm. Leave OEM unlocking off.
5. Connect one unlocked Android device to the PC. Open **USB Ethernet** on the Windows desktop. Tap **Allow** on the USB debugging prompt only if this is your own trusted PC. Debugging gives the computer broad access to your device.
6. Approve the Gnirehtet installation if asked. Tap **OK** on Android's VPN request. This uses Android's VPN slot, so disconnect any other VPN first. If you need a work VPN, don't use this at the same time.
7. Wait for **Connected**. Minimize the window and try a website on the phone. For a quick check, briefly turn off Wi-Fi and mobile data on the phone.

Click **Stop** before unplugging. **Start** reconnects. Closing the window also stops sharing. If you unplugged first, stop Gnirehtet from the Android notification. Turn off USB debugging when you no longer need it.

## What's running

The Rust app starts [Gnirehtet](https://github.com/Genymobile/gnirehtet) on your PC. [ADB](https://developer.android.com/tools/adb) connects the Android receiver to the local relay over USB. Your PC sends the traffic through its normal network routes. The app checks whether the IPv4 route to 1.1.1.1 uses an Ethernet interface. Virtual adapters can also report themselves as Ethernet.

Gnirehtet forwards IPv4 TCP and UDP. It doesn't support IPv6 or ICMP, so a ping command isn't a useful test. Connected means the tunnel is up. It doesn't measure game latency. No game files or controls are involved.

Setup downloads Google Platform Tools 37.0.4 and Gnirehtet 2.5.1 from their publishers. [install.ps1](install.ps1) contains the URLs and SHA-256 checks. The receiver is installed only if missing. The app tries to reconnect to the same device after a drop. Windows stays awake during sharing. Setup leaves your power plan and Android battery settings alone.

## Troubleshooting

* **Waiting for Ethernet**. Check the Ethernet cable and the PC's default route.
* **No debugging prompt**. Unlock the phone, try File transfer mode, and check the [Windows USB driver](https://developer.android.com/studio/run/oem-usb). Connect just one Android device.
* **Install failed**. Check for a pending prompt. Some Xiaomi phones also require **Install via USB** in Developer options. If the device is managed, ask the administrator.
* **Relay unavailable**. Close other copies of Gnirehtet. The relay uses local TCP port 31416.
* **Connection drops**. Try a short data cable directly in the PC. Check the receiver's battery settings if Android stops it in the background. If ADB loses the device, unplug it, reconnect it and press Stop then Start.

## Build from source

Install [Rust](https://rustup.rs/) 1.88 or newer with the x64 Windows toolchain. For MSVC, install Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK. Open PowerShell in a folder where you keep projects.

```powershell
git clone https://github.com/MEzombiOfficial1/usb-ethernet-rs.git
cd usb-ethernet-rs
git checkout v1.0.0
cargo test --locked
.\build.ps1
.\dist\setup.exe
```

If script execution is restricted, run `cargo build --locked --release --target-dir target` and copy `target\release\usb-ethernet.exe` to `setup.exe`. Run the copy. The installer and desktop app are the same binary. The installed filename selects app mode. Building the controller doesn't build the two third-party downloads.

## Remove

Close the app. Delete the **USB Ethernet** desktop shortcut and the folder `%LOCALAPPDATA%\UsbEthernetRs`. If ADB is still running from that folder, restart Windows before deleting it. Uninstall Gnirehtet on Android if you no longer use it. You can revoke USB debugging authorizations in Developer options.

## License

[MIT](LICENSE) covers this project. See [third-party notices](THIRD-PARTY.txt) for the Windows bindings. Gnirehtet and Platform Tools keep their own licenses. This project is independent of Google, Genymobile and Supercell.

## Updates

Automatic updates check GitHub after startup and every five minutes. Turn them off in the main window or use **Check now** for a manual check. The app verifies the download size and SHA-256 digest against GitHub release metadata. Choose **Restart To Update** to apply a new version immediately or exit normally to apply it on close.

Include the standalone `usb-ethernet.exe` alongside the installer in each stable GitHub release.
