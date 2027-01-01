# StarVizion

**Animate anything live.** StarVizion turns live data into animated windows called **Vizlets**: your stick and
throttle, your stream chat, your game's data. Add them to your stream in OBS, float them over your game, or bring them
into VR.

It is for streamers, gamers and sim pilots, on Windows and Linux. It is not tied to any game, and you don't need to
play one. It works alongside OBS and does not replace it: StarVizion makes the animated windows, OBS streams them.

StarVizion only watches. It never sends, intercepts or remaps input, never touches a game's files or memory, and never
interacts with the game process.

**Status:** version 0.5, in very active development. Until a first version is on the [download page](#download), you can
[build it](#building). When 0.5 is complete it goes to testers in our [Matrix chat](https://app.element.io/#/room/#krondor:matrix.org), and once
it is stable it becomes 1.0, the first public release
([D84](docs/DECISIONS.md#d84-everything-is-in-05-and-05-becomes-10)).

## Download

From the [Releases page](https://github.com/SudoKrondor/StarVizion/releases). One marked **Pre-release** is a beta. How to
install it is on the page of each release.

- **Windows:** `StarVizion-Setup.exe`. It installs for one user, without an administrator. It has no paid certificate, so
  Windows warns about it: click **More info**, then **Run anyway**. Smart App Control, where it is on, can block it with
  no way round.
- **Linux:** `StarVizion-x86_64.AppImage`. It is one file for every distribution from 2022 or later. Make it executable
  and open it.

StarVizion looks for a new version when it starts, and shows it in the top bar. **Update and restart** downloads it, checks
its signature and puts it in place of the old one. In Settings you can turn that off, or choose whether betas are offered
too. Version 0.5.0 cannot do this yet, so install the one after it by hand.

## What it does

| | |
|---|---|
| **Working now** | Controllers: axes and buttons of sticks, throttles and pedals. YouTube live chat, Super Chats and memberships. Twitch chat, cheers, subscriptions, follows and raids, and both chats as one. The node editor, shapes and text, movement and effects, formulas, and your own library of parts. Export and import, and backups. |
| **On the way to 1.0** | More effects, such as blur, gradients and blending. Ready-made Vizlet templates. HoloFrames, which group Vizlets. |
| **Planned** | Plugins for other games and apps, and the Elite Intel plugin. Keyboard and mouse as input. VR on Linux. |
| **Ideas for later** | V-Tuber avatars. Controlling OBS. |

What is built and what is next, slice by slice, is in the [refactor brief](docs/build-plan/refactor.md).

## Where a Vizlet can go

A Vizlet is a frameless, see-through window of its own.

- **OBS:** capture it as a source like any other. On Linux, turn on **Capture window** for that Vizlet first.
- **Over a game:** it stays on top in borderless or windowed mode, and with **Click-through** on, the mouse goes to the
  game. In exclusive fullscreen, put it on a second monitor.
- **VR, on Windows:** bring it into the headset with [Desktop+](https://github.com/elvissteinjr/DesktopPlus). VR on
  Linux is not in the first release.

More in [Vizlet windows, VR and streaming](docs/vr-overlay.md).

## How a Vizlet is built

You build a Vizlet by connecting nodes in the editor:

| Node | What it is |
|---|---|
| **Device** | A controller, with its axes and buttons |
| **Plugin** | Data from a program or service, such as YouTube chat |
| **Engram** | A shape or a text, and its look |
| **Kinesis** | Where a drawing sits and how it moves: position, rotation, scale, transitions, animations |
| **Glia** | Effects, such as opacity and drop shadow |
| **Synapse** | Where these meet, and live data changes the drawing |
| **Vizlet** | The window it all ends up in, one drawing on top of another |

For full control, almost any setting can be a formula in **StarCalc**, StarVizion's expression language. See
[Vizlets and the node system](docs/vizlet-and-node-system.md) and [StarCalc](docs/starcalc-expression-engine.md).

## Plugins

Controllers and stream chat are built in. Game data is meant to come from plugins, and any developer will be
able to write one, under any licence. A plugin sends data, and StarVizion draws it.

**There is nothing to build against yet.** Plugins cannot be loaded, and
[`starvizion-provider-api`](crates/provider-api) is a draft. The plan is one WebAssembly file that runs on Windows and
Linux and gets only the access the user approves
([D8](docs/DECISIONS.md#d8-third-party-plugins-are-webassembly-components-starvizion-renders-their-cards)). See
[Plugin development](docs/plugin-development.md).

The first will be for [Elite Intel](https://github.com/SudoKrondor/EliteIntel), our voice AI co-pilot for Elite
Dangerous. It will ship with StarVizion and stay idle until Elite Intel runs. Neither app needs the other.

## Layout

| Path | What it is |
|---|---|
| `crates/starvizion` | The application: the editor, the library and the Vizlet windows |
| `crates/model` | Vizlets and their nodes, and the SQLite database they are saved in |
| `crates/starcalc` | The StarCalc expression language |
| `crates/input` | Controllers, through SDL3's joystick API |
| `crates/render` | Turns shapes, looks and effects into what a Vizlet window draws |
| `crates/sound` | Reads sound files and plays them |
| `crates/streaming` | What the streaming plugins share: how events are kept, timed and described; and the chats of both as one |
| `crates/twitch` | Twitch: chat, cheers, subscriptions, follows and raids ([D111](docs/DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event)) |
| `crates/youtube` | YouTube live chat ([D31](docs/DECISIONS.md#d31-youtube-live-chat-is-built-in-like-controller-input)) |
| `crates/install-count` | Counts this installation once a day, by its version and operating system ([D119](docs/DECISIONS.md#d119-starvizion-counts-its-installations)) |
| `crates/updates` | Looks for a new version, downloads and checks it, and puts it in place ([D114](docs/DECISIONS.md#d114-packages-releases-and-updates)) |
| `crates/provider-api` | The API for plugins, a draft |
| `plugins/elite-intel` | The Elite Intel plugin, a placeholder so far |
| `packaging` | What makes the setup for Windows and the AppImage ([Making a release](#making-a-release)) |
| `assets/icon` | The icons of StarVizion and of a Vizlet's window |

## Building

Install Rust with [rustup](https://rustup.rs), then:

```bash
cargo build             # debug build of the app
cargo run               # run it
cargo test --workspace  # all tests
```

The first build compiles SDL3 from source and links it into StarVizion (the `sdl3-sys` crate), so there is no SDL
to install and no `SDL3.dll` to ship. It needs **cmake** and a **C compiler** on your PATH.

**Windows**

1. Install the Visual Studio C++ build tools (the "Desktop development with C++" workload), which Rust already uses.
2. Install CMake on its own: `winget install Kitware.CMake`, or the installer from [cmake.org](https://cmake.org/download/)
   with "Add CMake to the system PATH" ticked. The copy that ships with Visual Studio is only on PATH inside a
   Developer Command Prompt, so builds from RustRover or a plain terminal do not find it.
3. With Visual Studio 2026, CMake must be **4.2 or newer** (the first version with the `Visual Studio 18 2026`
   generator). Check with `cmake --version`.
4. Restart RustRover (or your terminal) after installing, so it picks up the new PATH.

If CMake is missing, the build stops in `sdl3-sys` with `failed to execute command: program not found` /
`is cmake not installed?`.

**Linux**

Install `cmake`, a C compiler (`gcc` or `clang`), `pkg-config` and the headers of ALSA (`libasound2-dev` on Debian and
Ubuntu, `alsa-lib-devel` on Fedora) and libudev (`libudev-dev`, `systemd-devel`) from your distribution. Without
libudev's, StarVizion still builds, but SDL finds controllers in another way. SDL is built without its window system, so
no X11 or Wayland headers are needed.

Rust 1.95 or newer is needed (eframe and egui-snarl require it). RustRover picks up the shared run configurations in
`.run/`: **Run starvizion**, **Test StarVizion** and **Signals example**.

To check controller input on its own: `cargo run -p starvizion-input --example signals` prints every device and every
change; Ctrl+C stops it.

To check YouTube chat on its own: `YOUTUBE_API_KEY=… cargo run -p starvizion-youtube --example chat -- <stream address>`
prints the chat as StarVizion reads it.

## Making a release

Only a tag makes files for users ([D114](docs/DECISIONS.md#d114-packages-releases-and-updates)). Everything else only
builds and tests.

1. Set `version` in `Cargo.toml`, and write what is new in `packaging/release-notes.md`, whose first line names the same
   version. Everything above "## Install it on Windows" is also shown in StarVizion, under **What is new**. Commit and push
   both.
2. Make and push the tag, such as `v-0.5.0`. [`release.yml`](.github/workflows/release.yml) runs all checks, builds the
   setup and the AppImage, signs them and publishes them as a pre-release. If a step fails, nothing is published.
3. Install it and try it, and also update to it from the version before. If it works, edit the release on GitHub: take
   **Set as a pre-release** off and tick **Set as the latest release**.

The files are signed with [minisign](https://jedisct1.github.io/minisign/). The public key is
`packaging/update-key.pub`; the private one is the secret `UPDATE_KEY` of the GitHub environment `release`.

To make the AppImage on your own computer, with `jq` and `cargo-about` installed:

```bash
cargo build --release
mkdir -p dist
packaging/notices.sh dist/THIRD-PARTY-LICENCES.txt
packaging/appimage.sh target/release/starvizion dist/THIRD-PARTY-LICENCES.txt dist/StarVizion-x86_64.AppImage
```

One made like this runs only on distributions as new as yours.

## Built with

Rust, [egui](https://github.com/emilk/egui) through eframe for the interface,
[egui-snarl](https://github.com/zakarumych/egui-snarl) for the node editor,
[SDL3](https://wiki.libsdl.org/SDL3/CategoryJoystick) for controllers and SQLite for storage. The main window draws with
[wgpu](https://wgpu.rs) on Linux and OpenGL on Windows; every Vizlet window draws with OpenGL. On Linux, windows open
through XWayland where it is available, because Wayland gives a window no way to stay on top or place itself
([D52](docs/DECISIONS.md#d52-on-linux-windows-open-through-xwayland-an-always-on-top-overlay-has-no-window-manager)).

## Documentation

- [Overview](docs/overview.md): the product design, and a map of the other documents
- [Decisions](docs/DECISIONS.md): why StarVizion is shaped this way
- [Build plan](docs/build-plan/README.md) and [roadmap](docs/roadmap.md): what is next, and what comes later
- [Coding standard](docs/CODING_STANDARD.md): read it before you change code

## Licence

Copyright (C) 2026 SudoKrondor, DawnTreader.

StarVizion is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License](LICENSE) as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version. It is distributed in the hope that it will be useful, but
WITHOUT ANY WARRANTY, without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.

Plugins are not bound by the GPL. Plugin authors ship their own plugins, not StarVizion, and may license them however
they choose, even though a plugin contains the StarVizion plugin interface it was built against. See
[LICENSE-PLUGIN-EXCEPTION](LICENSE-PLUGIN-EXCEPTION).

Third-party components keep their own licences. Each package has their notices in `THIRD-PARTY-LICENCES.txt`, which
`packaging/notices.sh` writes; on Linux it is inside the AppImage, in `usr/share/doc/starvizion`. The licences StarVizion
may contain are listed in `packaging/about.toml`.
