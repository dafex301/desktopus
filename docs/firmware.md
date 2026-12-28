# Custom firmware

You bought the device, so what runs inside it should be your choice too. Replacing the maker's app is where Desktopus starts, not where
your freedom ends. **Custom firmware is welcome here**, as long as you know what you are getting into before anything is written.

**Today Desktopus cannot install firmware.** There is no code for it in the app. This page is the promise and the rules for when there is.

## What is the difference?

| | Settings, what Desktopus does today | Custom firmware |
|---|---|---|
| What changes | Values the device offers, such as DPI or a key | The program inside the device |
| What you gain | Everything the maker left open | Also what the maker left out, hid or broke |
| Fits | Many devices with the same protocol | One exact model, often one hardware revision |
| When it goes wrong | Put the backup back | The device may stop working |

It cannot change the hardware: the sensor, the radio and the chip stay what they are. Some devices only accept firmware signed by their maker.

## Can I go back?

This is the first thing you should know about any custom firmware, so each one gets exactly one of these labels:

| Label | Meaning |
|---|---|
| **Reversible** | A person went back to the maker's firmware on a real device, with a normal cable and written steps |
| **Recoverable with tools** | There is a way back that a person tried, but it needs opening the device or special hardware |
| **Permanent** | There is no way back |
| **Unknown** | Nobody has tried. Treat it as permanent |

We look for reversible first. Permanent is not forbidden, it is your device. But it is never a surprise: it says so before you start, in plain
words, and never only in the small print.

## The rules

1. **Never by itself.** Firmware is only written when you ask for it, for this one device. Never as part of an update, a setting or a preset.
2. **The risk comes first.** Before the start you see the label, what you lose, what can break, that it may end your warranty, and who tested
   it on which device. For anything that is not reversible, you confirm that separately.
3. **An exact match, or no.** Model, hardware revision, current firmware and the checksum of the file must all fit. If one of them cannot be
   read, the answer is no. A similar name or the same USB id is not enough.
4. **The way back is ready before the way in.** Where the device lets us read its firmware, it is saved and checked first. Many do not. Then
   you are told so, and where to get the maker's original.
5. **Checked afterwards.** What was written is read back where the device allows it. Where it does not, you are told that too.
6. **Open source only.** People must be able to read what they put into their device. A ready file must be one that can be built from that source.
7. **Nothing of the maker's.** No firmware of a maker in this repository, whole or changed. A patch holds only the differences, and you bring
   the original yourself.
8. **Apart from everything else.** Settings pages never contain firmware commands. Neither do device files, 3D models and shared setups:
   opening somebody's file can never write firmware.

## How we get there

1. **Know and point.** Show the firmware version, and tell you when an open firmware for exactly your device exists, with its label and a
   link to its own guide. Desktopus writes nothing.
2. **Devices that are made for it.** Keyboards with [QMK](https://qmk.fm) or [ZMK](https://zmk.dev) and a documented way back.
3. **Patches for a maker's firmware.** One model and one version at a time, and marked as experimental.

Each step waits until the one before works on real devices. There is no date.

## What others have done

These are independent projects, not part of Desktopus, and we have not tried them. Read their own warnings first.

- [rainy75-zmk](https://github.com/scholzri/rainy75-zmk): open firmware for the WOBKEY Rainy 75 Pro. You gain an open keyboard, and lose VIA and the
  2.4 GHz receiver. It has a recovery guide, but a bad flash can need special hardware.
- [MPG-322URX-S23](https://github.com/bufaritza-pixel/MPG-322URX-S23): a changed firmware for one MSI monitor that opens settings its menu did not
  show. Tested by its author on one monitor. The way back has not been tried.

## Help

You know an open firmware for a device, or went back to the original after trying one? [Open an issue](https://github.com/dafex301/desktopus/issues/new/choose)
and tell us the exact model, the hardware revision, both firmware versions, how you went back, and what did not work.
**A tested way back is the most useful thing you can add.**

Do not try firmware commands on a device to find out what they do. Work only on a device you own and can afford to lose.
