# The interface

The look follows the owner's design: devices are objects, a grid of coloured cards, and one screen per device
with the 3D model on the left and a settings panel on the right. Friendly, tactile, tidy. No settings on cards.
Nothing smaller than 14 px, sentence case, plain words, no permanent help texts, no gaming look.

The files below are the older window made of web pages. The one people download follows the same rules in Rust, see
[native.md](native.md).

| File | Job |
|---|---|
| `ui/app.js` | The window: grid, device screen, panel, toast, light and dark |
| `ui/tray.js` | The small panel over the tray icon |
| `ui/devices.js` | Puts the devices of all sources in one list |
| `ui/pages/*.js` | Sources: they list devices and describe their settings as data |
| `ui/controls.js` | Draws that data |
| `ui/theme.js` | All colours, worked out from the device |
| `ui/view3d/viewer.js` | The one 3D view, shared by everything |

## A source

`create(app)` returns `{ list, open }`. `app` is `{ invoke, listen, toast, el, refresh }`; `refresh()` asks the window
to list everything again.

- `async list()` gives devices. It never changes anything and turns no camera or microphone on.
- `open(device, view)` starts a page. `view.redraw()` draws the panel again after any change (cheap, call it freely).
  `view.show()` only brings the 3D model up to date, for live input. `view.goTab(id)` opens a tab, `view.pick(id)` selects an item.
  `view.quick` is true in the tray: do only what `quick()` needs.

A device:

```js
{
  id: "1d57:fa60",          // the same every time for this physical thing
  kind: "mouse",            // keyboard mouse controller headset mic webcam interface speaker monitor pad tablet other
  name: "Ignix F7", maker: "VortexSeries",
  connection: "USB",        // short: "USB", "2.4 GHz receiver", "Bluetooth", "HDMI 1"
  battery: { percent: 79, charging: false },   // or null
  connected: true,
  quiet: false,             // true: not on the grid until the user adds it (unsupported, virtual, unused)
  model3d: "vortexseries-ignix-f7",            // or null: then the generic model of its kind is used
  model: { keys, labels, buttons },            // what the 3D builder needs to know, all optional
}
```

A page:

```js
{
  tabs: () => [{ id, label, items, camera?: { azimuth, polar }, reset?: { label, run } }],  // one-word labels, two to four tabs
  quick: () => [items],                        // at most two, for the tray
  notice: (tab) => null | { text, action?: { label, run } },   // on top of the panel: asleep, not tried before, ...
  status: () => "USB, battery 79%",            // optional, under the name
  scene: () => ({ ... }),                      // what the 3D model shows, see below
  onPart: (part) => {},                        // the user clicked a part of the model
  backups: null | { list, save, restore },     // async; list gives [{ id, saved_at }]
  close: () => {},
}
```

`reset.label` says what really happens. "Reset pointer" only when the real defaults are known, else "Undo changes"
for going back to the values from when the page was opened.

Changes apply at once. Show the new value, then write. While something moves send at most ten writes a second and
always the last value; for devices that store settings in flash wait until 500 ms after the last change. When a write
fails, go back to the value the device holds and say so in a toast. Untested settings and the first change on a
webcam stay disabled until the user agrees in the notice.

## Items

Every item has `id` (unique on the tab), `type`, and mostly `label`, `disabled`, `note` (small print, only when there
is something to say) and `part` (a part of the 3D model: the row and the model then show the same number).

| type | Fields |
|---|---|
| `slider` | `value min max step unit` or `show(v)`, `signed`, `set(v)` while moving, `commit(v)` on release |
| `segmented` | `value options:[{id,label}] set(id)` — up to five short options |
| `select` | the same as a menu, options may have `group`; `items` are drawn under it |
| `mapping` | `select` for a physical button, with `part` |
| `toggle` | `value set(on)` |
| `lightColor` | `value palette? set(hex)` |
| `looks` | `value options:[{id,label,note?,swatch}] set(id)` |
| `actions` | `actions:[{label,run,primary?,disabled?,pressed?}]` |
| `entry` | `value placeholder kind action:{label,run(text)}` |
| `file` | `accept action run(file)` |
| `text` `note` `fold` `node` | see `controls.js` |

A page adds a type of its own with `controls.add(type, make)`, never a special case in `controls.js` or `app.js`.

## The 3D view

```js
import { cards, viewer, resolve } from "./view3d/viewer.js";   // light: three.js loads only when it is needed

const look = await resolve(device);
// { key, kind, exact, body, accents, choice, choices: [{ id, name, color }], still }
// exact: a real model exists. choices: its finishes, or the nine body colours for a generic model.
look.choose(id);                          // remembers another finish or body colour
await cards.paint(canvas2d, look);        // a picture for a card, from the cache when there is one, no WebGL then
cards.hover(canvas2d, look, x, y);        // live turn while the pointer is on it, x and y -1 to 1; cards.leave(canvas2d)
viewer.available                          // false: stills only
await viewer.open({ host, look, from, area }) // host: the device screen. from: the card's box in host, or null. area(w, h) gives the
                                          // box the model sits in. Grows out of the card and clips host while it does. Resolves when done.
viewer.set(scene)                         // any time, also before open has finished
viewer.look("Angle" | "Front" | "Side" | "Back" | "Top"); viewer.face(part); viewer.pose({ azimuth, polar }); viewer.shake();
viewer.marks([{ part, node }])            // keeps the nodes over the parts, fades those on the far side
viewer.parts()                            // names of the parts this model has
viewer.onTurn = () => {}; viewer.onPart = (part) => {}; viewer.onLost = () => {};
await viewer.swap(look, 1 | -1); await viewer.close(to);
```

A scene, all optional: `{ picked, changed: Set, held: Set, values, names: Map, light, level: 0..100, on, screen, accent }`.
Parts: mouse `left right wheel side_front side_back top`; keyboard `"row.col"`; controller button numbers as strings,
plus `stick_left stick_right trigger_left trigger_right`; the others as in `partAliases` of the design.
