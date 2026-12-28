# Security

## Report a problem

Please do not open a public issue for a security hole. Use **Report a vulnerability** on the
[Security page](https://github.com/dafex301/desktopus/security) instead. Only the maintainer sees it. If that button is
missing, open an issue that says only that you found something, without details.

The newest version is the one that gets fixes.

## What the app can and cannot do

- It has no server and no account. It uses the internet only for updates, see below. Its only other network connection is to OBS on
  the same computer, when you ask for it. The OBS password is not saved.
- It runs without administrator rights.
- Its windows show only the app's own pages, and can only call the app's own commands.
- Device files, 3D models, equalizer presets and LUTs are data. They are checked when they come in, and none of them can run anything.
- A device file can only choose among the protocols that are built into the app, for one product. It cannot say which bytes to send.
- A device file for a device you already have is taken only after you say so. It can be removed in the settings.
- A device file that did not come with the app starts locked: nothing on the device changes until you press Allow, and a changed file asks again.
- Settings are saved before the first change. Firmware, bootloader and reset commands are not in the code.
  Should that change for people who want custom firmware, [these rules](docs/firmware.md) apply. No device file or shared file will ever be able to start it.

## Files from others, and AI assistants

Take files only from people you trust, as with any file. The checks above mean that a bad one cannot run a program or send firmware. It can
still be wrong, for example show a key in the wrong place. The backup from before the first change brings your settings back.

**Copy for your AI** puts a text on your clipboard, and nothing else happens until you paste it somewhere. The assistant is yours: it runs
with the rights you give it, and Desktopus cannot watch it. What it is told to do is in [docs/ai-guide.md](docs/ai-guide.md). The commands of
the app have no way to say Allow in your place. A program that runs as you could still change the files of the app, so read what your
assistant wants to do.

## Updates

From version 0.1.1 on, the app looks shortly after its start and then once a day whether there is a newer version. It reads
`latest.json`, a small file in the newest release on GitHub with its version, what is new, and the size and checksum of each download.

- **What GitHub sees:** what every web request shows, above all your IP address. The app adds nothing about you, your computer or your devices.
- **You can turn it off** in the settings. Then it asks only when you press the button.
- **Where it comes from:** only from the releases of this repository, over https. The address is fixed in the app, not read from the file.
- **What is checked:** the downloaded file must have the size and the SHA-256 checksum in `latest.json`, which the build on GitHub writes.
  Otherwise it is not used.
- **What is replaced:** the program. Your settings and backups stay, and it needs no administrator rights.
- **Linux packages** only tell you and open the page of the release. You install them yourself.

The files are not signed with a certificate of ours yet. So an update is as safe as this repository and the GitHub account of the
maintainer: whoever could publish a release here could also publish an update. A new release stays a draft until the maintainer publishes it.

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
- The checks also fail when a change adds a package from anywhere but crates.io, a script that runs while building, a link to outside of the
  repository, a new workflow, or more rights for one. New versions of packages wait a week before they are proposed.
- Code from a pull request runs on GitHub without any right to change this repository.
- The exact version and checksum of every package is in `Cargo.lock`, and GitHub Actions are named by exact commit.
- The part of the build that runs other people's code cannot publish. The part that publishes runs none of it.

A pull request can change the checks too, so a green mark alone proves nothing. Checks find mistakes and simple tricks, not everything. The one
that matters is a person who reads the change. For that person: read it on GitHub first. Do not build it, and do not open its branch with an
AI assistant, before you have read it. That holds most of all for `.github`, `build.rs`, `Cargo.lock`, `tests`, `AGENTS.md` and `docs/ai-guide.md`.
