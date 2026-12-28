# Contributing

Thank you for helping. Small things count: a sentence such as "works on my mouse" on an issue is a real contribution.

## What you can add

- **Tests on real devices.** Much is built but waits for someone who owns the device. Say what you changed and whether it worked.
- **Device files.** One JSON file in `core/devices`. See [adding-a-device.md](docs/adding-a-device.md).
- **3D models.** One JSON file in `ui/models`, with a ready prompt for an AI assistant. See [adding-a-3d-model.md](docs/adding-a-3d-model.md).
- **New protocols.** See below.
- **Everything else.** Interface, equalizer presets, Linux and macOS, texts. For something big, open an issue first, so that nobody works for nothing.

## By hand or with AI

Both are welcome, and you do not need to explain which one you used. Much of Desktopus itself is written with AI assistants.
Every contribution is looked at in the same way: does it work, is it safe for the device, and was it tried?

One thing an AI cannot do for you: say that it works on a real device. Please try it on yours, or write that nobody has yet.

## Reverse engineering a device

The aim is to replace the maker's app, by learning what it says to the device. We use
[usb-rea](https://github.com/emirmrkaljevic/usb-rea), which compares recordings of labelled clicks and works out the command.

1. **Look for existing work.** Run `usb-rea lookup <vid:pid>`, and search the USB id online and in [OpenDeviceDB](https://opendevicedb.org).
   Check the licence of what you find. Facts may be used with credit; code only when its licence fits MIT.
2. **See what the device offers.** `cargo run -p desktopus-core -- report <vid:pid>` lists its channels.
3. **Record.** Install the maker's app and a USB recorder (USBPcap on Windows, usbmon on Linux). Change one setting at a time,
   with at least three values for each, and label every click:

   ```sh
   pip install usb-rea
   usb-rea capture start -o mouse.pcapng
   usb-rea mark -m mouse.pcapng.actions.json "dpi 800"
   usb-rea capture stop
   usb-rea report mouse.pcapng -o report.md
   ```

   This is the Linux way. On Windows, record with USBPcap and list the clicks in order, see usb-rea's
   [guide](https://github.com/emirmrkaljevic/usb-rea/blob/main/docs/capture-windows.md).
4. **Read first.** Write a module in `core/src/families` that only reads, and compare its values with the maker's app.
5. **Then write one small thing.** Back up, change one setting, read it back, put it back.
6. **Add a simulated device** to `core/tests/simulated.rs`, made from the bytes you recorded, so that it keeps working without the hardware.

Rules that protect people's devices:

- Never send firmware, bootloader, reset, erase or pairing commands, and never try unknown command numbers. Many of them write.
  Interested in custom firmware? It is welcome, but it is separate work with [its own rules](docs/firmware.md). Open an issue first.
- Change only bytes you understand. Send the rest back as they were.
- Record only devices you own. Do not add the maker's program, firmware, code, logos or pictures to this repository.
- Do not upload raw recordings: everything on that USB bus is in them, including what you typed. Share the report instead, and remove serial numbers.

## How a contribution gets in

1. Fork, make a branch, and run the checks.
2. Open a pull request. The template asks what you tried on the real device.
3. `read_tested` and `write_tested` mean that a person saw it work. List the rest in `support.untried`.
4. After review it is merged, and everybody gets it with the next version. There is no server and no separate database to register with.

## Work on the code

```powershell
cargo test
node --test "tests/*.test.mjs"
cargo run -p desktopus-native
```

Set `DESKTOPUS_HOME` to an empty folder to try things without your own backups and settings.

The window is described in [docs/native.md](docs/native.md). The older one, made of web pages in `ui`, stays until the new one is tried on
Linux and macOS. To look at it without a device, serve `ui/` with any static web server. It then uses the sample data in `ui/demo.js`.
[interface.md](docs/interface.md) explains how pages and the 3D view fit together.

The same engine has a command line that prints JSON, for scripts and other tools:

```powershell
cargo run -p desktopus-core -- scan
cargo run -p desktopus-core -- read 1d57:fa60
cargo run -p desktopus-core -- monitors          # only reads
cargo run -p desktopus-core -- studio
```

## Layout

| Folder | Holds |
|---|---|
| `core/devices` | One data file per device |
| `core/src/families` | The protocols: Beken mice, VIA keyboards, 8BitDo, GameSir and the adapter for PeriHub |
| `core/src/live.rs` | What any controller sends right now |
| `core/src/monitor` | Monitor settings on Windows, Linux and macOS |
| `vendor/perihub-core` | PeriHub's device drivers, see its [VENDORED.md](vendor/perihub-core/VENDORED.md) |
| `core/src/scan.rs` | How a device is identified |
| `core/src/sound` | The equalizer: curve, presets and Equalizer APO's files |
| `core/src/studio` | Cameras, microphones and the OBS connection |
| `core/tests` | The engine running against simulated devices and a simulated OBS |
| `tests` | Colour maths and presets of the interface, and a check of every 3D model, for Node 22.7 or newer |
| `tools` | The version tool, checks, and a preview page for people who make 3D models. Not part of the app |
| `packaging`, `native/app/packaging` | What the Linux packages and the Windows installer need besides the program |
| `app` | Window, tray and startup |
| `ui` | The interface, plain HTML, CSS and JavaScript |
| `ui/models` | One 3D model per file, data only |

## Review a contribution

For maintainers, before merging a pull request from someone else:

1. **Do the changed files fit the description?** A device or a 3D model is one JSON file, and `docs/devices.md`. It needs no Rust, no workflow and no new package.
2. **Look hardest at** `.github`, `build.rs` files, `Cargo.toml`, `Cargo.lock`, `vendor`, `ui/vendor` and `tools`. These run on your computer or in the release.
3. **New packages:** is it needed, is the name spelled right, who makes it, how old is it? A new name in `Cargo.lock` without a reason is a no.
4. **Bundled code** (`vendor`, `ui/vendor`) is only updated by you, from the original project, never from a pull request.
5. **New commands to a device:** where do the bytes come from? Unexplained ones do not get in.
6. **Never build or run it before reading it.** `cargo build` and `cargo test` already run its code. The checks on GitHub are the safe place.

Unsure, or it is too much to read? Ask for a smaller one. Nobody is owed a merge.

## Make a release

For maintainers. While you work, write what users will notice under `## Unreleased` in [CHANGELOG.md](CHANGELOG.md): short bullets in plain words,
no links and no HTML, because the app shows them as text. Then:

1. `node tools/version.mjs 0.2.0` writes the version everywhere and gives "Unreleased" its number and date. Without a number it only checks that all files agree.
2. Run the tests, commit, and get the commit onto `main`.
3. Tag it and push the tag: `git tag v0.2.0`, `git push origin v0.2.0`. GitHub builds everything and leaves a **draft** with the text from the changelog.
4. **Try the files of the draft**, at least the Windows installer over the version before. Nobody else sees a draft, and no app finds it.
5. **Publish it as the latest release. From then on everybody gets it**, most of them within a day and without doing anything.

A mistake is out? Publish a higher version. Apps never go back to a lower one, so deleting a release only helps those who do not have it yet.
Never change a file in a published release, and never rename one: the app looks for exactly these names. Their checksums are in
`latest.json`, which the workflow makes, so apps refuse a file that was changed later and find no release without it. "Pre-release" keeps apps from finding a version.

To only build, start the `release` workflow by hand.

By contributing you agree that your work is published under the [MIT licence](LICENSE).
