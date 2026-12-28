<p align="center"><img src="ui/assets/desktopus.svg" width="112" alt=""></p>
<h1 align="center">Desktopus</h1>
<p align="center">One small app for everything on your desk, instead of one heavy app per brand.</p>
<p align="center"><a href="https://dafex301.github.io/desktopus/">Website</a> · <a href="https://dafex301.github.io/desktopus/devices/">Find your device</a> · <a href="https://github.com/dafex301/desktopus/releases/latest">Download</a></p>

![The device page: a card with a 3D model for each keyboard, mouse, microphone, camera, sound card and monitor](docs/images/devices.webp)

## Why

You buy a mouse, a keyboard, a controller and a webcam, and each one wants its own program. Many of those are heavy, start with
your computer, ask for an account, or come from a download page you would rather not trust. Some stop working when the maker
moves on.

The devices themselves are simple: a setting is a few bytes over USB. So we work out those bytes once, write them down in the
open, and add the device here. After that nobody needs the maker's app for it again.

You bought the device. What controls it, and what runs inside it, should be up to you.

Desktop plus octopus: one body, many arms, and each arm holds a device.

- **Light.** Written in Rust. No browser inside. In the tray it uses about 15 MB of memory and no processor time, with its window open about 30 to 50 MB.
- **Private.** Works offline. No account, no tracking, no server of ours. It only asks GitHub whether there is a new version, and you can turn that off.
- **Careful.** Saves a backup before the first change and reads changes back. Changing settings never touches firmware.
- **Open.** MIT licence. A device is one data file that anyone can add.
- **Yours, all the way down.** Your device, your software, and one day your firmware too. Not in the app yet, but the door is open, with the
  risk and the way back told first: [custom firmware](docs/firmware.md).

## What it can do

| | |
|---|---|
| Mouse | Buttons, DPI stages, polling rate, sleep time, battery |
| Keyboard | Every key on every layer, lighting |
| Controller | Live view, button profiles, stick and trigger range, motion, lights |
| Monitor | Brightness, contrast, color, volume, input, scenes |
| Camera | Color looks and LUTs through OBS Studio, exposure, focus, white balance |
| Microphone | Level, mute, noise suppression and other effects through OBS Studio |
| Sound | Equalizer with presets and a blind comparison, through Equalizer APO |

![The page of a camera: its 3D model on the left, color looks on the right](docs/images/camera.webp)

