# Adding a device

The device database is the folder `core/devices`: one JSON file per device, in
this repository. [devices.md](devices.md) lists them. If yours is there, you are
done. If you use an AI agent, point it at [AGENTS.md](../AGENTS.md); it holds
the same steps as a checklist.

Start with **Scan again**. What you do next depends on the status Desktopus shows.

## "Needs its key layout"

The keyboard supports VIA. Get its VIA JSON file, usually from the maker's
support page, and open it under **Settings > Open a file**. That is all.

## "Read only"

Desktopus knows the mouse protocol but not your model. The device is shown as
"Mouse model N". Copy `core/devices/vortexseries-ignix-f7.json`, change `id`,
`name` and `vendor`, and set `model_byte` to N. Open the file under **Settings > Open a file** to try it.

DPI codes depend on the sensor. The built-in table is for the PAW3311. If the
DPI values Desktopus shows do not match the vendor app, **do not change anything**
and open an issue instead.

## "Not supported yet"

Choose **Save device report** and attach the file to an issue. It lists the USB
id, product name and channels. It holds no serial number.

Controllers need nothing: their buttons and sticks show up live anyway. A file with
`"family": "detect-only"` gives one its name and the right drawing.

A new protocol needs code: a module in `core/src/families` that reads and
writes the settings, and a test in `core/tests` that runs it against bytes
captured from the real device. Record those bytes with
[usb-rea](https://github.com/emirmrkaljevic/usb-rea).

Rules for a protocol module:

- List the reports it may write. Never include firmware, reset or bootloader commands.
- Change only the bytes you understand and send the rest back as they were.
- Read every change back and report an error if it did not stick.

## Give it its real shape

Desktopus shows a plain body until the device has its own 3D model. That is one
more data file, which an AI assistant can make from your photos:
[adding-a-3d-model.md](adding-a-3d-model.md).

## Share it

**As a file, right away.** Open the device in Desktopus and choose **Share this device as a file** at the bottom. The file in your
Downloads folder holds the device and its 3D model. Others open it under **Add device > Open a shared file**. It holds data only and
counts as untested on their side until they allow changes.

**With everybody, as part of the app:**

1. Save the file as `core/devices/<id>.json`. The build picks it up by itself.
2. Set `read_tested` and `write_tested` only for what you tried on your own
   device, and list the rest in `support.untried`.
3. If you tested it, add it to `site/tested.json` with what you saw working and what not. The [list of tested devices](tested-devices.md) and
   the website are made from it.
4. Run these, then open a pull request:

```powershell
cargo run -p desktopus-core -- check core/devices/<id>.json
cargo run -p desktopus-core -- devices --markdown > docs/devices.md
node tools/site.mjs --docs
cargo test
```

## Device file

| Field | Meaning |
|---|---|
| `schema` | Always `1` |
| `id` | Lowercase letters, digits and dashes |
| `kind` | `mouse`, `keyboard` or `controller` |
| `family` | `beken-1d57`, `via`, `8bitdo-ultimate-2-bt`, `8bitdo-ultimate-2-wireless`, `gamesir-cyclone-2` or `detect-only` |
| `match` | USB ids. Add `model_byte`, `reported_id` or `shared_id` when several products share one, and `connection` (`USB`, `Bluetooth` or `2.4 GHz receiver`) when an id always means that |
| `support` | `read_tested` and `write_tested`: true only after a check on the real device. `untried` lists parts nobody has tried: `dpi`, `stage_colors`, `polling`, `mouse_buttons`, `power`, `keys`, `lighting`, `lights`, `buttons`, `sticks`, `triggers`, `vibration`, `options`, `gyro`, `curves`, `macros` |
| `keyboard` | Matrix size and key positions, in key widths. `special_keys` names the maker's own key codes |
| `mouse_buttons` | Where each stored button sits on the drawing: `slot` and `place` (`left`, `right`, `wheel`, `wheel_up`, `wheel_down`, `top`, `side_front`, `side_back`) |
| `controller` | How the drawing looks: `sticks` (`offset` or `symmetric`) and `labels` (`nintendo`, `xbox` or `playstation`) |
| `model3d` | Name of its 3D model in `ui/models`, see [adding-a-3d-model.md](adding-a-3d-model.md). Without it, a plain body |
| `credits` | Projects whose research the file uses |

Imported files always start as untested, whatever they claim. A file for a device that is known already is taken only after you
choose it, and asks for a new Allow. **Settings** lists the files you added and removes them.
