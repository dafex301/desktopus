# Adding a 3D model of your device

Desktopus shows a friendly generic model of its kind for a device that nobody has
modelled yet. When there is a real model, it shows that one. You can add the real
shape of a mouse, keyboard, controller, camera, microphone, monitor or audio interface, also without knowing 3D: a model is one small text file
with sizes and colours, `ui/models/<id>.json`. An AI assistant can write it from
your photos and measurements. It holds data only, never code.

You need:

- The device, or its exact name and good pictures of it.
- A ruler. A caliper is better.
- This repository on your computer, and [Node](https://nodejs.org) 22.7 or newer.
- The device file in `core/devices`. If there is none yet, start with [adding-a-device.md](adding-a-device.md).

## Let an AI assistant do it

Open the repository in an assistant that can read and change files, attach your
photos and paste this:

```text
Help me add a 3D model of my device to Desktopus, the project in this folder.

Read docs/adding-a-3d-model.md first and follow it. Write one file,
ui/models/<id>.json, and set "model3d" in my file in core/devices. Do not change
any other file and do not write code.

First ask me the questions under "Questions for the owner", all in one message.
Wait for my answers. Do not guess a size silently: work it out from a photo and
a size I gave you, tell me, and say so in "notes".

Then start from the nearest model, change one thing at a time in the order of
"The steps", and run the check after each. Look at the preview yourself if you
can take screenshots. If you cannot, ask me what looks different from my photo.
Stop when the outline, the places of all buttons and the colours match, or when
the rest needs code. Tell me honestly what does not match.

Do not add my photos, brand logos, serial numbers or private data to the project.
Do not push or open a pull request before I say yes.
```

## Questions for the owner

1. The exact name, variant and series, as printed on the device or box. Are there siblings that look almost the same?
2. What kind of device is it: mouse, keyboard, controller, camera, microphone, monitor or audio interface?
3. Length, width and height in millimetres, from the maker's page or a ruler. For a controller: width, height seen from the front, and how deep the grips are.
4. Which colours is it sold in? Which one is yours?
5. Photos, taken from far away with zoom so that nothing is bent: top, both sides, front, back, underside, and one at an angle. If they are not your own, a link to each.
6. How many buttons, and where? Measure from an edge to the middle of each. Name the ones on the sides and underneath.
7. Is there a wheel, a knob or a display? Its size and place.
8. Which parts light up, and where does the light shine?
9. Which parts are matte, glossy or metal? Is something see-through?
10. What is different from the plain body, or from a model of the same series that Desktopus already has?

## The steps

1. Start the preview and open the address it prints:

   ```
   node tools/model-preview.mjs
   ```

   It draws the model again after each change of the file. Your photo stays in the
   browser. Hover over a part to see its name. Keys show theirs. Drag to turn, use the wheel to come closer.
2. Look at the plain bodies and models in the list and choose the nearest. Create `ui/models/<id>.json`:

   ```json
   {
     "id": "maker-model",
     "kind": "mouse",
     "author": "Your name or nickname, if you want",
     "size": {"length": 118, "width": 61, "height": 38}
   }
   ```

   That is already a complete model: the plain body, stretched to your size. Reload the page to see it in the list.
   `ui/models/example-office-mouse.json` shows how such a file grows: other outline, no thumb buttons, two finishes.
3. Set `"model3d": "maker-model"` in the device file. A camera, microphone, monitor or audio interface has no device file:
   add its name to `MODELS` in [ui/pages/names.js](../ui/pages/names.js). A keyboard needs this early, because its keys come from there.
4. Match the outline, seen from the top. For a controller, from the front.
5. Match the side: the height along the mouse, or the case of the keyboard.
6. Place the wheel, buttons, sticks and lights.
7. Set the colours.
8. Add small things with `details`.
9. Compare every side with your photos. The page also says what does not add up, such as an outline that is wider than `size`.
10. Run the check. It names the field that is wrong:

    ```
    node --test tests/models.test.mjs
    ```

11. Open a pull request. Show your own photos there, or link to the pictures you used, next to a screenshot of the preview.

## Rules

- Use your own photos or the maker's pictures to look at. Never commit pictures of others.
- No logos and no brand artwork, also not traced with `details`. Monitors show their brand by themselves, see `ui/brands.js`.
- No private data: no serial numbers, no names of people who did not agree. `author` is optional.
- Say in `notes` which sizes are estimates.

## How the file works

- Only `id` and `kind` are needed. Everything you leave out comes from the plain body: `webcam`, `mic`, `monitor`, `interface`, `laptop`, `mouse`, `keyboard` or
  `controller-offset` (sticks like Xbox). For sticks side by side, write `"extends": "controller-symmetric"`.
- The values of the plain bodies are at the top of [ui/view3d/model.js](../ui/view3d/model.js). Read them before you change them.
- All lengths are millimetres. When you give a `size`, everything inherited is stretched to it first. Your own values are used as they are,
  so when you write an `outline` or `profile`, write the `size` that belongs to it.
- A list replaces the inherited list. In an object you only write what changes.
- The first colour in the app's list, and on the card, is `body` (for a keyboard `cap`) of the first finish.
- Very dark colours are drawn a little darker still, because the light in the app is bright. Write the real colour.
- `null` leaves a part out, where the table says "or null".
- A colour is `"#1c1c1c"`, or `{"color": "#1c1c1c", "roughness": 0.5, "metalness": 0, "gloss": false}`. Roughness 0 is a mirror, 1 is chalk.
  Metal has `metalness` 1. `gloss` adds a clear coat.

### A series

A sibling extends the first model and holds only the differences:

```json
{"id": "maker-model-mini", "kind": "mouse", "extends": "maker-model", "size": {"length": 110, "width": 58}}
```

Up to four models can be chained. Two devices with the same body need no second file: give both device files the same `model3d`.

### Finishes

`finishes` holds the colours the device is sold in. The first one is shown until the user picks another. If you write
`finishes`, the inherited ones are gone, but colours you leave out come from the inherited finish of the same name, or else its first one.

| Kind | Colours |
|---|---|
| mouse | `body`, `side` (thumb buttons), `base` (underneath), `feet`, `wheel`, `rim` (edges of the wheel), `accent` |
| controller | `body`, `key` (shoulder and small buttons), `mark` (print), `dpad`, `face` (A, B, X and Y), `stick`, `neck` (stick shaft), `ring` (lights when off), `seam`, `accent` |
| keyboard | `frame`, `cap`, `modifier`, `accent` (keys), `ink`, `ink_modifier`, `ink_accent` (print), `inlay` (plate underneath). Also `accents`, to choose other accent keys for one finish |
| webcam | `body`, `lens`, `ring` (thin ring on the lens), `clip` |
| mic | `body`, `grille`, `stand`, `knob`, `mark` (print) |
| monitor | `body`, `back`, `stand`, `foot`, `accent` |
| laptop | `body`, `well` (around the keys), `key`, `ink` (print on the keys), `trackpad` |
| interface | `body`, `front`, `knob`, `cap` (end of the big knob), `mark` (print) |

`mark`, `face` and the `ink` colours are plain colours without roughness.

### Details

Any small flat or round piece: a knob, a display, a screw, a switch, a label without text.

```json
{"on": "top", "at": [0, -20], "size": [8, 3], "corner": 1.5, "height": 0.4, "paint": "accent"}
```

- `on`: mouse `top`, `underside`, `left`, `right`; controller `front`, `back`, `top`; keyboard `top`.
- `at`: look straight at that side, as the preview shows it, and measure from its middle: right, then up. The underside
  of a mouse is shown with its back end up, and the back of a controller with its shoulder buttons up. Two exceptions: on `left` and `right`
  of a mouse the second number is the height above the desk, and on `top` of a controller it is the distance behind the front face.
- `size`: width and height as you look at it. `corner` half of that makes it round. `height`: how far it stands out.
- `paint`: a colour, or the name of a colour of the finish.

A keyboard knob is `"size": [14, 14], "corner": 7, "height": 11`. A detail is decoration: it cannot be clicked and does not light up.

### Mouse

`at` is always the distance from the front end.

| Field | Meaning |
|---|---|
| `size` | `length`, `width`, `height` |
| `outline` | Seen from the top: `[distance from the front, distance from the middle line]`, 5 to 40 points. The ends close by themselves |
| `left_outline` | The same for the thumb side, when it differs, or null |
| `profile` | Seen from the side: `[distance from the front, height]` |
| `waist` | Seen from the side: `[distance from the front, height at which the body is widest]`. Must stay below `profile` |
| `roundness` | 1 is normal, less gives harder edges on top |
| `lean` | How many mm the left edge is higher than the right one |
| `buttons` | `length` of the two main buttons, `bend` of their back edge, `sides`: their lower edge, as `[distance from the front, height]` |
| `spine` | Width of the strip between the main buttons, or 0 |
| `wheel` | `at`, `radius`, `height` of its axle, `width` |
| `side_front`, `side_back` | Thumb buttons: `at`, `height` of their middle, `length`, `width`, `tilt` in degrees up to the back. Or null |
| `dpi` | `on` `top` or `underside`, `at`, `across` (to the right, seen from the top), `width`, `length`. Or null |
| `light` | The light with the DPI colour: `at`, `width`, `length`. Or null |
| `underside` | `front_foot`: where it ends, `back_foot`: where it starts, `sensor`, `receiver` (or null), `switch`: true or false |

### Controller

Places are `[right, up]` from the middle, seen from the front.

| Field | Meaning |
|---|---|
| `size` | `width`, `height` seen from the front, `depth` from the front face to the back of the grips |
| `outline` | The right half, from the top middle to the bottom middle, 8 to 40 points |
| `thickness` | Depth of the middle part |
| `grips` | `from`, `to`: between these distances from the middle, the body deepens into a grip |
| `sticks` | Left and right place. `stick_lights`: true when rings around them light up |
| `dpad` | `at`, `arm` from the middle to an end, `dish`: radius of the hollow around it, or 0 |
| `face` | `at`: middle of A, B, X and Y, `step`: from there to each |
| `select`, `start`, `extra`, `home` | `at`, `radius`, `icon`. `home` can have a `ring`. Or null, but only if the device has no such button |
| `others` | A list of the same, for buttons that no program can see |
| `profile_button` | Place of a small oval button, or null |
| `leds` | Places of small lights. They are decoration |
| `touchpad` | `at`, `width`, `height`, or null |
| `bumpers`, `triggers`, `extra_bumpers` | `at`: `[distance from the middle, distance behind the front face]`, `width`, `height` |
| `paddles` | On the back: `from`, `to` and the `radius` at both ends |
| `shoulder_text` | `bumpers`, `triggers`, `extra_bumpers`: the print on the left and right one |

Icons: `none`, `minus`, `plus`, `square`, `star`, `grid`, `home`, `view`, `menu`, `up`, `bar`, `tall`.
The letters on A, B, X and Y come from `controller.labels` in the device file. Paddles and extra bumpers appear only
when the device has more than 18 and 20 buttons.

### Keyboard

The keys come from the device file, so the case is measured from the outer keys. One key is 19.05 mm wide.

| Field | Meaning |
|---|---|
| `case` | Rims `sides`, `back` and `front` around the keys, `corner` radius, `thickness`, `rim`: height of the case above the bottom of the caps, `tilt` in degrees |
| `caps` | `rows`: height and slope for 6 rows from the back, `taper`: how much narrower the top is at the sides and at front and back, `hollow`: depth of the hollow |
| `cable` | Place of the socket, from the left end, or null |
| `modifiers` | Keys with the second colour, as `"row.col"`. Without it, all wide keys |
| `accents` | Keys with the accent colour, as `"row.col"` |

Hover over a key in the preview to see its `row.col`.

### Camera, microphone, monitor and audio interface

Look at `obsbot-meet-2.json`, `rode-nt-usb-mini.json`, `aoc-24g4.json` and `focusrite-scarlett-solo-3.json`. Places are
`[right, up]` from the middle of the front. `size` is `width`, `height` and `depth`, and `corner` the radius of the corners seen
from the front (microphone: from the top). They have no `details` yet.

| Field | Meaning |
|---|---|
| webcam `lens` | `at`, `radius`, `length`: how far it stands out |
| webcam `light`, `mics`, `clip` | The small light: `at`, `width`, `height`. Places of the microphone holes. The clip underneath: `width`, `height`, or null |
| mic `standing` | Height of everything, with the stand. `size` is only the body |
| mic `grille`, `knob`, `foot`, `bow` | Height of the grille from the top. Knob: `height`, `radius`. Foot: `radius`, `thickness`. Bow: `height` above the lower end where it holds the body, `width` |
| monitor `standing`, `bezel`, `buttons` | Height with the stand. Rims `sides`, `top`, `bottom`. Number of buttons under the right corner |
| monitor `stand` | `shape` `plate` or `legs`, `width` and `depth` of the post, `length` of the foot, `spread`: width of the plate, or degrees between a leg and straight ahead, `thick`: width of a leg, `accent`: height of colored strips on the post, or 0, `window`: a colored opening in the post, or null |
| laptop `lid`, `open`, `dip`, `feet` | Thickness of the lid, how far it is open in degrees, width of the dip in the front edge, height of the feet |
| laptop `keyboard`, `trackpad`, `speakers` | `width` and `depth` of the well around the keys, of the trackpad and of a grille, and where they are: `from_back`, `from_front`, `across` |
| laptop `bezel`, `notch`, `ports` | Rims around the screen, with the `corner` of the picture. Notch: `width`, `height`, or null. Ports: `side`, `from_back`, `width`, `height` |
| interface `rim` | How thick the edge around the front is |
| interface `controls` | `type` `xlr`, `jack`, `knob`, `button`, `light` or `line`, `at`, `radius`, and if you want a `label`. Name the big volume knob `knob` |

A laptop is drawn by the app only, not by the preview in the browser. This writes pictures of every side and finish into a folder:

```
cargo run -p scene --example pictures -- <folder> macbook-pro-14
```

## Generic models

The generic models are code, in [ui/view3d/generic.js](../ui/view3d/generic.js): one function for each kind of
device. They come in nine colours. A generic keyboard has the keys of the device file, and a generic controller its
number of buttons and the places of its sticks. Their pictures for the grid are in `ui/assets/stills`: a change
of a generic model needs a new picture there, or the card and the live view no longer match.

## What data cannot do yet

Headsets, speakers, small key pads and tablets always get the generic model. A real camera is a box with one lens,
a real microphone stands upright in a bow, and an audio interface has its knobs in front.
These need a change in `ui/view3d`. Open an issue, and send the rest of the model anyway:

- More than two thumb buttons, a second wheel, a trackball, cut-outs and honeycomb shells.
- Controllers thinner than 24 mm in the middle, or whose grips are less than 40 mm deep, such as flat retro pads.
- Vertical mice, split or curved keyboards, and stabilised or odd key shapes such as an ISO Enter in one piece.
- Print on a device other than keys, icons and shoulder text.
- Lights other than under the keys, around the sticks, and the DPI light of a mouse.
- Knobs that turn and displays that show something.
