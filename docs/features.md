# What works, and how well it was tested

"Tested" means that a person saw it work on the real device. Everything else is marked, here and in the app.

## Devices

| Device | Read settings | Change settings |
|---|---|---|
| VortexSeries Ignix F7 (2.4 GHz) | Tested | DPI values, stage colours, polling rate, buttons and sleep time tested; click delay built, not yet tested on hardware |
| WOBKEY Rainy 75 (2.4 GHz, cable) | Tested on 2.4 GHz | Keys and lighting tested on 2.4 GHz |
| Other VIA keyboards | Import the VIA JSON file | Import the VIA JSON file |
| Other mice on the same 1d57 receiver | Read only | No |
| 8BitDo Ultimate 2 Bluetooth (USB cable) | Tested | Buttons, stick range and light modes tested; triggers, vibration, swap options and motion control built, not yet tested on hardware |
| 8BitDo Ultimate 2 Bluetooth (2.4 GHz receiver) | Live buttons and sticks only, not yet tested on hardware | No, use the cable |
| 8BitDo Ultimate 2 Wireless (cable, receiver) | Built from other projects' research, not yet tested | Buttons, sticks, triggers, vibration, options, motion and light modes built, not yet tested |
| GameSir Cyclone 2 (cable, receiver) | Built from other projects' research, not yet tested | Buttons, sticks, stick curves, triggers, vibration, options, polling rate and light effect built, not yet tested |
| Any other controller | Live buttons and sticks only | No |
| About 450 models from Logitech, Razer, Corsair, SteelSeries, ASUS and others, through [PeriHub](https://github.com/hex-dump/perihub)'s drivers (Windows and Linux) | Not tested in Desktopus; tested in PeriHub on a few | Where PeriHub allows it and the settings can be read back. Desktopus asks first on models PeriHub calls experimental |

The full list is in [docs/devices.md](devices.md).

## Monitors

Any monitor that supports DDC/CI, the control channel in the video cable. No device file is needed.

| System | State |
|---|---|
| Windows | Reading tested on an AOC 24G4 and U27G4XM. Changing works on simulated monitors, not yet tried on a real one |
| Windows laptop panels | Brightness only, not yet tested |
| Linux | Tests pass, not yet tried with a monitor. Needs the `i2c-dev` module and [packaging/71-desktopus-monitors.rules](../packaging/71-desktopus-monitors.rules) |
| macOS | Uses [ddc-macos](https://github.com/haimgel/ddc-macos-rs), nobody has run it yet |

If a monitor does not answer, switch on DDC/CI in its own menu. Windows can only
reach monitors that are part of the desktop.

## What it does

- Scans USB devices and says which ones it can set up.
- Mouse: a drawing where you pick a button and choose its job, DPI stages with colours, polling rate,
  sleep time, click delay and battery.
- Keyboard: remaps any key on every layer, including combinations such as Ctrl+C and the maker's own keys. Rainy 75: lighting with ready-made looks, plus your own.
- Macros: record keys, with your own pauses if you like, and give them to a key. They are stored in the device, so they work without Desktopus.
  For VIA keyboards from protocol 11 (16 macros, also text). Storing one and putting the old ones back works on a real Rainy 75. Playing one is not yet tried.
  Not for the Ignix F7: it ignores the way in which similar mice store macros. Its buttons can press a keyboard shortcut.
- Controller: a drawing that lights up what you press and moves its sticks live, three profiles with button mapping (including the four extra buttons), stick and
  trigger range, vibration, swap and invert options, motion control and light modes.
- Monitors: HDR on and off (Windows), brightness (also for all monitors at once), contrast, sharpness, colour preset, red, green and blue, volume, mute and input,
  as far as the monitor has them. Ready-made scenes, your own scenes, a before and after comparison, and a note when the monitor refuses a change.
- Asks before it switches a monitor to another input, and switches back after 15 seconds unless you confirm.
- Speakers and headphones: an equalizer with presets for each output, a curve you can drag, volume, and a
  comparison at equal loudness, also as a blind test. Works on Windows, through Equalizer APO. See below.
- Camera: colour looks, your own .cube LUTs, colour correction and sharpening with a live preview, sent to OBS Studio. Plus the camera's own
  standard settings, such as exposure, focus and white balance.
- Microphone: level, mute and meter, and effects in OBS Studio: noise suppression, noise gate, equalizer, compressor, gain and limiter.
- MacBook: the keyboard light, the built-in camera and the built-in microphone, together on one page. See below.
- Shows the battery of connected Bluetooth devices when Windows knows it.
- Tells you once when the battery of a mouse or Bluetooth device is at 20%, while it runs in the tray. You can switch this off in Settings.
- Remembers the settings of a mouse, because many mice stop moving for a moment while they are read. "Read it again" under "About this device" asks the mouse.
- Saves a backup before the first change, before each change of a macro, and again when the last one is older than 10 minutes. Reads every change back, and can restore a backup.
- Imports device files, including existing VIA keyboard files.
- Saves a report for an unknown device so support can be added.
- Closing the window keeps it in the tray. The tray menu can start it at login.

## Cameras and microphones

OBS Studio 28 or newer does the picture and sound processing. In OBS, turn on Tools > WebSocket Server Settings >
Enable WebSocket server, then connect on the camera or microphone page. Desktopus talks to OBS on this computer only and
does not store its password. It adds filters whose names start with "Desktopus" ("Setel" in older versions) and leaves all others alone.

- Other apps get the camera look through the OBS virtual camera, which Desktopus can start and stop.
- Microphone effects are in OBS recordings and streams only. Other apps need a virtual audio cable, which Desktopus does not install.
- The preview comes close to OBS, but is not exactly the same. It starts only when you click, and nothing is recorded.
- Camera settings go through the system's standard interfaces, never through vendor commands or firmware. Desktopus saves the original
  values before its first change and can put them back.

| Part | Windows | Linux | macOS |
|---|---|---|---|
| OBS looks and effects | Tested against a simulated OBS, not yet a real one | Same | Same |
| Camera's own settings | Reading tested on an OBSBOT Meet 2, changing only on a simulated camera | Never tried on a camera | No. macOS steers exposure, focus and white balance itself |
| Microphone level and mute | Reading tested, changing only on a simulated one | No | Tested on the microphone of a MacBook Pro |
| Preview in Desktopus | Not tried in the app with a real device | No | The camera of a MacBook Pro gives pictures. Not yet looked at in the app |

## MacBook

A MacBook is one device in the list, with everything that is built into it. Tested on a MacBook Pro 14-inch (M4 Pro, 2024).
Other MacBooks should work too, but nobody has tried one, and they show a plain body.

| Part | What you can set | State |
|---|---|---|
| Keyboard light | Brightness, whether it follows the room, and when it goes out | Changing and putting back tested |
| Camera | Looks and colors, for other apps through OBS | Pictures tested, OBS only simulated |
| Microphone | Level and mute, and effects in OBS | Level and mute tested, OBS only simulated |

- Apple has no official way for apps to change the keyboard light. Desktopus uses CoreBrightness, a private part of macOS. An update of
  macOS can change or remove it, so Desktopus asks before the first change, saves your settings first, and hides the tab when that part is
  not as expected.
- macOS offers no exposure, focus or white balance for the built-in camera. Center Stage, Portrait and Studio Light belong to each app: you
  find them in the video menu of the menu bar while that app uses the camera.
- macOS asks for the camera and the microphone the first time you test them.
- Parts such as `als-temp` (the temperature sensor beside the light sensor) and `cma` also look like USB devices to a program. They have
  nothing to set, so Desktopus does not list them.

## Equalizer

Desktopus does not change the sound itself. [Equalizer APO](https://sourceforge.net/projects/equalizerapo/), a free
program you install yourself, does that, and it has to be set up for your output in its Device Selector.
Desktopus says so when it is not.

- After you click "Use Desktopus's equalizer", Desktopus saves a copy of Equalizer APO's `config.txt`, adds the line
  `Include: desktopus.txt` and writes its settings to `desktopus.txt`. A line for `setel.txt` from an older version is replaced. "Undo Desktopus's changes" puts `config.txt` back.
- If you use Peace, you choose which of the two is active. Desktopus puts a `#` before the line of the other one
  and never changes Peace's files.
- It imports AutoEq's ParametricEQ files, Equalizer APO text and Peace presets, and says what it could not copy.
  No headphone measurements are included.
- Tested on a copy of a real config folder. Nobody has listened to it through Desktopus yet.
- On Linux and macOS there is no equalizer yet.
