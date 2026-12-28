# Make it yours, then share it

**This is a plan. Today you can share a device and its 3D model as a file. Sharing setups is not built yet.**

Your device can do more than its maker thought of. Desktopus should make it easy to try things, keep what is fun, and hand it to
someone who has the same device. A light show, a layout for one game, a sound, a set of buttons for editing video: whoever owns the
same device finds it there as a choice, tries it with one click and goes back with another.

## What can be shared

| Device | A setup can hold |
|---|---|
| Mouse | Button jobs, DPI stages and their colors, polling rate |
| Keyboard | Layers, macros, lighting |
| Controller | Button profiles, stick and trigger range, light mode |
| Monitor | Scenes |
| Camera and microphone | Looks and effects for OBS Studio |
| Sound | Equalizer presets |

A setup is a list of settings that Desktopus already knows. It names the device it is for, its author, and what it does in a sentence.

**Firmware is not among them.** Nobody can tell from the outside that a firmware file is harmless, and a bad one can end a device for
good. So a shared setup can never hold or start firmware, whoever made it. People who want custom firmware get it on a separate path with
[its own rules](firmware.md).

## How a setup is checked

In this order, on your own computer, every time a setup comes in. One failed check, and nothing of it is used.

1. **It is data.** Only the fields in the list above. An unknown field, a web address, a path or a program is refused, and so is a file that is too large.
2. **It fits your device.** The same model, and every value within the limits of that model.
3. **Macros are shown key by key.** This is the one part that could do harm: a macro types on your computer, so it could open a
   terminal and run a command. Desktopus shows everything it would press, warns about the Windows or Command key, Enter after typed text and
   long texts, and stores a macro only after you agree to that macro. "Use all" never includes them.
4. **You see it first.** What changes, from what to what.
5. **There is a way back.** A backup is saved before, every change is read back, and one click restores what you had.

A setup that comes with the app passes the same checks in the tests of its pull request, and a person reads it. That catches mistakes
and known tricks. It is no promise that a stranger means well, so Desktopus always says who a setup is from.

## Without a server

Setups travel like devices do: as a file you send to anyone, or as part of the app through a pull request in `core/setups`.
Desktopus shows the ones for your device on its page.
