# StarVizion — Signals and Synapses

*Written 2026-12-04 from Alan's decisions of 2026-12-02 to 2026-12-04 ([D20](DECISIONS.md#d20-controllers-are-read-through-sdl3s-joystick-layer),
[D22](DECISIONS.md#d22-signal-synapse-neuronode-vizlet-one-chain-evaluated-on-change)). The reasoning behind them is
in [StarVizion-Data-Flow.md](StarVizion-Data-Flow.md).*

Data flows through one chain:

```
Sources       controllers (SDL3 joystick API)        apps: Elite Intel, Frameshift Command (plugins, D8/D12)
              YouTube live chat (built in, D31)
                    │                                      │
                    ▼                                      ▼
Signals       button 1..N (on/off), axis 1..N (−1.0..1.0)  + plugin fields
                    │
                    ▼
Synapses      StarCalc. Sensory (reads data) or Motor (time and constants only). Synapses can feed Synapses.
                    │       ◄── Engrams: stored drawings (shape + base look), plugged into a Synapse's Object pin
                    │           (D26). The Synapse's slots change them; its Draw output is the changed Engram
                    ▼
NeuroNodes    a Vizlet's layers: blank panes. Live when data reaches them, otherwise Static
                    │
                    ▼
Vizlet        a window holding the layers, redrawn only when something it shows changed
```

## Signals

The input layer (`crates/input`) turns every input into a **Signal**: a live value with a source and a number,
and no meaning. Nothing above the input layer knows which device, brand or library a Signal came from.

### Controller Signals

Controllers are read through SDL3's joystick API ([D20](DECISIONS.md#d20-controllers-are-read-through-sdl3s-joystick-layer)).
Every device is read generically, from what it reports about itself. There is no per-brand or per-model code.

| Type | Value | Covers |
|---|---|---|
| **Button** | on / off | buttons, keys, mouse buttons, switch positions, each hat direction |
| **Axis** | a number from −1.0 to 1.0 | every stick, throttle, pedal, slider, rotary, mouse axis |

- **Numbered only.** A Signal is "Device 2, Axis 6", never "throttle" or "pitch". A label exists only where the user
  writes one, on a Synapse or a NeuroNode.
- **Every axis is treated the same.** Each arrives as a number from −1.0 to 1.0. Whether it has a centre is the
  user's choice inside a Synapse. *(Alan, 2026-12-04: −1.0..1.0, matching StarCalc's Input Variables table.)*
  *Checked 2026-12-04 in Input slice 1 with a Thrustmaster T.16000M, a VKB Gladiator EVO R and a VKB S-TECS throttle:*
  SDL3 has already scaled every axis from the device's own min/max to −32768..32767, so StarVizion never sees the
  device's range. The input layer maps that to −1.0..1.0 one half at a time, so the ends are exactly −1.0 and 1.0
  and SDL's 0 is exactly 0.0. Real devices read a hair off zero at rest (up to about 0.004) and some sticks stop just
  short of ±1.0 at full travel (about ±0.995); deadbands and calibration are for Synapses, not the input layer.
- **Hats are buttons.** What a hat becomes depends on what the device reports (*Alan, 2026-12-04*). A device that
  reports its hat as plain buttons gives plain buttons. A hat reported through SDL's hat API is expanded once, in the
  input layer, into **four buttons: up, right, down, left**, numbered after the device's own buttons, four per hat in
  the device's hat order. A diagonal presses two of them; centred presses none. *(Settled 2026-12-04 in Input slice 1:
  SDL reports a hat as four direction bits, a diagonal being two bits set, and both test sticks' hats behaved that
  way. A Synapse can still treat a diagonal as its own state: `up && right`.)*
