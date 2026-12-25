# StarVizion

Live overlays for simulator pilots, on the desktop and in VR: where your stick, throttle and
pedals sit right now, which buttons are held, and whatever game data you choose to show.
Built for pilots flying springless HOTAS or HOSAS setups in a headset, who can feel neither a centre
nor an end stop and cannot see their own hands.

StarVizion is read-only. It never sends, intercepts or remaps input, never touches the game's
files, and never interacts with the game process.

StarVizion is a standalone application for Windows and Linux, written in Rust. It is not tied to
any one game: controller visualization works whatever you are playing.

**Status:** scaffold; building toward the first runnable prototype, 0.01 (December 2026). Elite Intel 1.2 has shipped; the Elite Intel 2.0 integration ([D4](docs/DECISIONS.md#d4-elite-intel-is-a-bundled-plugin-elite-intel-20-integrates)) follows.

## Standalone, with plugins

StarVizion is useful straight after installing it, with no other software: build Vizlets showing
your controllers' live state, group them into HoloFrames and show them on the desktop or in VR.

Everything beyond that comes in through **providers**: a provider announces the fields it offers
and streams their values, and Vizlets bind to them like any controller axis. Any developer can write
one against [`starvizion-provider-api`](crates/provider-api), to bring data from any game or tool
into StarVizion.

A third-party plugin is a single `.svplugin` file: a WebAssembly component plus a manifest. Write it
in Rust ([D15](docs/DECISIONS.md#d15-rust-is-the-plugin-language-python-is-not-supported-in-the-first-release)).
The same file runs on Windows and Linux. Users add it from the StarVizion UI and approve what it
asks to access. Its Vizlet templates then appear in the Template Library, ready to use. Plugins send
data and cards, and StarVizion draws them on the desktop and in VR. See
[D8](docs/DECISIONS.md#d8-third-party-plugins-are-webassembly-components-starvizion-renders-their-cards).

**Elite Intel** integration is a first-party plugin for Elite Intel 2.0, built as a `.svplugin` in the same sandbox
as any third-party plugin and shipped with StarVizion already installed. It stays idle until Elite Intel is running
([D12](docs/DECISIONS.md#d12-our-game-data-overlays-are-plugins-hardware-visualization-is-built-in)). Neither app needs the other: some pilots will run only one of them.

## Layout

| Path | What it is |
|---|---|
| `crates/starvizion` | The application: wires everything together and hosts the editor |
| `crates/model` | Vizlets, NeuroNodes, HoloFrames, and the database they are saved in |
| `crates/starcalc` | The StarCalc expression language |
| `crates/input` | Controllers (SDL3 joystick API), mouse, and opt-in keyboard capture, published as Signals |
| `crates/render` | Composes a frame and presents it on the desktop |
| `crates/youtube` | YouTube live chat as a built-in data source: chat lines, Super Chats and memberships ([D31](docs/DECISIONS.md#d31-youtube-live-chat-is-built-in-like-controller-input)) |
| `crates/provider-api` | The public API for providers and plugins |
| `plugins/elite-intel` | The bundled Elite Intel plugin |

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

Install `cmake` and a C compiler (`gcc` or `clang`) from your distribution. Nothing else: SDL is built without its
window system, so no X11 or Wayland headers are needed.

Rust 1.95 or newer is needed (eframe and egui-snarl require it). RustRover picks up the shared run configurations in
`.run/`: **Run starvizion**, **Test StarVizion** and **Signals example**.

To check controller input on its own: `cargo run -p starvizion-input --example signals` prints every device and every
change; Ctrl+C stops it.

To check YouTube chat on its own: `YOUTUBE_API_KEY=… cargo run -p starvizion-youtube --example chat -- <stream address>`
prints the chat as StarVizion reads it.

## Built with

Rust; [egui](https://github.com/emilk/egui) through eframe for the UI, [wgpu](https://wgpu.rs) for the main window on Linux,
and OpenGL for the main window on Windows and for every Vizlet window
([D32](docs/DECISIONS.md#d32-opengl-on-windows-one-window-per-vizlet),
[D47](docs/DECISIONS.md#d47-vizlet-windows-are-drawn-outside-eframe-on-starvizions-own-event-loop)),
[egui-snarl](https://github.com/zakarumych/egui-snarl) for the node-graph editor, and
[SDL3](https://wiki.libsdl.org/SDL3/CategoryJoystick)'s joystick API (the `sdl3` crate) for controllers. Why:
[D20 and D21](docs/DECISIONS.md#d20-controllers-are-read-through-sdl3s-joystick-layer).

## Platforms

Windows and Linux. Installers: a setup `.exe` on Windows, `.deb` and `.rpm` on Linux.

## Design

The product design lives in [`docs/`](docs), starting at [docs/overview.md](docs/overview.md).
Why StarVizion is shaped this way is in [docs/DECISIONS.md](docs/DECISIONS.md).

The design was first written while StarVizion was planned as a feature inside Elite Intel. It has
been carried over here and revised for StarVizion as a standalone application; the Elite Intel
repository's `docs/02-features/starvizion/` copy is historical.

## Licence

Copyright (C) 2026 SudoKrondor, DawnTreader.

StarVizion is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License](LICENSE) as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version. It is distributed in the hope that it will be useful, but
WITHOUT ANY WARRANTY, without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.

Plugins are not bound by the GPL. Plugin authors ship their own plugins, not StarVizion, and may license them however
they choose, even though a plugin contains the StarVizion plugin interface it was built against. See
[LICENSE-PLUGIN-EXCEPTION](LICENSE-PLUGIN-EXCEPTION).

Third-party components keep their own licences. The installers must ship their licence notices with StarVizion, among them the bundled fonts
(SIL Open Font License and the Ubuntu Font Licence), `option-ext` (MPL-2.0, the licence it is used under) and
`aws-lc-sys` (code-integrity review, 2026-12-12).
