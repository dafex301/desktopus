# Changelog

What is new for people who use Desktopus. The entry of a version is also the text the app shows under "What's new", so it holds
only headings (three #) and bullets. New lines go under "Unreleased", and `node tools/version.mjs 0.2.0` gives them their number.

## 0.1.5 - 2027-01-02

### New

- A MacBook is now one device, with its own 3D model and the level and mute of its built-in microphone.
- On a Mac, the live picture of an external camera, and the level and mute of a microphone.

### Better

- The picture of a camera stays in view while you change its look, color or settings.
- On a Mac, the window and the 3D view move smoothly, also on a Retina screen. While nothing moves, Desktopus hardly uses the processor.
- The icon in the menu bar of a Mac is white or black, like the ones beside it.
- The guide for your AI assistant now also leads to usb-rea when nobody knows your device yet.

### Fixed

- On a Mac, inner parts of the computer such as als-temp and cma are no longer offered as devices.
- On a Mac, Desktopus can ask for the camera and the microphone. Before, macOS refused without a question.
- On Linux, a package for notifications with two known security holes was replaced by its fixed version.

## 0.1.4 - 2026-12-28

### New

- Copy for your AI: a device that is not available yet can be added by your own AI assistant, right on your computer: copy the text, paste it there. It works best for VIA keyboards and relatives of devices Desktopus knows.
- Customize, at the top of every device: for when you want more than its settings. Copy a text for your AI assistant, or open the guide and build it yourself.
- The program answers commands in a terminal, for example "Desktopus scan". "Desktopus help" lists them.
- The settings list the device files you added, and remove them.

### Safer

- A file for a device you already have no longer takes its place silently. Desktopus asks which one you want.
- Allowing changes to an added device counts for that file only. Another file asks again.
- Device files may hold only plain, short text.

## 0.1.3 - 2026-12-28

### Better

- The panel over the tray icon keeps its size when you choose another device. Its settings appear softly, and the button under them stays in place.
- On a Mac, the panel hangs right under its icon in the menu bar, also on a Retina screen, with round corners.
- That panel now has no sliders. What you prepared in the window is one click away: lights, scenes, equalizer presets, DPI. Your own come first.
- The scenes of a monitor show a picture as the monitor would show it, instead of plain colors.
- While HDR is on, what an AOC monitor locks can no longer be moved. Other monitors lock only what they turn out to keep.

### Fixed

- Turning HDR on or off no longer says that the monitor does not answer. Desktopus waits until it is back.
- Brightness, color or an effect now turn a keyboard's light on when it was off. Before, nothing happened.
- Linux: a package with a known security hole is updated, and gone where there was no update.

## 0.1.2 - 2026-12-27

### Better

- Your devices are there as soon as the window opens. Before, it stayed empty for five seconds or more.
- A mouse that takes a while to answer no longer holds up the keyboard, the controller and the rest.
- A device that you use both with its cable and with its receiver is no longer shown twice.

## 0.1.1 - 2026-12-27

### New

- Automatic updates: Desktopus looks for a newer version when it starts and once a day. On Windows and Mac it also fetches and installs it, on Linux it tells you. You can turn this off in the settings.
- The whole window is now drawn by Desktopus itself, without a browser engine inside. It opens faster and needs much less memory.
- Monitors: a guide with test pictures helps you calibrate brightness, contrast and color.
- Monitors: turn HDR on and off (Windows).
- Share a device as one file, with its settings page and its 3D model. Others open the file and it works, without waiting for a new version.
- Keyboards: record and store macros.
- A message when the battery of a device gets low.
- Settings: save everything to one file for another computer, start over, or save a report for somebody who helps you.
- The window comes back where you left it, and devices show up as soon as you plug them in.
- An installer for Windows. The single program file is still there for people who prefer it.
- First downloads for Mac and Linux. They are new, so please tell us how they work for you.

### Better

- Ignix F7: buttons, sleep time and the colors of the DPI stages work on the real mouse, also on its cable.
- Rainy 75: macros are stored the way the real keyboard needs it.
- The mouse is read less often, which saves its battery.
- Linux: the device permissions no longer let other programs read what you type.

### Good to know

- Version 0.1.0 cannot update itself. Install this one by hand once, the next ones come by themselves.

## 0.1.0 - 2026-12-25

- The first version: one small app for the mouse, keyboard, controller, monitors, camera, microphone and sound on your desk.
- For Windows 10 and 11, as one file that needs no installation.
- A backup is saved before the first change to a device, and the app asks before it changes something nobody has tried yet.