- **Keyboard and mouse** fit the same shape: keys and mouse buttons are buttons, mouse X/Y and wheel are axes.
  Keyboard capture stays opt-in ([D5](DECISIONS.md#d5-keyboard-capture-is-opt-in)).

### Device identity

A device is identified by **vendor ID + product ID + serial number**, with the **device path** as the tie-break when
the serial is missing or two devices share one. Vizlet files store this identity, so a Vizlet finds its device
again after a restart or a replug. Details: [Multi-Device Identity](vizlet-and-node-system.md#multi-device-identity).

- **Where it lives.** The type is `DeviceIdentity` in `crates/model`, so a Vizlet file can store it, and `crates/input`
  depends on `model` to fill it in ([D25](DECISIONS.md#d25-the-device-identity-type-lives-in-model)). The Signal kind
  (`SignalKind`, axis or button) lives there too, for the same reason (*Model slice 1, 2026-12-05*).
- **Matching.** Vendor, product and serial must all match. Only when that leaves more than one device does the path
  decide; two identical devices without a serial that both moved to new ports are not guessed at.
- **Serials are often missing.** None of the three test devices (Thrustmaster T.16000M, VKB Gladiator EVO R, VKB
  S-TECS) reports a serial through SDL3 on Linux (*2026-12-04*), so for them identity comes down to the device path.
- **While a device is connected**, Signals carry a short-lived device key instead of the full identity. A replugged
  device gets a new key and is found again by its identity.

### Plugin Signals

Fields from plugins and providers (Elite Intel, Frameshift Command, third-party plugins, D8 and D12) are Signals
too, used the same way as a controller axis. Their names come from the plugin. How app data arrives (plugin,
socket, file-watch or a mix) is Krondor's call. Whether plugin Signals can carry StarCalc's colour and text types as
well as numbers and booleans is open. *YouTube chat's Signals carry text (D31, Krondor, 2026-12-05).*

### YouTube Chat Signals

*Krondor, 2026-12-05 ([D31](DECISIONS.md#d31-youtube-live-chat-is-built-in-like-controller-input)).* The built-in
YouTube chat source (`crates/youtube`) offers these fields. Each holds the latest of its kind, and keeps it after a
disconnect, as a missing device keeps its last values. Text from YouTube is cut at 500 characters.

| Field | Type | What it holds |
|---|---|---|
| `connected` | boolean | The chat stream is open |
| `status` | text | `off`, `looking up`, `connected`, `reconnecting` or `ended` |
| `chat.author`, `chat.message` | text | The latest chat line and who wrote it, without YouTube's `@` |
| `superchat.author`, `superchat.message` | text | The latest Super Chat or Super Sticker; a sticker has no message |
| `superchat.amount` | text | What was paid, as the viewer sees it: `$5.00`, `€2.00` |
| `superchat.tier` | number | YouTube's colour tier: 1 is the cheapest, rising with the amount |
| `superchat.count` | number | Rises by one with every Super Chat, so a Synapse can tell a new one from a repeat |
| `membership.author`, `membership.message` | text | The latest membership event, in YouTube's wording |
| `membership.kind` | text | `new member` (joined or moved up a level), `milestone` (a member announced N months) or `gifting` (bought memberships for others) |
| `membership.count` | number | Rises by one with every membership event |

Gifted memberships as each viewer receives them are not read: one gift to fifty viewers would be fifty events, and the
`gifting` event already covers it. Deleted messages, polls and bans are not read either. Chat from before connecting
(YouTube sends the last few minutes on connect) is skipped.

### Simulator Signals

*Alan, 2026-12-04.* A built-in **Signal Simulator** shows in the Signals panel as an input plugin tab of its own, next
to Elite Intel and Frameshift Command. The user adds virtual axes (sliders, −1.0..1.0) and buttons (toggles or
press-and-hold) and wires them like any Signal. It is for testing a Synapse, NeuroNode or Vizlet without the device
plugged in, building a template for a device the user does not own, and driving a [placeholder](#placeholder-signals)
until a real Signal is dropped on it. It is part of StarVizion itself, so it works with no plugin installed (D3). It
replaces Krondor's Input Simulation Panel.

### Placeholder Signals

*Alan, 2026-12-04.* A Synapse, NeuroNode or Vizlet built on one person's devices must work for someone with different
ones: a Vizlet Krondor builds on a VKB stick, used by Alan with a Virpil stick, whose axis and button numbers differ.

- **Exporting or sharing** replaces every device Signal node with a **placeholder Signal**: it keeps the Signal's type
  (axis or button) and, as a hint only, the label it had for the sender ("VKB Gladiator, Axis 2"), but no device
  identity. Templates in the Template Library use placeholders the same way.
- **On import**, every placeholder is listed in **Problems** ("needs a Signal"), with "Show in graph". The user drops
  one of their own Signals from the Signals panel onto the placeholder node, which replaces it; the wiring behind it is
  kept. A placeholder only accepts a Signal of its type.
- **Until then**, the Vizlet loads and renders: Static layers work fully, and anything fed by a placeholder rests at
  its pin defaults: each Synapse input a placeholder feeds reads its settable default
  ([Input defaults](#synapses)). A placeholder can also be fed from the Signal Simulator to try the Vizlet before remapping.
- There is no automatic remapping: Signals carry no meaning, so StarVizion cannot know which of the receiver's axes
  matches.

### Publishing

The input layer publishes **changes only**. A Signal that has not changed sends nothing, so nothing downstream is
evaluated or redrawn.

## Synapses

A **Synapse** shapes Signals: a deadband on a twitchy axis, smoothing, averaging two throttles, turning a button
into a toggle, combining two axes into an XY position, turning a fuel percentage into a warning colour.

- **Written in StarCalc.** Each output is a StarCalc expression ([StarCalc](starcalc-expression-engine.md)), with
  locals for in-between steps. StarCalc is the only place behaviour lives.
- **Two ways to build, one engine.** Typed script, or visual drag-and-wire where each block is a StarCalc function
  or operator. Both produce the same thing.
- **Inputs** are Signals or other Synapses' outputs, each given a variable name inside the Synapse. *Krondor,
  2026-12-05 (Render 10):* an input has a **label** (any text, shown on the node) and a **variable** (a StarCalc
  name, what formulas read). The variable is suggested from the label when the input is added and never follows a
  later rename of the label, so formulas keep working. Outputs have a label only. Inputs can come
  from different devices: a stick on one device and a twist rudder on another can feed one Synapse.
- **Input defaults** (*Alan, 2026-12-04*). Every number or on/off input on a Synapse has a **default the user sets**
  (number: 0 unless set; on/off: off unless set). An input with nothing wired reads its default. A placeholder Signal
  feeds the input nothing, so the input reads its default until a real Signal replaces the placeholder
  ([Placeholder Signals](#placeholder-signals)). Colour inputs default to white and text inputs to empty text
  (D29).
- **Outputs** are named and typed (number, boolean, colour or text), plus **Draw** (a visual object) on a Synapse
  that takes Engrams ([Engrams and slots](#engrams-and-slots)).
- **Data flow only.** The graph carries values; it has no events or flow control. A condition is a StarCalc
  expression (`a ? b : c`) inside a Synapse.
- **Synapses feed Synapses.** A loop is an error shown in the editor, never at run time.
- **Window-independent.** Window variables (`width`, `height`, `centerX`, `centerY`, `aspectRatio`) are not
  available in a Synapse; `time` and `deltaTime` are.
- **State.** Stateful functions such as `smooth()` keep their state per Synapse.

### Sensory and Motor

The kind is worked out from what the Synapse reads, never set by hand:

| Kind | Reads | Makes a NeuroNode Live? |
|---|---|---|
| **Sensory Synapse** | at least one Signal, directly or through another Synapse | yes |
| **Motor Synapse** | only `time` and constants (Pulse, Breathe, Brightness Wash) | no; usable on Static and Live layers |

### Engrams and slots

*Alan, 2026-12-04 ([D26](DECISIONS.md#d26-engrams-what-is-drawn-is-its-own-node-synapses-change-it-a-neuronode-is-a-blank-pane)).*

An **Engram** is a stored drawing: a shape and its base look ([Engrams](vizlet-and-node-system.md#engrams)). It has
no input pins. A Synapse is where it is moved and changed:

- **Object pins.** A Synapse takes one or more Engrams on Object pins, beside its Signal inputs. With two Objects,
  Object 1 is drawn on top.
- **Slots.** For each drawable property (**position, size, colour, glow, opacity, rotation**, and **fill**, which acts
  on Bars only: *Krondor, 2026-12-05*) the Synapse has a slot holding one StarCalc formula. A **blank slot keeps the Engram's value**. Inside a formula, the Synapse's pins are
  variables (`in.X`, `in.Glow`) and `engram.<property>` is the value that came in (`engram.colour`,
  `engram.position`). Examples: `position = (in.X, in.Y)`; `colour = (in.Axis + 1) / 2 > 0.9 ? red : engram.colour`.
- **Script.** When one formula per slot is not enough, the Synapse holds a longer StarCalc script, run before the
  slots: its pins feed variables and its results fill the slots. Same engine, Script or Visual view. *D29:* the
  script **is the Synapse's locals** shown as text (named values in order, each able to use the ones above it).
  Simple formulas are typed on the node or in the right panel; double-clicking a Synapse opens the **Synapse
  editor**, a bigger code view in its own tab or window.
- **Bar fill** (*D29*). Beside the six slots, a Synapse must be able to drive a Bar Engram's fill (from one end or
  the centre, colour changing with the amount). A seventh slot or shape-specific slots: Krondor's call.
- **Draw output.** The changed Engram. It goes to a NeuroNode's Draw pin, or to another Synapse's Object pin, so
  changes chain: **XY Position** (position and glow) → **Edge Warning** (colour) → the Stick Dot NeuroNode.
- **One Engram, several Synapses.** An Engram can feed any number of Synapses; each changes its own copy.
- **Motor Synapses** feed slots the same way: Breathe's output wired to a Synapse's Glow pin, used in its glow slot.
- **Kind.** A Synapse that takes Engrams is still Sensory or Motor by what it reads. An Engram reads nothing, so it
  never makes a Synapse Sensory.

### Where Synapses live

*Files (Alan, 2026-12-04):* every Synapse, every NeuroNode and every Vizlet is its own file, so any one of them can be
shared with a friend on its own ([Vizlet Persistence](holoframes-and-persistence.md#vizlet-persistence)). Files are
read once at start and written when something changes; rendering and evaluation only ever use what is already in
memory, so separate files cost nothing per frame.

Synapses live in StarVizion-wide libraries, not inside one Vizlet, so one cleaned-up value can feed many NeuroNodes
and Vizlets ([Libraries](#libraries-and-templates)). A Vizlet that uses a Synapse carries a copy of it when
exported, so it works on another PC.

## When things run: change-driven evaluation

StarVizion does not recalculate everything every frame:

1. The input layer publishes the Signals that changed.
2. Synapses that read a changed Signal or a changed Synapse output re-evaluate, in dependency order. A Synapse whose
   output comes out the same as before does not pass the change on.
3. NeuroNodes whose inputs changed re-evaluate their property expressions.
4. Each Vizlet with a changed NeuroNode is redrawn, whole. Static layers come from cache.
5. Everything else keeps its last result and is not redrawn.

Anything that reads `time` or `deltaTime`, and a `smooth()` that has not settled, is **ticking** and is evaluated
every frame while it ticks.

## Failures

A Synapse output that fails keeps its last good value, or its type's default if it never succeeded, like a
NeuroNode property ([StarCalc — Error Handling](starcalc-expression-engine.md#error-handling)). Everything downstream
keeps working with that value. The Synapse is listed in the Editor's Problems panel with a jump to it in the graph.

## Performance

No hard limits on Synapses, chain depth, NeuroNodes or Vizlets. The editor shows a performance readout and gives
soft warnings when something is expensive. The thresholds are open.

## Libraries and templates

*Decided by Alan, 2026-12-03 ([D23](DECISIONS.md#d23-template-library-and-user-library-ship-in-the-first-release-cortexunit-is-dropped)).*

| Library | What it holds |
|---|---|
| **Template Library** | Ships with StarVizion, read-only: template Synapses (Sensory and Motor), NeuroNodes and Vizlets, plus Vizlet templates shipped by plugins |
| **User Library** | Copies of templates the user has used, and everything they build |

- **Using a template makes a copy** in the User Library. Copying a Vizlet template copies the NeuroNodes and Synapses
  inside it. The template never changes.
- **The usual path:** start from a Vizlet template, tweak a few NeuroNodes and the Synapses feeding them.
- **Templates teach:** opening one shows a new user how the pieces fit.
- **Template inputs** name what they need ("an axis"), not a device. Placing one asks the user to wire a Signal.
- **Starter sets** include replicas of Elite Intel and Frameshift Command displays, fed by their data.
- **Who builds them:** Alan, Krondor and Dominic, as they test StarVizion.
- In the Editor, both libraries are in the Library drawer, filtered All / Synapses / NeuroNodes / Vizlets
  ([UI Layout](ui-layout.md#bottom-bar)).

## Open

- Whether NeuroNode locals stay beside Synapses, or all reusable maths moves into Synapses.
- Whether an expression may name a Synapse output directly (`StabilizedPitch.value`); that needs `.` in names, which
  the lexer does not allow.
- Which stateful helpers ship first (`deadband`, `toggle`, `hysteresis`, `rising`/`falling`, `hold`, `rate`,
  `average`).
- Whether every typed Synapse must convert to a graph and back without loss.
- How far the Parametric Engram goes (D26): Alan expects it to draw much more than the fixed shapes; worked out as
  StarCalc grows.
- Units in look slots. Synapses cannot read window variables, so a position or size slot is likely in window-free
  units (−1..1 from the centre) that the NeuroNode scales by `min(width, height)` when it draws; the mockup works
  this way. To confirm when Synapse evaluation is built.
- Slot syntax. The mockup writes `in.X` and `engram.colour`, but StarCalc names cannot contain `.` today (see the
  item above on naming a Synapse output). Either the lexer allows it, or slots use plain names such as `X` and
  `engramColour`. Krondor's call.
- Performance warning thresholds.
- Trackpads: likely per-finger X/Y axes plus a touch button; check real device data first.
- Friendly names from BindForge ("axis 6" shown as "right controller slider"); BindForge would need to export them.
