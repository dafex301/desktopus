# For AI agents

Desktopus sets up mice, keyboards and controllers. People will ask you to "set up my
device" or "add my device". This file says how to do that safely.

**Is Desktopus installed, and does the user only want their own device to work?** Then you need nothing from this repository. Run
`Desktopus guide` with the installed program (the file the app runs from) and follow it. The same text is in [docs/ai-guide.md](docs/ai-guide.md).
Does the device work already, and they want more from it? `Desktopus guide customize`, or [docs/ai-customize.md](docs/ai-customize.md).
Go on here when you work on the code or want the device to become part of the app.

`core/devices` is the device database: one JSON file per device. The app itself
uses no AI. You only help to write data files and, rarely, a protocol module.

## 1. Look first

```powershell
cargo run -p desktopus-core -- scan      # what is connected, and what Desktopus thinks it is
cargo run -p desktopus-core -- devices   # every known device
```

If linking fails with `LNK1104`, set `CARGO_TARGET_DIR` to a short path.

| `status` in the scan | What to do |
|---|---|
| `ready` | It is known. Read it, then change what the user asked for (step 2). Write no new file. |
| `asleep` | Ask the user to move the mouse or press a key, then scan again. |
| `bluetooth` | Only the battery is available. Ask for the cable or USB receiver. |
| `needs_layout` | A VIA keyboard. Get its VIA JSON from the maker's own support page, then `import <file>`. |
| `read_only` | Known mouse protocol, new model. Copy the nearest file in `core/devices`, set `model_byte` to the number in the name, then step 3. |
| `recognised` | Known by name, or a controller with a live view only. Read `hint`. |
| `unknown` | Step 4. |

A definition named `perihub-...` comes from [PeriHub](https://github.com/hex-dump/perihub). It needs no device file.
Its settings are in `settings`, and `{"type":"setting","id":...,"value":...}` changes one of them.
Fix a wrong driver in PeriHub, not in `vendor/`.

A shared USB id is no proof. Many products use the same chip. Ask the user for
the name on the device or its box.

## 2. Change settings

```powershell
cargo run -p desktopus-core -- read <vid:pid>
cargo run -p desktopus-core -- backup <vid:pid>
cargo run -p desktopus-core -- apply <vid:pid> '[{"type":"polling","hz":1000}]'
```

- Tell the user what you will change and wait for a yes.
- `apply` refuses parts nobody has tried. Only the user can allow them: they open the
  device in Desktopus and press **Allow**. Never write that agreement into a file
  yourself. Then make one small change at a time.
- The change types are the `Change` enum in `core/src/model.rs`.
- `apply` makes a backup and reads the change back. Undo it in the app under Backups.

Monitors have their own command, `cargo run -p desktopus-core -- monitors`. It only
reads. Never add a code to `Feature` in `core/src/monitor/protocol.rs` for power,
factory reset, firmware or anything from 0xE0 up.

## 3. Add a device file

Fields are explained in [docs/adding-a-device.md](docs/adding-a-device.md). Then:

```powershell
cargo run -p desktopus-core -- check core/devices/<id>.json
cargo run -p desktopus-core -- devices --markdown > docs/devices.md
cargo test
```

`read_tested` and `write_tested` mean that a person saw it work on the real
device. Never set them from documentation, a simulation or a guess. List every
part that was not tried in `support.untried`.

A device without its own 3D model shows a plain body. To make one, follow
[docs/adding-a-3d-model.md](docs/adding-a-3d-model.md): one data file in `ui/models`, after you asked the owner the questions there.

## 4. A protocol Desktopus does not know

1. `report <vid:pid>` lists the device's channels.
2. Search for existing research on the USB id, for example in
   [OpenDeviceDB](https://opendevicedb.org), a directory of devices whose protocols are known. Check its licence, and add it to `CREDITS.md`.
3. If there is none, record the maker's app while the user changes one setting at
   a time. [usb-rea](https://github.com/emirmrkaljevic/usb-rea) explains the method.
4. Write a module in `core/src/families`. Reading comes first and must work on
   the real device before you write any code that changes something.
5. Add a simulated device to `core/tests/simulated.rs`, made from real bytes.

## Never

- Send firmware, bootloader, reset, erase or pairing commands, not even to see what they do. Desktopus is open to custom firmware, but
  that does not allow you to try it: read [docs/firmware.md](docs/firmware.md), and plan it with the maintainer before writing any code.
- Use vendor commands on a camera, or change any OBS filter whose name does not start with "Desktopus" (or "Setel", the app's old name).
- Try unknown command numbers on a real device. Many are writes.
- Write bytes you do not understand. Read, change what you know, send the rest back.
- Put serial numbers, Bluetooth addresses, user names or file paths in a device file, test or issue.
- Put code, links, logos or photos of others in a 3D model. The one place for a mark is `ui/brands.js`: marks without copyright, with
  their source, shown only on the screen of a connected monitor of that brand.
- Publish, push or open a pull request without the user's yes.
