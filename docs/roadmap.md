# StarVizion — Roadmap and Open Questions

## Post-First-Release Roadmap

**Third-Party Vizlets and Providers** — other developers write plugins and providers against the public `starvizion-provider-api`, supplying game data, game modes and Vizlet content for games StarVizion itself knows nothing about. The API is versioned and changes only compatibly.

**Richer Elite Dangerous Data** — anything beyond what the bundled Elite Intel plugin offers (for example Frontier's Commander API data: market prices, fleet carrier status, stored loadouts) belongs in a provider, not in StarVizion. StarVizion never reads game files itself.

**Theme and Skin System** — a global colour theme system for Vizlets, with preset palettes applying consistently across all nodes, making it easy to rebrand an entire cockpit layout without editing each node individually. Pilots use it to match their Vizlets to the game's HUD or to an OBS scene. Already settled ([D11](DECISIONS.md#d11-starvizion-owns-colour-plugins-name-colour-roles)): plugins name colour roles and never choose colours, so plugin cards and templates follow the theme. Still to design: the full set of roles, the theme editor, per-HoloFrame theme overrides, how StarCalc refers to a role, and whether card images are tinted.

**VR on Linux** — Desktop+ is Windows-only. Linux VR waits until Krondor has a headset to try what works: StarVizion's own solution, or a third-party tool StarVizion points pilots to ([D18](DECISIONS.md#d18-vizlets-are-windows-an-overlay-for-the-desktop-a-capture-window-for-vr-and-obs)).

**Controller Map Integration** — when BindForge's own (also-roadmap) Controller Map mode is implemented, StarVizion could serve as the rendering engine for an interactive 3D controller model, sharing the input capture subsystem.

**Mode Detection for More Games** — StarVizion's input capture is game-agnostic, and mode detection comes from providers. The first release has it for Elite Dangerous only, through the Elite Intel plugin; providers for other games add it there.

**Sharing User Library items** — the Template Library and User Library ship in the first release ([D23](DECISIONS.md#d23-template-library-and-user-library-ship-in-the-first-release-cortexunit-is-dropped)); whether users can publish their own templates to others beyond plain export/import is open.

### Dropped or superseded

- **CortexUnit** (reusable, shareable Vizlet templates) is dropped (*Alan, 2026-12-03*). The Template Library and User Library cover it and ship in the first release ([D23](DECISIONS.md#d23-template-library-and-user-library-ship-in-the-first-release-cortexunit-is-dropped), [Libraries and templates](signals-and-synapses.md#libraries-and-templates)).
- **Vizlet-wide shared locals** are superseded by Synapses, which are StarVizion-wide and feed any NeuroNode in any Vizlet ([D22](DECISIONS.md#d22-signal-synapse-neuronode-vizlet-one-chain-evaluated-on-change), [Signals and Synapses](signals-and-synapses.md)).

## Open Questions

### Carried from the punch list, 2026-09-09

- ~~Vizlet Editor interaction design~~ and ~~expression editor panel layout~~: superseded 2026-12-04 by the graph
  Editor ([UI Layout](ui-layout.md), [D24](DECISIONS.md#d24-the-editor-library-and-graph-editor-autosave-no-menus)).
  StarCalc is typed in the right panel's Selected Node tab; the UI toolkit is egui (D21).
- **Default bundled font.** The fallback when a Vizlet's referenced system font is missing on import. A
  HUD or space aesthetic is preferred; nothing is chosen.


**Composition/blending rules for overlapping NeuroNodes** — Z-order determines paint order, but exactly how one node's output blends with what's beneath it (simple alpha-over vs. something more nuanced) has never been explicitly stated as a rule anywhere. Likely simple, but not yet written down.

~~Vizlet-wide shared locals, Option A vs. B~~ — superseded by Synapses (above).

Resolved items formerly tracked here — Frame-Rate Polling Ownership (StarVizion's own input layer owns it, through SDL3 per D20), Global Keyboard Capture (global/platform-native and opt-in for v1), and A Full Breakdown of Every Part of a Vizlet (substantially done) — now live in [Vizlets and the Node System](vizlet-and-node-system.md).
