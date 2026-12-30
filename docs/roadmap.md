# StarVizion — Roadmap and Open Questions

## After Version 0.5

*From the refactor plan, section 2.8. Section numbers are those of [the plan](StarVizion-Refactor-Plan.md); slices are in the [refactor brief](build-plan/refactor.md).*

**First, make it work and test it.** Use it in all sorts of ways, in all the ways to play, and build a lot of Vizlets and Cortexes with it. Find out how many Vizlets can be on at once before it slows down StarVizion or the game (Alan, 2026-12-23). Then Alan sets the next goals (Alan, 2026-12-22).

### Wanted next

- **Pulling editor tabs off** onto other screens, so that an Engram, a Synapse and the Vizlet can be edited at the same time (Alan, 2026-12-23).
- **HoloFrames**, with the list of HoloFrames a Vizlet belongs to.
- **Export and import** (slice 36), and **backups** with putting single parts back (slice 37; making them is built, 37a, putting back is 37b). Section 1.6a says how Alan wants them.
- **The real icon set** for devices and plugins. Alan has ideas and wants to look into what is available first (Alan, 2026-12-23).
- **Maybe: a Vesicle node, and sharing values between Synapses again** (Alan, 2026-12-23). This is an idea, and Alan has not decided to build it.
  - The outputs in the app today are removed in slice 5, because Alan thinks sending out a value from a Synapse was probably the wrong idea. If sharing values comes back, it is designed again from the start.
  - The idea for it is a node called Vesicle. It would hold one Variable, worked out from the Signals wired into it, with a pull-off that can go to any number of Synapses. The Variables in 1.4 stay inside their own Synapse.
  - The reason for it is that Alan is concerned about how much goes into one Synapse. Whether it is needed shows once Alan has built Vizlets with 0.5 and seen how full the Synapses get.

### To revisit: lines, Path and freehand

*Alan, 2026-12-22. These are ideas to come back to. Nothing here is built for 0.5, and every preset stays as it is until then.*

- **One Path instead of many line shapes.** Line, Path, Curve, Dashed line, Polyline and Arrow are one family. A dashed line is a line with dashes on, and a curve is a line with a bend. They could all become Path, and anything one of them can do, all of them could do: more points, bends, dashes, end caps, breaks and fill.
- **Arrow heads** with a choice of shape, such as triangle, diamond or circle.
- **Joining two points** to close a shape so that it can be filled, as Illustrator does. For 0.5, Closed outline does this job (Alan, 2026-12-23).
- **A Freehand object**, which might be better than putting every line into Path.
- **A custom shape that does it all:** points, connections, bends and formulas together. For 0.5, Path, Closed outline and Custom formula are the tools (Alan, 2026-12-23).
- **Turning one shape into another,** such as a circle into a star, through its formula. Possible with a custom formula in 0.5, and Alan may want to come back to it.

Ellipses, rectangles, polygons, stars and the like are a different family and are not part of this.

## Post-First-Release Roadmap

**Third-Party Vizlets and Providers** — other developers write plugins and providers against the public `starvizion-provider-api`, supplying game data, game modes and Vizlet content for games StarVizion itself knows nothing about. The API is versioned and changes only compatibly.

**Richer Elite Dangerous Data** — anything beyond what the bundled Elite Intel plugin offers (for example Frontier's Commander API data: market prices, fleet carrier status, stored loadouts) belongs in a provider, not in StarVizion. StarVizion never reads game files itself.

**Theme and Skin System** — *(For Vizlets. The themes in the Settings dialog of 0.5 colour only StarVizion's own screens, [D62](DECISIONS.md#d62-settings-and-themes). Alan's ideas for this one are in the [refactor plan](StarVizion-Refactor-Plan.md#28-after-version-05).)* a global colour theme system for Vizlets, with preset palettes applying consistently across all nodes, making it easy to rebrand an entire cockpit layout without editing each node individually. Pilots use it to match their Vizlets to the game's HUD or to an OBS scene. A plugin's Vizlets keep the colours they come with ([D81](DECISIONS.md#d81-alans-answers-on-the-05-plan)), unless the user has them follow a theme. Still to design: the theme editor, per-HoloFrame theme overrides, how StarCalc refers to a role, and whether card images are tinted.

**VR on Linux** — Desktop+ is Windows-only. Linux VR waits until Krondor has a headset to try what works: StarVizion's own solution, or a third-party tool StarVizion points pilots to ([D18](DECISIONS.md#d18-vizlets-are-windows-an-overlay-for-the-desktop-a-capture-window-for-vr-and-obs)).

**Controller Map Integration** — when BindForge's own (also-roadmap) Controller Map mode is implemented, StarVizion could serve as the rendering engine for an interactive 3D controller model, sharing the input capture subsystem.

**Mode Detection for More Games** — StarVizion's input capture is game-agnostic, and mode detection comes from providers. The first release has it for Elite Dangerous only, through the Elite Intel plugin; providers for other games add it there.

**Sharing User Library items** — the Template Library and User Library ship in the first release ([D23](DECISIONS.md#d23-template-library-and-user-library-ship-in-the-first-release-cortexunit-is-dropped)); whether users can publish their own templates to others beyond plain export/import is open.

### Dropped or superseded

- **CortexUnit** (no relation to the Cortex of [D75](DECISIONS.md#d75-cortexes-folding-part-of-a-graph-away); reusable, shareable Vizlet templates) is dropped (*Alan, 2026-12-03*). The Template Library and User Library cover it and ship in the first release ([D23](DECISIONS.md#d23-template-library-and-user-library-ship-in-the-first-release-cortexunit-is-dropped), [Libraries and templates](signals-and-synapses.md#libraries-and-templates)).
- **Vizlet-wide shared locals** are superseded: a Variable belongs to one Synapse, and from 0.5 on Synapses pass only drawings to each other ([D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out); a Vesicle node is an idea for later, above). First superseded by StarVizion-wide Synapses ([D22](DECISIONS.md#d22-signal-synapse-neuronode-vizlet-one-chain-evaluated-on-change), [Signals and Synapses](signals-and-synapses.md)).

## Open Questions

### Carried from the punch list, 2026-09-09

- ~~Vizlet Editor interaction design~~ and ~~expression editor panel layout~~: superseded 2026-12-04 by the graph
  Editor ([UI Layout](ui-layout.md), [D24](DECISIONS.md#d24-the-editor-library-and-graph-editor-autosave-no-menus)).
  StarCalc is typed in the right panel's Selected Node tab; the UI toolkit is egui (D21).
- **Default bundled font.** The fallback when a Vizlet's referenced system font is missing on import. A
  HUD or space aesthetic is preferred; nothing is chosen.


**Composition/blending rules for overlapping NeuroNodes** — Z-order determines paint order, but exactly how one node's output blends with what's beneath it (simple alpha-over vs. something more nuanced) has never been explicitly stated as a rule anywhere. Likely simple, but not yet written down. *Written down for one drawing since Refactor slice 19, 2026-12-29:* simple alpha-over, unless its Glia has another blend mode ([D70](DECISIONS.md#d70-glia-effects)).

~~Vizlet-wide shared locals, Option A vs. B~~ — superseded by Synapses (above).

Resolved items formerly tracked here — Frame-Rate Polling Ownership (StarVizion's own input layer owns it, through SDL3 per D20), Global Keyboard Capture (global/platform-native and opt-in for v1), and A Full Breakdown of Every Part of a Vizlet (substantially done) — now live in [Vizlets and the Node System](vizlet-and-node-system.md).
