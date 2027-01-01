# StarVizion — Overview

**Product:** StarVizion, a standalone application for Windows and Linux, written in Rust (see [Decisions](DECISIONS.md))
**Status:** Design consolidated from prior planning; not yet built. An earlier prototype explored some of these ideas but was never wired into a finished, user-facing state — this specification is a fresh design target, not a description of that prototype.

---

## Purpose

StarVizion lets pilots and players of any game create, arrange, and display live hardware-input visualization overlays on their desktop or in VR — without touching the game, without remapping inputs, and without adding any latency to their control chain.

StarVizion is its own application, not a feature of another one. It needs no other software to be useful: controller visualization works straight after install, whatever game is running. Game data and extra Vizlet content come in through plugins and providers built against the public [`starvizion-provider-api`](../crates/provider-api), which any developer can write against. Elite Intel 2.0 integrates through one such plugin, bundled with StarVizion and idle unless Elite Intel is running; StarVizion never requires Elite Intel.

## What StarVizion Does

StarVizion creates **Vizlets**: frameless, borderless, transparent, always-on-top windows that float above the desktop and the game, or capture windows that VR players bring into the headset with Desktop+ and streamers capture in OBS. Each Vizlet is a visual composition that can show:

- Live axis positions (joystick, throttle, rudder, sliders, rotaries)
- Button press/release states, including multi-stage triggers and 3-position switches
- Keyboard and mouse states
- Decorative HUD framing elements — scales, grids, cockpit-style graphics
- Computed displays driven by expression formulas that combine multiple inputs
- Game data from providers — for example, Elite Dangerous data through the bundled Elite Intel plugin

Vizlets are designed for players who fly in VR using springless HOTAS setups with no physical centre or stop feedback, who need visual confirmation of their current control states inside the headset. They also serve desktop players who want a live readout of their inputs visible alongside the game.

## What StarVizion Does Not Do

- It does not send, intercept, or remap any input to the game
- It does not read or modify any game's files, or read game memory
- It does not interact with the running game process
- It is a pure visualization and read-only monitoring tool

## Game Scope

StarVizion is not tied to any one game. Controller visualization is game-agnostic and works regardless of what game is running. Anything game-specific — game data, and the states that show or hide Vizlets based on what the player is doing in-game (see [Showing and Hiding by a State](ui-layout.md#showing-and-hiding-by-a-state)) — comes from a provider. The first game with such states will be Elite Dangerous: Odyssey, through a small plugin of its own ([D113](DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them)); other games gain it when a provider for them exists.

## Document Map

- [Vizlets and the Node System](vizlet-and-node-system.md) — the Vizlet window, the nodes it is built from, and the visual primitives available
- [Signals and Synapses](signals-and-synapses.md) — how input becomes numbered Signals (SDL3), how Synapses shape them, change-driven evaluation, and the Template and User Libraries
- [StarCalc Expression Engine](starcalc-expression-engine.md) — the expression language that says how a drawing changes
- [HoloFrames and Persistence](holoframes-and-persistence.md) — saving, grouping, exporting, and importing Vizlets
- [UI Layout](ui-layout.md) — the editor UI, and how a state from a plugin shows and hides Vizlets
- [Vizlet Windows, VR and Streaming](vr-overlay.md) — overlays, capture windows, Desktop+ and OBS
- [Roadmap](roadmap.md) — features beyond the first release, and open questions
- [Plugin Development](plugin-development.md) — what writing a plugin looks like for a third-party developer (first cut, changing with the R&D)
- [StarVizion Data Flow](StarVizion-Data-Flow.md) — the reasoning behind the first chain, from Signal to Vizlet (Alan's decisions, 2026-12-02 to 12-04)
- [Refactor plan](StarVizion-Refactor-Plan.md) — the design and build plan for version 0.5 (Alan, 2026-12-24), recorded as D58 to D80 and built from the [refactor brief](build-plan/refactor.md)
- [Build plan](build-plan/README.md) — the section briefs and their slices, including the path to the first runnable prototype (0.01)
- [Decisions](DECISIONS.md) — why StarVizion is a standalone Rust application, and the other architectural decisions