About 450 mice and keyboards from Logitech, Razer, Corsair, SteelSeries, ASUS and others work through
[PeriHub](https://github.com/hex-dump/perihub)'s drivers. See [which devices were tested](docs/tested-devices.md),
the [full list with USB ids](docs/devices.md) and [what works on each kind](docs/features.md). They are kept honest: a lot is built but still waits for someone who owns the device.

| System | State |
|---|---|
| Windows 10 and 11 | Works, tested |
| Linux | Builds and passes its tests. Needs people to try it with real devices |
| macOS | Runs on a MacBook Pro 14-inch (M4 Pro). Its microphone and the picture of its camera were tried. Other devices still need people to try them on a Mac |

## Download

**Windows** 10 or 11: get `Desktopus-Setup.exe` (from version 0.1.1) from the [latest release](https://github.com/dafex301/desktopus/releases/latest).
It installs Desktopus for your account, without administrator rights, and adds it to the Start menu and to the list of installed apps.
Or take `Desktopus.exe`, which needs no installation: put it in a folder where it can stay, and open it.

Closing the window leaves Desktopus in the tray. The window and its memory are freed. Choose **Quit** in the tray menu to end it.

**Mac** (from version 0.1.1): open `Desktopus.dmg` and drag Desktopus to Applications. The app is not registered
with Apple, which costs money every year, so macOS stops it the first time. Open it once, then go to System Settings > Privacy & Security, scroll
down and choose **Open Anyway**. For keyboards and mice, macOS may also ask for Input Monitoring on the same page, and for the camera or the microphone when you test them. It works on Apple and Intel processors with macOS 13 or newer.

**Linux** (also from 0.1.1): `Desktopus.deb` for Ubuntu 22.04, Debian 12 and newer, `Desktopus.rpm` for Fedora. Both also set the permissions for the devices.
If you [build it yourself](#build), copy the [device rules](packaging) by hand.

Windows may warn about an unknown publisher, because the file is not signed yet. It is built by
[GitHub from this source](.github/workflows/release.yml), and `SHA256SUMS.txt` lets you check that you have the same file.
The project is young: it asks before it changes something nobody has tried.

### Updates

From version 0.1.1 on, Desktopus looks for a new version when it starts and once a day. On Windows and Mac it fetches it in the background and
changes to it when you press **Restart to update**, at the next start, or while it only waits in the tray. Your settings and backups stay. On Linux it
tells you and opens the page with the new package. [What is new](CHANGELOG.md) is also shown in the app.

**Version 0.1.0 cannot do this yet.** If you have it, install the next version by hand once.

You can turn updates off in the settings. How they are kept safe: [SECURITY.md](SECURITY.md#updates).

### Uninstall

On Windows, uninstall it like any other app. It asks whether to delete your settings too. Leave that box empty to keep them, because the backups
of your devices are among them. What you changed inside a device, in OBS or in Equalizer APO stays as it is: undo it in Desktopus first if you want that.

## Contribute

### Your device is not in the list?

1. **Connect it.** Desktopus shows what it recognises. A VIA keyboard only needs its key layout file.
2. **Make a device file** when it is a relative of a device we know. It is plain data, no code: [Adding a device](docs/adding-a-device.md).
   In the app, **Copy for your AI** gives your AI assistant all it needs to try it on your computer, without this repository. It can also [make the 3D model from your photos](docs/adding-a-3d-model.md).
3. **Share it** (from version 0.1.1). Open the device and choose **Share this device as a file**. You get one `.desktopus.json` in your Downloads folder, with
   the device and its 3D model inside. Send it to anyone, post it anywhere.
4. **Others open it** under **Add device > Open a shared file**, and it works. No pull request, no account, no waiting for a new version.

The file holds data only: no code, no serial number, none of your settings. A shared device always starts as untested, so Desktopus
asks before it changes something on it.

Want everyone to have it without a file? Then [open a pull request](docs/adding-a-device.md#share-it), and it becomes part of the app.
That is welcome, but never needed. A completely new kind of protocol does need code, see [how we do it](CONTRIBUTING.md#reverse-engineering-a-device).

### Ways to help

You do not need to know Rust. The most useful things come from people who simply own a device.

| You have | You can add | Start here |
|---|---|---|
| A device on the list | A test: does it work? Tell us what you tried | [Open an issue](../../issues/new/choose) |
| A device that is missing | Its device report, saved with one click in the app | [Open an issue](../../issues/new/choose) |
| A VIA keyboard or a sibling of a known mouse | A device file, data only | [Adding a device](docs/adding-a-device.md) |
| Pictures and sizes of your device | Its real 3D shape, also without knowing 3D | [Adding a 3D model](docs/adding-a-3d-model.md) |
| Some patience and a USB cable | A new protocol, by reverse engineering | [How we do it](CONTRIBUTING.md#reverse-engineering-a-device) |
| A Mac or a Linux computer | A first real test there | [Build](#build) |
| Rust, design or writing skills | Features, fixes, better texts | [CONTRIBUTING.md](CONTRIBUTING.md) |

Using an AI assistant? Open this folder in it and say "add my device". [AGENTS.md](AGENTS.md) tells it how to do that safely.

There is no server behind Desktopus. This repository is the database: device files in [`core/devices`](core/devices), 3D models
in [`ui/models`](ui/models), protocols in [`core/src/families`](core/src/families). What comes with the app arrives as a pull
request that people can read.

## Made with AI

Desktopus is a side project, and most of its code is written with AI assistants. We would rather say so than leave you guessing.

It makes no difference to us whether code comes from a person, an AI or both. What counts is that it works, that it is safe for the
device, and that we are honest about what was tried. So "tested" here always means that a person saw it work on a real device, and
every change goes through the same automatic tests on Windows, macOS and Linux.

The same goes for your contribution. Pull requests made with AI are as welcome as those written by hand.

## Planned

**Make it yours, then share it.** Lighting, layouts, macros and sounds as one file, offered to everyone with the same device, and checked
before anything reaches it: [the plan](docs/sharing-setups.md).

1. Battery level of more keyboards. The Rainy 75 does not report it over 2.4 GHz
   with factory firmware.
2. Controller macros, profile names and light colours.
3. Fetching new device files from this repository when you ask for it.
4. Named profiles that switch by program.
5. A guided recorder for unknown devices: change one setting at a time in the
   vendor app and Desktopus works out the command. The method comes from usb-rea.

**Custom firmware, for those who want it.** Always your choice, never by itself, and always with a clear answer to "can I go back?":
[the rules and the steps](docs/firmware.md).

## Build

Needs [Rust](https://rustup.rs) and, on Windows, the MSVC build tools. On Linux, install the packages listed in
[ci.yml](.github/workflows/ci.yml) first.

```powershell
cargo run -p desktopus-native
cargo build --release -p desktopus-native
```

If linking fails with `LNK1104`, the folder path is too long. Move the project or set `CARGO_TARGET_DIR` to a short path.
More for developers is in [CONTRIBUTING.md](CONTRIBUTING.md).

## Safety

How the project keeps harmful code out, and how to report a problem: [SECURITY.md](SECURITY.md).

- Device files hold data only. They cannot add commands.
- Only listed settings are ever written. Firmware update, reset and bootloader commands of devices are not used. If custom firmware comes,
  it stays apart from settings and follows [its own rules](docs/firmware.md).
- Monitors: ten standard settings and nothing else. Power and factory reset are not in the code.
- Models nobody has tested ask for permission before the first change.

Use it at your own risk. Desktopus is not affiliated with any device maker. Product names and brand marks belong to their owners.

## Credits and licence

MIT, see [LICENSE](LICENSE). Desktopus stands on other people's research, above all
[usb-rea](https://github.com/emirmrkaljevic/usb-rea) and [PeriHub](https://github.com/hex-dump/perihub): see [CREDITS.md](CREDITS.md).
