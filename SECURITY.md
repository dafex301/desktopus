# Security

## Report a problem

Please do not open a public issue for a security hole. Use **Report a vulnerability** on the
[Security page](https://github.com/dafex301/desktopus/security) instead. Only the maintainer sees it. If that button is
missing, open an issue that says only that you found something, without details.

The newest version is the one that gets fixes.

## What the app can and cannot do

- It has no server, no account and no updater, and it does not use the internet. Its only network connection is to OBS on the
  same computer, when you ask for it. The OBS password is not saved.
- It runs without administrator rights.
- Its windows show only the app's own pages, and can only call the app's own commands.
- Device files, 3D models, equalizer presets and LUTs are data. They are checked when they come in, and none of them can run anything.
- Settings are saved before the first change. Firmware, bootloader and reset commands are not in the code.

## Is my download the real one?

Only the [releases of this repository](https://github.com/dafex301/desktopus/releases) are ours. GitHub builds them from the public
source, not somebody's own computer. `SHA256SUMS.txt` shows whether your file is complete. From version 0.1.1 on, GitHub also signs
where a file was built, which you can check with its [command line tool](https://cli.github.com):

```sh
gh attestation verify Desktopus.exe --repo dafex301/desktopus
```

## How harmful code is kept out

- Every contribution is a pull request, and only the maintainer can merge it.
- Checks run on each one: tests on three systems, a search for hidden characters, programs and internet addresses in the interface,
  and a comparison of every package with the list of [known security holes](https://osv.dev), which also runs weekly.
- Code from a pull request runs on GitHub without any right to change this repository.
- The exact version and checksum of every package is in `Cargo.lock`, and GitHub Actions are named by exact commit.
- The part of the build that runs other people's code cannot publish. The part that publishes runs none of it.

Checks find mistakes and simple tricks, not everything. The one that matters is a person who reads the change.
