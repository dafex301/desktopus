# Credits

**Method**

- [usb-rea](https://github.com/emirmrkaljevic/usb-rea) by emirmrkaljevic (MIT) started this
  project. It shows how to turn labelled USB captures into a protocol without guessing.
  Desktopus contains no code from it.

**Many mice and keyboards**

- [PeriHub](https://github.com/hex-dump/perihub) by lamasniper7654 (hex-dump) and its contributors (MIT). Its device
  drivers are in `vendor/perihub-core`, with their [licence](vendor/perihub-core/LICENSE) and the
  [notices](vendor/perihub-core/THIRD-PARTY-NOTICES.md) of the projects they build on, such as libratbag.
  `packaging/70-perihub.rules` comes from it too.

**Mouse protocol**

- [attack-shark-x11-driver](https://github.com/HarukaYamamoto0/attack-shark-x11-driver) by
  HarukaYamamoto0 (MIT). The DPI code table in `core/src/families/paw3311.rs` comes from it.
- [attack-shark-x11-windows](https://github.com/omarbhl/attack-shark-x11-windows) by omarbhl (MIT),
  for its protocol notes.
- [mouse-protocol](https://github.com/OpenMouse-Project/mouse-protocol) by the OpenMouse Project
  (AGPL-3.0), whose notes explain why Windows needs exact report lengths. No code was copied.
- [ignix-v2-linux](https://github.com/DarulQutni-Q/ignix-v2-linux) and
  [fvgknix-mouse-control](https://github.com/kxgcayh/fvgknix-mouse-control), for notes on the Ignix V2.

**Keyboard**

- [VIA](https://www.caniusevia.com) and [QMK](https://qmk.fm), for the open keyboard protocol and key codes.
- [rainy75-via-v3fix](https://github.com/testnetjeff/rainy75-via-v3fix) and
  [RainyStudio](https://github.com/GODIS00/RainyStudio), for facts about the Rainy 75.
  The lighting commands come from RainyStudio (MIT).
- [rainy75-zmk](https://github.com/scholzri/rainy75-zmk) by scholzri (Apache-2.0), whose notes name the
  Rainy 75 lighting effects and explain its separate light switch. No code was copied.

**Controller**

- [8bitdo-ultimate2-linux](https://github.com/MiguelSanzBr/8bitdo-ultimate2-linux) by MiguelSanzBr (MIT), for the
  settings protocol, record layout and button codes of the Ultimate 2 family. The blank record in the tests comes
  from it too.
- [8bitdo](https://github.com/lemonxah/8bitdo) by lemonxah (MIT), a second implementation for the Ultimate 2 Wireless,
  used to check the first.
- [8bitdo-Linux-Software](https://github.com/ascendedent/8bitdo-Linux-Software) and
  [8bitdo-u2w-custom-firmware](https://github.com/ClosetPie107/8bitdo-u2w-custom-firmware), for device ids and
  facts about this model.
- [ucon](https://github.com/iitzrohan/ucon) by Rohan Thakur (MIT) and
  [deadband](https://github.com/broroeror/deadband) by broroeror (MIT), for the settings protocol and profile layout of
  the GameSir Cyclone 2. The stick curve table in `core/src/families/gamesir.rs` and the factory bytes in the tests
  come from Deadband; the places of PlayStation Bluetooth values come from ucon.
- [flystation](https://github.com/RockMonk/flystation) by RockMonk (MIT), for the report description of a Flydigi
  controller that one test uses.
- [gilrs](https://gitlab.com/gilrs-project/gilrs) (MIT or Apache-2.0), which reads controllers on Linux.

**Camera and microphone**

- [OBS Studio](https://obsproject.com) (GPL-2.0) does the picture and sound processing. Desktopus is not affiliated with it. The
  filter names, setting names and limits are facts taken from its public source. No code was copied.
- [obs-websocket](https://github.com/obsproject/obs-websocket) (GPL-2.0), for its protocol document. Desktopus's client was written from that document.
- [tungstenite](https://github.com/snapview/tungstenite-rs) (MIT or Apache-2.0), the WebSocket library.
- The ready-made looks are made from formulas in `ui/looks.js` and are not based on anyone's LUTs.

**Equalizer**

- [Equalizer APO](https://sourceforge.net/projects/equalizerapo/) by Jonas Thedering (GPL-2.0) does the work on
  the sound. The user installs it. Desktopus writes its documented text format and contains no code from it.
- [Peace](https://sourceforge.net/projects/peace-equalizer-apo-extension/) by Peter Verbeek. Desktopus reads its
  preset files. No code was copied.
- [Fletcher](https://github.com/andrewsalinas09/Fletcher) by Andrew Salinas (Apache-2.0), for the idea of level-matched
  blind tests, for measuring loudness with pink noise and ITU-R BS.1770 weighting, and for notes on Peace's files.
  Written anew for Desktopus.
- [RustyEQ](https://github.com/gelenmedya/rustyeq) by Özer Güzel (MIT) and
  [EQaura](https://github.com/AdityaTummuri/EQaura) by Aditya (MIT), for how to tell whether Equalizer APO is
  attached to an output. The filter values in `tests/biquad.json` were worked out separately and agree with RustyEQ's.
- The Audio EQ Cookbook by Robert Bristow-Johnson, for the filter formulas.
- [AutoEq](https://github.com/jaakkopasanen/AutoEq) by Jaakko Pasanen (MIT), whose text files can be imported.
  None of its data is included.

**Monitors**

- The AOC mark in `ui/brands.js` is a trademark of AOC. Its shapes come from
  [Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Aoc_international_logo.svg), where they count as public domain.
  It is only shown on the screen of a connected AOC monitor.
- [ddc-macos](https://github.com/haimgel/ddc-macos-rs) by Haim Gelfenbeyn and [ddc](https://github.com/arcnmx/ddc-rs) by arcnmx (both MIT),
  used as libraries on macOS.
- [ddc-winapi](https://github.com/arcnmx/ddc-winapi-rs) by arcnmx (MIT), which shows the Windows functions for monitors. No code was copied.
- [Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray) by Xander Frangos (MIT) and
  [MonitorControl](https://github.com/MonitorControl/MonitorControl) (MIT), for what they learned about waiting times, retries,
  unreliable setting lists and HDR. No code was copied.

**Website**

- The marks of Apple, Linux, Ubuntu, Debian and Fedora in `site/icons.json` come from [Simple Icons](https://github.com/simple-icons/simple-icons)
  (CC0). They are trademarks of their owners, and only show which download is for which system.

## Licence of the code tables and test data named above

The same MIT licence covers them all.

    MIT License

    Copyright (c) 2026 HarukaYamamoto0
    Copyright (c) 2026 Miguel Sanz (8bitdo-ultimate2-linux)
    Copyright (c) 2026 Rohan Thakur (ucon)
    Copyright (c) 2026 broroeror (deadband)
    Copyright (c) 2026 RockMonk (flystation)

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE.

## Window, 3D view and icon

- [iced](https://github.com/iced-rs/iced) by Héctor Ramón and its contributors (MIT) is the toolkit the window is made with. Its
  package `iced_tiny_skia` is in `native/vendor` with changes for smoother drawing and its own way to show a window on a Mac, and with its
  [licence](native/vendor/iced_tiny_skia/LICENSE).
- [tiny-skia](https://github.com/linebender/tiny-skia) (BSD-3-Clause) draws the shapes, and [cpal](https://github.com/RustAudio/cpal)
  (Apache-2.0) listens to microphones.
- [Onest](https://github.com/googlefonts/onest) (SIL Open Font License 1.1) is the typeface.
- [three.js](https://github.com/mrdoob/three.js) (MIT), in `ui/vendor` with its licence, drew the earlier window in `ui`. The device models and the octopus are Desktopus's own.
