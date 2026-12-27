# Tested devices

Devices that a person has used with Desktopus on a real desk. "Works" means that changing its settings was tested, "Reading works"
that only reading was. Nothing gets into this list because it should work.

| Device | Kind | State | Seen working | Not tried yet | Tested with |
|---|---|---|---|---|---|
| [WOBKEY Rainy 75](https://dafex301.github.io/desktopus/devices/wobkey-rainy-75/) | keyboard | Works | Read all four layers of keys<br>Change any key<br>Brightness, effect, speed and colour of the lighting<br>Store a macro and put the old ones back | Playing a stored macro<br>Changing settings over the USB cable | 2.4 GHz receiver, Windows 11 |
| [VortexSeries Ignix F7](https://dafex301.github.io/desktopus/devices/vortexseries-ignix-f7/) | mouse | Works | Read all settings and the battery<br>DPI values of each stage<br>Colours of the DPI stages<br>Polling rate<br>What each button does<br>Sleep time | Click delay | 2.4 GHz receiver, Windows 11 |
| [8BitDo Ultimate 2 Bluetooth](https://dafex301.github.io/desktopus/devices/8bitdo-ultimate-2-bluetooth/) | controller | Works | Read the profiles in the controller<br>Button mapping, including the four extra buttons<br>Stick range<br>Light modes<br>Live view of buttons and sticks | Trigger range<br>Vibration<br>Swap and invert options<br>Motion control | USB cable, Windows 11 |
| [AOC U27G4XM](https://dafex301.github.io/desktopus/devices/aoc-u27g4xm/) | monitor | Reading works | Read brightness, contrast, colour and input | Changing brightness, contrast, colour and input<br>Turning HDR on and off | DisplayPort, Windows 11 |
| [AOC 24G4](https://dafex301.github.io/desktopus/devices/aoc-24g4/) | monitor | Reading works | Read brightness, contrast, colour and input | Changing brightness, contrast, colour and input<br>Turning HDR on and off | Video cable, Windows 11 |
| [OBSBOT Meet 2](https://dafex301.github.io/desktopus/devices/obsbot-meet-2/) | camera | Reading works | Read exposure, focus and white balance | Changing the camera's settings<br>Colour looks through a real OBS Studio | USB cable, Windows 11 |
| [RØDE NT-USB Mini](https://dafex301.github.io/desktopus/devices/rode-nt-usb-mini/) | microphone | Reading works | Read level and mute | Changing level and mute<br>Effects through a real OBS Studio | USB cable, Windows 11 |
| [Focusrite Scarlett Solo 3rd Gen](https://dafex301.github.io/desktopus/devices/focusrite-scarlett-solo-3/) | audio interface | Recognised | Recognised and shown | Volume<br>Equalizer | USB cable, Windows 11 |

## Tested by PeriHub

These drivers come from [PeriHub](https://github.com/hex-dump/perihub), whose people tested them on real devices. Nobody has tried them in Desktopus yet.

- Artery W669 keyboard 2e3c c365
- Corsair HARPOON RGB (nothing can be changed)
- Corsair SCIMITAR ELITE WIRELESS SE (nothing can be changed)
- Corsair SCIMITAR RGB
- EVision RGB keyboard 320f 5064
- Logitech G213 Prodigy (nothing can be changed)
- Logitech G300
- Logitech G502 HERO
- Logitech G502 X Wireless
- Razer DeathAdder Chroma
- Razer DeathAdder Essential (2021)
- Razer DeathAdder V3 Pro (Wired)
- Razer DeathAdder V3 Pro (Wireless)
- Razer Huntsman V2 Tenkeyless
- Razer Naga Trinity
- Razer Tartarus V2
- SteelSeries Apex 3 TKL
- SteelSeries Apex Pro
- SteelSeries Rival 700 / Rival 710 (nothing can be changed)

## Waiting for a tester

Do you own one of these? Try it and [tell us](https://github.com/dafex301/desktopus/issues/new/choose), also when it does not work.

- 8BitDo Ultimate 2 Wireless: settings are built, but untested
- GameSir Cyclone 2: settings are built, but untested
- Microsoft Xbox Controller: live view of buttons and sticks
- Nintendo Switch Pro Controller: live view of buttons and sticks
- Sony DualSense Edge: live view of buttons and sticks
- Sony DualSense: live view of buttons and sticks
- Sony DualShock 4: live view of buttons and sticks

All 468 known devices with their USB ids are in [devices.md](devices.md), what each kind can do in [features.md](features.md).

Made from `site/tested.json`, like the website. Change it there, then run `node tools/site.mjs --docs`.
