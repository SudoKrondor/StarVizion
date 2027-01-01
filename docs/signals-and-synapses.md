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
Synapses      StarCalc. One kind. Synapses chain: a later one changes the drawing of an earlier one.
                    │       ◄── Engrams: stored drawings (shape + base look), plugged into a Synapse's Object pin
                    │           (D26). The Synapse's property rows change them; what comes out is the changed drawing
                    ▼
Vizlet        a window holding the drawings, the top one of its list in front, redrawn only when something it shows changed
```

> **The chain above is how the app works today.** For 0.5 it becomes the one below. Each older section further down says
> which slice of the [refactor brief](build-plan/refactor.md) replaces it.

## The 0.5 Chain

*Alan, 2026-12-22 to 2026-12-24 ([D63](DECISIONS.md#d63-what-plugs-into-what-the-engram-is-the-drawing-the-kinesis-how-it-moves) to [D74](DECISIONS.md#d74-a-neuronode-takes-any-number-of-drawings)); the full text is in
[the refactor plan](StarVizion-Refactor-Plan.md), section 1.4.*

```
1. Engram ─────────────────► Vizlet     fixed, in the centre
2. Engram ──► Synapse ─────► Vizlet     placed, moved, given effects, or driven
                 ▲
   Kinesis, Glia, Plugin, Signals from a Device
```

*Until 2026-12-30 a NeuroNode was between them and the Vizlet. It is gone ([D109](DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), Refactor slice 48): the order in the Vizlet's own list is the layers.*

- **A Device is one node** and its Signals are the pull-offs on it. **A Plugin is one node** and its items are rows on it.
- **The In Synapse switch.** Engram, Kinesis, Glia and Plugin nodes list their own properties. One switched on becomes a
  **property row** in the box **Synapse properties**, after the Synapse's own size and place and the Vizlet's size, which are always there. One
  switched off keeps the value on its node, which applies to the drawing. That goes for the effects
  of a Kinesis and a Glia too, and what the Synapse says counts in that Synapse only (*Alan, 2026-12-27, [D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse); built in slice 17a*).
- **Signals are dropped on property rows,** several to a row if a formula needs them: `Rotation = deg(atan2(StickY, StickX))`.
- **Two Signals with one name,** from two devices, get the device's name in front in a Synapse that has both:
  `LeftStick_Trigger`. A device without a name gets its id there ([D64](DECISIONS.md#d64-a-device-is-one-node)).
- **Without a formula** a Signal does this:

| Property row | Axis, or a number | Button, or on/off | Text | Colour |
|---|---|---|---|---|
| Number | the value | one of two values, Released and Pressed | refused | refused |
| On/off | on above 0 | as it is | refused | refused |
| Text | two decimals | the word on or off | as it is | refused |
| Colour | blends: own colour at −1, picked colour at 1 | one of two colours, Released and Pressed | refused | used as it is |
| Picked from a list | refused | two pickers, Released and Pressed | refused | refused |

  *Built 2026-12-26, Refactor slice 7b ([D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box)):* the
  button's formula is `Fire ? Dashed : Solid`, and the two pickers are on a line under the row. The five settings picked from
  a list and their options are listed there.

- **There is one kind of Synapse, and only its drawing comes out.** It goes to the Vizlet or to another Synapse, which
  can change it further. The later Synapse wins, and its empty rows change nothing.
- **Variables** are lines that work something out once, for that Synapse only.
- **Position, rotation, scale and pivot are on Kinesis, effects on Glia,** one of each per Synapse. In formulas:
  `kinesis.PositionX`, `glia.OuterGlow`, `engram.Width`. A Kinesis's effects too: `Wave = Fire ? 4 : 0` starts and stops a
  wave with a button (*built 2026-12-26, Refactor slice 11*). `SlideFrom` is picked from a list: `Fire ? Right : Left` (*slice 12*).
- **Fit and Pixels:** in Fit, 1 in a formula is the Vizlet's edge and the number box shows 100%. In Pixels, 1 is one pixel.
- **Copies:** the Multiplier box draws an Engram many times ([D73](DECISIONS.md#d73-copies-and-the-multiplier)). *Built
  2026-12-27, Refactor slice 20:* `Ring * 4` with `Width = VizletWidth * copy / copies` under it makes range rings, and
  `Dot * (5, 3)` a grid. Only the Engrams plugged straight into the Synapse can be copied.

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
  writes one, on a Synapse.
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

*Since 2026-12-24 the names and the identity are in the database, not in `.svdevice` files (Refactor slice 3, [D77](DECISIONS.md#d77-everything-the-user-makes-is-in-one-database)). How a device is recognised does not change.*

A device is identified by **vendor ID + product ID + serial number**, with the **device path** as the tie-break when
the serial is missing or two devices share one. Vizlet files store this identity, so a Vizlet finds its device
again after a restart or a replug. Details: [Multi-Device Identity](vizlet-and-node-system.md#multi-device-identity).

- **Where it lives.** The type is `DeviceIdentity` in `crates/model`, so a Vizlet file can store it, and `crates/input`
  depends on `model` to fill it in ([D25](DECISIONS.md#d25-the-device-identity-type-lives-in-model)). The Signal kind
  (`SignalKind`, axis or button) lives there too, for the same reason (*Model slice 1, 2026-12-05*).
- **Matching.** Vendor, product and serial must all match. Only when that leaves more than one device does the path
  decide; two identical devices without a serial that both moved to new ports are not guessed at.
- **Alike sticks without a serial** (*Alan, 2026-12-25, [D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device)*). With
  two of them in one Vizlet, each node is driven only by the stick on its own port. A stick on another port is asked about on
  the node, never guessed. A Vizlet with one of them works on any port.
- **The path on Linux** (*Krondor, 2026-12-25*) is the USB port, read from `/sys` (`crates/input/src/usb_port.rs`), and not
  `/dev/input/event8`, whose number changes. A device that is not on USB keeps the latter.
- **Serials are often missing.** None of the three test devices (Thrustmaster T.16000M, VKB Gladiator EVO R, VKB
  S-TECS) reports a serial through SDL3 on Linux (*2026-12-04*), so for them identity comes down to the device path.
  On Windows `SDL_GetJoystickSerial` finds none either, but SDL's own HID list has the serial of both VIRPIL sticks
  (*2026-12-13*), and StarVizion reads it there when the joystick has none (Render slice 13a).
- **Stored without a serial** (*2026-12-13*). An identity saved before its serial could be read still matches the
  stick: the one on the same path, or the only one of its model. When the path is the same too, the serial is saved
  in the Vizlet once it loads (its window or tab opens). On another path it may be a second stick of that model, so
  the Vizlet works but is not changed.
- **Names** (*Alan, 2026-12-13, [D43](DECISIONS.md#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name)*). The user's names for devices and
  their Signals are kept by device identity, in the database (D77), with every device that was ever connected, its
  model and its icon. A new name shows everywhere at once. A Vizlet keeps a copy of the names it uses, shown only where
  StarVizion does not know the device (*Refactor slice 3a, 2026-12-25*). A hat's four directions are named as the buttons they are.
- **While a device is connected**, Signals carry a short-lived device key instead of the full identity. A replugged
  device gets a new key and is found again by its identity.

### Controllers Linux does not show

*Refactor slice 53, 2026-12-31 ([D114](DECISIONS.md#d114-packages-releases-and-updates)).* On Linux, SDL looks only at a device that udev marks as a joystick. `crates/input/src/unread.rs` looks every
two seconds for a controller without that mark, and publishes all there are as `InputEvent::UnreadControllers` when they change, each
with its name and the command that adds a udev rule for it. They are no devices: they have no Signals and no identity until they are read.

### Plugin Signals

Fields from plugins and providers (Elite Intel, Frameshift Command, third-party plugins, D8 and D12) are Signals
too, used the same way as a controller axis. Their names come from the plugin. How app data arrives (plugin,
socket, file-watch or a mix) is Krondor's call. Whether plugin Signals can carry StarCalc's colour and text types as
well as numbers and booleans is open. *YouTube chat's Signals carry text (D31, Krondor, 2026-12-05).* *Alan,
2026-12-17 ([D48](DECISIONS.md#d48-the-synapse-node-engram-properties-box-outputs-box-fit-and-pixels)): plugin Signals can carry a colour (Elite Intel sending one to say "look at this"), which a
colour row takes directly; Signals never carry text style or font.*

### Data Source Signals

> **Replaced** by the Plugin node ([D71](DECISIONS.md#d71-one-plugin-node-described-by-the-plugin), [D83](DECISIONS.md#d83-the-plugins-description-and-its-names-in-formulas)), built in slice 13a of the [refactor brief](build-plan/refactor.md) (2026-12-26). The YouTube icon is dragged onto the graph for its node, which plugs into a Synapse's "drop here to attach"; the Synapse's formulas read the items switched on, by name. A field has no node of its own any more. Kept for its history.

*Krondor, 2026-12-21 ([D53](DECISIONS.md#d53-data-source-fields-are-signals-on-the-graph-an-event-lasts-through-age-and-showing)).*
A built-in data source's field is a Signal on the graph, with a node of its own: dragged from under YouTube in Input sources
onto the graph or a Synapse's row, its piece named after the field (`SuperchatAuthor`). The graph stores the source
and the field; the type comes from StarVizion's list of the source's fields. Each kind of event has its latest
fields, a `count`, an `age` and a `showing`, which make an event last as a held button does.

### YouTube Chat Signals

*Krondor, 2026-12-05 ([D31](DECISIONS.md#d31-youtube-live-chat-is-built-in-like-controller-input)).* The built-in
YouTube chat source (`crates/youtube`) offers these fields, each an item of the YouTube plugin's node, in its groups
CHAT, SUPER CHAT, MEMBERSHIP and CONNECTION (`crates/youtube/src/description.rs`). *Alan, 2026-12-26 (D83): in a
formula, an item's name is the plugin's name, then the field's, as one word: `chat.author` is `YouTubeChatAuthor`,
`superchat.showing` is `YouTubeSuperchatShowing`.* Each holds the latest of its kind, or for Super Chats and memberships the one whose turn it is ([D94](DECISIONS.md#d94-super-chats-and-memberships-take-turns-and-super-chats-are-in-the-chat-history)), and keeps it after a
disconnect, as a missing device keeps its last values. Text from YouTube is cut at 500 characters.

| Field | Type | What it holds |
|---|---|---|
| `connected` | boolean | The chat stream is open |
| `status` | text | `off`, `looking up`, `connected`, `reconnecting` or `ended` |
| `chat.author`, `chat.message` | text | The latest chat line and who wrote it, without YouTube's `@` |
| `chat.history` | text | The latest chat lines, `Author: message`, oldest first, one to a line: 5, or what its node is set to, 1 to 50 (D56). Super Chats and membership events are not in it (D94) |
| `chat.count` | number | Rises by one with every chat line |
| `superchat.author`, `superchat.message` | text | The Super Chat or Super Sticker whose turn it is, or the last one that had it; a sticker has no message |
| `superchat.amount` | text | What was paid, as the viewer sees it: `$5.00`, `€2.00` |
| `superchat.tier` | number | YouTube's colour tier: 1 is the cheapest, rising with the amount |
| `superchat.colour` | colour | The tier's colour, close to YouTube's: blue, light blue, green, yellow, orange, magenta, red. Blue before the first one (D94) |
| `superchat.count` | number | Rises by one as each Super Chat gets its turn, so a Synapse can tell a new one from a repeat |
| `superchat.waiting`, `membership.waiting` | number | How many wait for their turn (D94) |
| `membership.author`, `membership.message` | text | The membership event whose turn it is, or the last one that had it, in YouTube's wording |
| `membership.kind` | text | `new member` (joined or moved up a level), `milestone` (a member announced N months) or `gifting` (bought memberships for others) |
| `membership.count` | number | Rises by one as each membership event gets its turn |
| `chat.age`, `superchat.age`, `membership.age` | number | Seconds since the latest chat line, or since the turn of a Super Chat or membership began, counting to 600 (ten minutes) and staying there; 600 before the first one (D53, D56) |
| `chat.showing`, `superchat.showing`, `membership.showing` | boolean | True for a while after each chat line, and while a Super Chat or membership has its turn, like a held button. The seconds are how long a turn lasts, with this item's switch on or off: 5 s, or what its node is set to, 1 s to 10 minutes (D53, D56) |

Gifted memberships as each viewer receives them are not read: one gift to fifty viewers would be fifty events, and the
`gifting` event already covers it. Deleted messages, polls and bans are not read either. Chat from before connecting
(YouTube sends the last few minutes on connect) is skipped.

### Twitch Signals

*Refactor slice 32a, 2026-12-30 ([D111](DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event)); Alan is to agree the list.* The built-in Twitch
source (`crates/twitch`) offers these, each an item of the Twitch plugin's node, in its groups CHAT, CHEER, SUBSCRIPTION, FOLLOW, RAID and
CONNECTION (`crates/twitch/src/description.rs`). In a formula `chat.author` is `TwitchChatAuthor` and `raid.viewers` is `TwitchRaidViewers`.
They are filled by the user's own channel once Twitch is connected (Refactor slice 32b), and by the Try buttons and forms. As with YouTube, each
holds the latest of its kind, and keeps it after a disconnect. Text is cut at 500 characters.

| Field | Type | What it holds |
|---|---|---|
| `connected` | boolean | StarVizion is reading the channel |
| `status` | text | `off`, `signing in`, `connected`, `reconnecting` or `ended` |
| `chat.author`, `chat.message` | text | The latest chat line and who wrote it |
| `chat.history` | text | The latest chat lines, as YouTube's: 5, or what its node is set to, 1 to 50. Only chat lines are in it, no cheers |
| `cheer.author`, `cheer.message` | text | Who cheered, and what they wrote; empty for bits alone |
| `cheer.bits` | number | How many bits it was |
| `subscription.author`, `subscription.message` | text | Who subscribed or gave subscriptions to others, and what they wrote |
| `subscription.kind` | text | `new`, `renewed` or `gifted` |
| `subscription.tier` | text | `Tier 1`, `Tier 2`, `Tier 3` or `Prime`; empty for someone who goes on paying after a gift, as Twitch does not say |
| `subscription.months` | number | How many months in all; 0 for gifts, and for someone who goes on paying after a gift or Prime |
| `subscription.gifts` | number | How many were given at once; 0 unless they are gifts. Fifty at once are one event |
| `follow.author` | text | Who began to follow |
| `raid.author`, `raid.viewers` | text, number | The channel that sent its viewers over, and how many came |
| `*.count` | number | Rises by one with each chat line, and as each of the others gets its turn |
| `*.waiting` | number | How many wait for their turn; not for chat lines, which do not wait (D94) |
| `*.age`, `*.showing` | number, boolean | As YouTube's, above |

Not read: deleted messages, bans, channel points, hype trains, polls, and what other channels of a shared chat have.

### Streaming Signals

*Refactor slice 32c, 2026-12-30 ([D111](DECISIONS.md#d111-twitch-signed-in-with-five-kinds-of-event)).* The chats of YouTube and Twitch as one (`crates/streaming/src/mixed_chat.rs`), each an item of the
Streaming plugin's node, in its one group CHAT. In a formula `chat.history` is `StreamingChatHistory`. It connects to nothing itself: whatever chat line YouTube or Twitch gets, tried ones too, comes here as well.

| Field | Type | What it holds |
|---|---|---|
| `chat.author`, `chat.message` | text | The latest chat line of either platform and who wrote it |
| `chat.platform` | text | Where it was written: `YouTube` or `Twitch`; empty before the first |
| `chat.history` | text | The latest chat lines in the order they came, `YT Author: message` or `TW Author: message`, oldest first: 5, or what its node is set to, 1 to 50 |
| `chat.count`, `chat.age`, `chat.showing` | number, number, boolean | As YouTube's, above |

### Simulator Signals

*After 0.5, as an icon under Input sources (plan, section 2.5).*

*Alan, 2026-12-04.* A built-in **Signal Simulator** shows under Input sources as a plugin of its own, next
to Elite Intel and Frameshift Command. The user adds virtual axes (sliders, −1.0..1.0) and buttons (toggles or
press-and-hold) and wires them like any Signal. It is for testing a Synapse or Vizlet without the device
plugged in, building a template for a device the user does not own, and driving a [placeholder](#placeholder-signals)
until a real Signal is dropped on it. It is part of StarVizion itself, so it works with no plugin installed (D3). It
replaces Krondor's Input Simulation Panel.

### Placeholder Signals

> **Replaced for 0.5** by [D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device), in slice 3b of the [refactor brief](build-plan/refactor.md) (built 2026-12-25): the device's node stays with everything it had, marked as missing, and the user picks a device on it and matches its Signals. Placeholders were never built. Do not build them.

*Alan, 2026-12-04.* A Synapse or Vizlet built on one person's devices must work for someone with different
ones: a Vizlet Krondor builds on a VKB stick, used by Alan with a Virpil stick, whose axis and button numbers differ.

- **Exporting or sharing** replaces every device Signal node with a **placeholder Signal**: it keeps the Signal's type
  (axis or button) and, as a hint only, the label it had for the sender ("VKB Gladiator, Axis 2"), but no device
  identity. Templates in the Template Library use placeholders the same way.
- **On import**, every placeholder is listed in **Problems** ("needs a Signal"), with "Show in graph". The user drops
  one of their own Signals from a Device node onto the placeholder node, which replaces it; the wiring behind it is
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

> **Partly replaced for 0.5** by [D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box) and [D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out), in slices 6, 9, 15 and 18 of the [refactor brief](build-plan/refactor.md). Slice 5 is built (2026-12-25): a Synapse has no value outputs and its locals are called Variables. Slice 6 is built (2026-12-25): every input is on a property row, and formulas read the Vizlet's size by name. Written in StarCalc, no loops, and state only inside built-in functions stand. Which part of the script-only editor of D34 stays is asked in the brief.

A **Synapse** shapes Signals: a deadband on a twitchy axis, smoothing, averaging two throttles, combining two axes
into an XY position, turning a fuel percentage into a warning colour. It shows input; it does not toggle things
(D33).

- **Written in StarCalc.** Each property row has a StarCalc formula ([StarCalc](starcalc-expression-engine.md)), with
  Variables for in-between steps. StarCalc is the only place behaviour lives.
- **Typed script** (*Alan, 2026-12-06, [D34](DECISIONS.md#d34-panels-dock-tab-or-tear-off-the-synapse-editor-is-script-only)*). There is no visual drag-and-wire mode; the Synapse editor
  offers blocks (functions and snippets) to insert into the script instead.
- **Inputs** are Signals, each given a name inside the Synapse, and each on a property row. The Vizlet's size needs none:
  formulas read `VizletWidth` and `VizletHeight` (*2026-12-25, Refactor slice 6*). *Krondor,
  2026-12-05 (Render 10):* an input has a **label** (any text, shown on the node) and a **variable** (a StarCalc
  name, what formulas read). *Alan, 2026-12-06 ([D35](DECISIONS.md#d35-build-picks-inputs-name-themselves-names-are-unique-files-carry-two-versions)):* wiring a Signal onto a Synapse, or onto its
  "+ add input", creates the input, its label taken from the Signal ("Axis 1", or the Signal's user-given name) and
  its variable from the label (`Axis1`). Editing the label updates the variable until the variable is used in a
  formula; from then on it stays fixed, so formulas keep working. *Alan, 2026-12-12
  ([D43](DECISIONS.md#d43-graph-connections-are-puzzle-pieces-a-pins-name-is-its-formula-name), built in Render slice
  13b, 2026-12-14):* label and variable become one name, the one formulas read. A wired input is named by its source
  (a Signal by its user-given name, else `Axis1`) and follows it, its Synapse's
  formulas with it; an unwired input is named by hand, and renaming it updates the formulas. Two wired inputs that
  want one name get the device ID (`D3344_080E2000_Axis1`) in front; a name still taken,
  by a Variable too, gets `_2`. Inputs can come
  from different devices: a stick on one device and a twist rudder on another can feed one Synapse.
- **Input defaults** (*Alan, 2026-12-04*). Every number or on/off input on a Synapse has a **default the user sets**
  (number: 0 unless set; on/off: off unless set). An input with nothing wired reads its default. A placeholder Signal
  feeds the input nothing, so the input reads its default until a real Signal replaces the placeholder
  ([Placeholder Signals](#placeholder-signals)). Colour inputs default to white and text inputs to empty text
  (D29).
- **Only the drawing comes out** ([D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out)), of a Synapse
  that takes Engrams ([Engrams and property rows](#engrams-and-property-rows)). No value goes from one Synapse to another.
- **Data flow only.** The graph carries values; it has no events or flow control. A condition is a StarCalc
  expression (`a ? b : c`) inside a Synapse.
- **Synapses chain.** A drawing goes from one Synapse into another. A loop is an error shown in the editor, never at run time.
- **The window.** A Synapse reads `VizletWidth` and `VizletHeight`, in logical pixels
  ([D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box)). It also reads `time` and `deltaTime`.
- **Its own size and place** (*Krondor and Alan, built 2026-12-30, Refactor slice 47, [D108](DECISIONS.md#d108-a-synapse-has-a-drawing-size-of-its-own)*). A Synapse is as large as the Vizlet until it is given a width, a height, an X and a Y, and an anchor: the point of it that X
  and Y place. It is always wholly inside the Vizlet. Inside, everything works as in a window of that size, and nothing it draws goes past its edges. Formulas read `SynapseWidth`, `SynapseHeight`, `SynapseX` and `SynapseY`.
- **State.** Stateful functions such as `smooth()`, `rising()` and `spin()` keep their state per Synapse. A Variable never
  remembers its own last value (*Alan, 2026-12-06, [D33](DECISIONS.md#d33-engram-shapes-are-formulas-synapses-drive-their-settings)*): where memory is needed it lives in the
  source (a chat Signal keeps its last lines) or inside a built-in function.

### One kind of Synapse

There is one kind of Synapse ([D72](DECISIONS.md#d72-one-kind-of-synapse-and-only-its-drawing-comes-out), built 2026-12-25;
before that they were Sensory, Motor or plain). The marks Live and Static went with the NeuroNodes on 2026-12-30
([D109](DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet)).

### Engrams and property rows

> **Partly replaced for 0.5** by Kinesis ([D69](DECISIONS.md#d69-kinesis-placing-and-moving)) and Glia ([D70](DECISIONS.md#d70-glia-effects)), in slices 9, 15 and 18 of the [refactor brief](build-plan/refactor.md). Since slice 9 (2026-12-25) position and rotation are on the Kinesis, and since slices 15a and 15b (2026-12-26) opacity and the drop shadow are on the Glia. The Synapse's own Glow still goes; do not build more of it. The rest is how the app works.

*Alan, 2026-12-04 ([D26](DECISIONS.md#d26-engrams-what-is-drawn-is-its-own-node-synapses-change-it-a-neuronode-is-a-blank-pane)) and
2026-12-22 ([D66](DECISIONS.md#d66-the-in-synapse-switch-and-the-synapse-properties-box)).*

An **Engram** is a stored drawing: a shape and its base look ([Engrams](vizlet-and-node-system.md#engrams)). It has
no input pins. A Synapse is where it is moved and changed:

- **Engram notches.** A Synapse takes one or more Engrams, or drawings of other Synapses. The first is drawn on top.
- **In Synapse switches.** Each property of an Engram has a switch. On, it is a **property row** in the box Synapse
  properties, and the Synapse may change it. Off, the Engram's own value applies. A row changes only the Engrams whose
  switch is on. The Synapse has no property
  row of its own any more: its Opacity went to the Glia in slice 15a, and its Glow in slice 18a. The row its button is on in
  WHEN PRESSED, below, changes nothing by itself.
- **Kinesis** (*built 2026-12-25, Refactor slice 9, [D69](DECISIONS.md#d69-kinesis-placing-and-moving)*). One plugs into a Synapse, and
  one Kinesis can be in several. Its properties are `PositionX`, `PositionY`, `Rotation`, `ScaleX`, `ScaleY`, `PivotX` and `PivotY`, with
  the same switches. Without one, a drawing is in the centre.
- **Glia** (*built 2026-12-26, Refactor slice 15a, [D70](DECISIONS.md#d70-glia-effects)*). One plugs into a Synapse, and one Glia can
  be in several. For now it has only `Opacity`, from 0 to 1, and the drawing is that
  see-through with no Signal; a Signal or formula on the row takes its place, kept between 0 and 1. Every Engram on the Synapse gets
  the same opacity. In a chain of Synapses the opacities of their Glias multiply (ours, for Alan to change). *Since slice 15b* it
  also has the drop shadow: `ShadowAlpha`, 0 being no shadow, and `ShadowX`, `ShadowY` and `ShadowColour`. `ShadowColour` is a colour row, which takes a Signal as an Engram's colour rows do, going from `glia.ShadowColour`
  to the colour picked. In a chain the shadow of the Glia nearest
  the Vizlet counts ([D88](DECISIONS.md#d88-a-nodes-settings-always-apply-and-in-synapse-hands-them-to-the-synapse)). *Since slice 17b* it has a gradient too, and since slice 17c one switch gives the Synapse
  all of it: `GradientAmount`, `GradientType`, `GradientAngle`, `GradientOver` (*slice 17d*; `Fire ? Vizlet : Shape`), `GradientStartColour`, `GradientEndColour`, and `GradientStop1Colour` and
  `GradientStop1Place` for each stop by its number. `GradientStop1Place = 0.5 + Axis1 / 2` moves one stop over the whole bar.
- **A row with nothing on it** changes nothing and shows the value from the Engram's node. A row of the Kinesis or the Glia has the
  box of its node, and a value changed there becomes the row's formula: it counts in this Synapse only (*slice 17a*). A Signal
  dropped on a row with only such a plain value takes its place.
- **Signals on a row.** The first Signal gives the row its formula, by the table below. Every further Signal, of any type,
  is listed under it and changes nothing until the formula uses it. Example: Rotation with two axes,
  `deg(atan2(StickY, StickX))`. × takes one Signal off. Dropped on the name of a Signal of the same type, a Signal takes that one's place
  on every row of the Synapse, and the formulas stay (*slice 38, [D97](DECISIONS.md#d97-a-node-can-be-duplicated-and-a-signal-dropped-on-another-takes-its-place)*).

| Row | An axis or a number | A button | Text | A colour |
|---|---|---|---|---|
| Number | the value | its Released and its Pressed value, `Fire ? 1 : glia.OuterGlow` | refused | refused |
| Rotation | up to 90° either way from the Kinesis's, `kinesis.Rotation + Yaw * 90` | 90° from it while pressed | refused | refused |
| Angle, bend or offset | either way from the node's value, `engram.StartAngle + Yaw * 90` | that far while pressed | refused | refused |
| Size | from nothing to the size on the node, `(Throttle + 1) / 2 * 100` | the same, `Fire ? 200 : engram.Width` | refused | refused |
| On/off | on above 0 | on while pressed | refused | refused |
| Colour | from the Engram's colour (−1) to the picked one (1) | its Released and its Pressed colour | refused | the colour |
| Text, Canvas | the number with two decimals | "on" or "off" | the text | refused |

- **Released and Pressed** (*Refactor slice 39a, [D98](DECISIONS.md#d98-a-button-switches-a-row-between-a-released-and-a-pressed-value)*): a button switches a number, a colour or an option between two values, each with a box
  under the row. Released is the value on the node, in grey, until another is set; a × goes back to it. Pressed starts at something that shows. A
  percentage or an alpha that is full on its node starts at 35% released and 100% pressed.
- **WHEN PRESSED** (*Refactor slice 39b, [D99](DECISIONS.md#d99-when-pressed-one-button-and-what-the-drawing-does)*): one button for the whole Synapse, and what the drawing does
  while it is pressed: Fill in, Change colour, Light up, Brighten, Grow, Appear. Each fills its rows with formulas that read the button by name, such as
  `OuterGlow = Fire ? 1 : glia.OuterGlow`, and switches on what it needs In Synapse. A row with something of the user's on it is left alone.
- **Triggers** (*Refactor slice 43a, [D104](DECISIONS.md#d104-triggers-sound-and-a-plugin-that-reacts-to-an-event)*): an event's `showing` has a piece on the Plugin node that goes wherever a button goes. On WHEN PRESSED the
  drawing appears for the seconds set on the node, with no formula typed: `Visible = YouTubeSuperchatShowing`. The plugin need not be plugged into the Synapse.
  *Refactor slice 43b:* the node also picks which Super Chat tiers turn `superchat.showing` on, all of them at first. One of another tier has its turn, with its author and message, and its `showing` stays off.
  *Refactor slice 44b ([D105](DECISIONS.md#d105-a-sound-is-an-engram-and-its-file-is-starvizions-own-copy)):* on WHEN PRESSED it also plays the Audios on the Synapse once, each time its turn begins.
- **Many buttons, one look** (*Refactor slice 40a, [D100](DECISIONS.md#d100-one-look-for-many-buttons)*): with several buttons on WHEN PRESSED, the Synapse draws its top Engram once for each, in a ring at
  first, or in a row, a column or a grid. The effects read `Pressed`, the button of the copy being drawn: `OuterGlow = Pressed ? 1 : glia.OuterGlow`. StarVizion writes the Multiplier box for it, with
  `Pressed = pick(copy, Button1, Button2, ...)`.
- **Each button its own place and Engram** (*Refactor slice 40b, [D101](DECISIONS.md#d101-each-button-its-own-place-and-engram)*): in the Synapse's editor, BUTTONS gives any of them another Engram that is
  plugged in, a place and an angle, and Place buttons in PREVIEW has them dragged there. The box then has a block for each Engram, with `OffsetX = pick(copy, 0, 120, ...)`. The effects are the same for all.
- **Rows in degrees or pixels** (*2026-12-28, [D95](DECISIONS.md#d95-a-signal-on-a-row-in-degrees-or-pixels-works-without-a-formula)*): how far the
  Signal goes has a box on the row, which writes it into the formula. Rotation also has a round button that turns the other way. For a
  steering wheel of 900° in all, set 450.
- **Text and Canvas** (*Refactor slice 10, [D68](DECISIONS.md#d68-text-box-and-text-canvas)*). A Text box has a Text row, a Text canvas a Canvas
  row. The Canvas row starts empty, and without a formula the canvas draws nothing. Switched off, it keeps a typed formula.
  *Since Refactor slice 50a (2026-12-30, [D110](DECISIONS.md#d110-what-a-first-time-user-sees-has-to-work-as-it-looks)):* where a Text canvas and YouTube meet on a Synapse, an empty one becomes `YouTubeChatHistory`, and History is switched on.
  *Since Refactor slice 14 (2026-12-26, D72):* the items switched on in the plugins plugged in are buttons under the Canvas row.
  Dragged into its formula or clicked, a button writes what a Signal of its type gives a text row, as in the table above
  (`format(YouTubeChatCount, 2)`), joined with ` + `, and at the end with a space between, ` + " " + `.
- **Formula names.** Inside a formula, the Synapse's inputs and Variables are plain names (`Axis1`).
  `engram.<name>` is the value that came in on the Engram being changed (`engram.Colour`, `engram.Width`), whether its
  switch is on or not. `kinesis.<name>` is the number on the Kinesis of this Synapse. Examples: `PositionX = Axis1`;
  `PositionX = kinesis.PositionX + Axis1 / 10`; `Width = Throttle * 200`;
  `Colour = Throttle > 0.9 ? #FF0000 : engram.Colour`. Names are one word with capitals. For the look they are `Visible`,
  `Fill`, `Colour`, `FillAlpha`, `OutlineOn`, `Outline` (its thickness), `DashSpacing` (*since Refactor slice 7a*), `OutlineColour` and
  `OutlineAlpha`. Angles are degrees, clockwise from right (D33). `engram` and `kinesis` exist only in property rows: Variables run once per Synapse, not once
  per Engram.
- **Per Engram** (*Alan, 2026-12-11, [D41](DECISIONS.md#d41-engram-slots-memory-per-engram-a-missing-setting-fails-one-engram-a-gradient-is-kept)*). A formula runs once for every Engram it changes, and its
  `smooth()`, `rising()` and `spin()` calls remember separately for each. One that reads a setting an Engram does not
  have fails for that Engram only, with a warning in Problems. An Engram has one colour since
  Refactor slice 17b (2026-12-27), so the rule for reading a gradient's `engram.Colour` is gone.
- **Position units.** Position X and Position Y have a button each, on the row and on the Kinesis, one setting in two places ([D48](DECISIONS.md#d48-the-synapse-node-engram-properties-box-outputs-box-fit-and-pixels)). **Fit** (the default): 1
  is the Synapse's edge, which is the window's until it has a size of its own, −1 the opposite edge, 0 the centre, each axis to its own edge, so a window that is not square
  turns a stick's circle into an oval. **Pixels**: 1 is one logical pixel from the centre (`PositionX = Axis1 * 200`).
  In Fit the number box shows 100% for 1. Switching converts a plain number, so the drawing stays where it is.
  Filling only X, or only Y, locks movement to one direction. Positive X is right, positive Y is down. Shape settings
  are in logical pixels.
- **The edge is the limit** (*Alan, 2026-12-12, [D42](DECISIONS.md#d42-live-positions-stop-at-the-window-edge-and-engramx-is-in-the-readers-units)).
  After the last Synapse, the pivot, which is the point the position places, stops at the Synapse's edge. Between chained
  Synapses it is not limited.
- **Bars** (*D33*). A bar is a shape preset whose length a Synapse drives. A gradient over the shape is the Glia's
  (*Refactor slice 17b*), and a Synapse can change it (*slice 17c*).
- **Chains.** The drawing goes to the Vizlet or into another Synapse: **XY Position** (position and glow) →
  **Edge Warning** (colour) → the Vizlet. The later one wins, and an empty row changes nothing. A Kinesis on the
  later one moves, turns and scales the whole picture from where it is, around the Vizlet's centre.
- **Straight into the Vizlet** (*Alan, 2026-12-07, [D36](DECISIONS.md#d36-engrams-into-neuronodes-native-presets-old-engram-files-dropped)*). An Engram can also go
  straight into the Vizlet, for a completely static drawing such as a background, drawn exactly as
  stored. A Signal never can.
- **One Engram, several Synapses.** An Engram can feed any number of Synapses; each changes its own copy.

### Where Synapses live

> **Replaced for 0.5** by the database ([D77](DECISIONS.md#d77-everything-the-user-makes-is-in-one-database)), in slice 3 of the [refactor brief](build-plan/refactor.md). What follows is how the app works until then. Do not build more of it. Every part belongs to one Vizlet, one thing in the Library, or one template.

*Files (Alan, 2026-12-04):* every Synapse and every Vizlet is its own file, so any one of them can be
shared with a friend on its own ([Vizlet Persistence](holoframes-and-persistence.md#vizlet-persistence)). Files are
read once at start and written when something changes; rendering and evaluation only ever use what is already in
memory, so separate files cost nothing per frame.

Synapses live in StarVizion-wide libraries, not inside one Vizlet, so one cleaned-up value can feed many
Vizlets ([Libraries](#libraries-and-templates)). A Vizlet that uses a Synapse carries a copy of it when
exported, so it works on another PC.

## When things run: change-driven evaluation

StarVizion does not recalculate everything every frame:

1. The input layer publishes the Signals that changed.
2. Synapses that read a changed Signal, or whose Engrams changed in an earlier Synapse, re-evaluate, in dependency order.
   A Synapse whose drawing comes out the same as before does not pass the change on.
3. A Vizlet is redrawn, whole, when something it draws changed.
4. Only Vizlets whose window is on are evaluated.
5. Everything else keeps its last result and is not redrawn.

Anything that reads `time` or `deltaTime`, and a `smooth()` that has not settled, is **ticking** and is evaluated
every frame while it ticks. *Settled by Krondor, 2026-12-11, StarCalc slice 4:* for now an expression that calls
`smooth()`, `rising()` or (since 2026-12-29) `spin()` ticks for as long as it holds the call, settled or not: `rising()` has to be evaluated
again the frame after it fires to turn false, and telling when a `smooth()` has settled needs a threshold not yet
chosen ([StarCalc — Helper Functions](starcalc-expression-engine.md#helper-functions)).

## Failures

A property row whose formula fails keeps its last good value for that Engram, or else the Engram's own value, by the rules
in [StarCalc — Error Handling](starcalc-expression-engine.md#error-handling) (D41). Everything downstream keeps working with
that value. The Synapse is listed in the Editor's Problems panel with a jump to it in the graph. A Signal whose device was never
seen since StarVizion started reads 0 or off ([D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device)).

## Performance

No hard limits on Synapses, chain depth, drawings or Vizlets. The editor shows a performance readout and gives
soft warnings when something is expensive. The thresholds are open. *Built 2026-12-12 (Render and editor slice 5a):*
the bottom bar shows Synapse evaluations and window redraws per second; both are 0 while nothing changes.

## Libraries and templates

*For 0.5 (slices 28, 29 and 35): using a template copies it straight into the place where it is used, there is one Synapse card, saved Cortexes are in the Library too, and it is a column on the start screen and a tab in the right pane, not a drawer ([D60](DECISIONS.md#d60-the-start-screen), [D75](DECISIONS.md#d75-cortexes-folding-part-of-a-graph-away)). A template that needs a device shows it as a missing device ([D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device)).*

*Decided by Alan, 2026-12-03 ([D23](DECISIONS.md#d23-template-library-and-user-library-ship-in-the-first-release-cortexunit-is-dropped)).*

| Library | What it holds |
|---|---|
| **Template Library** | Ships with StarVizion, read-only: template Synapses and Vizlets, plus Vizlet templates shipped by plugins |
| **User Library** | Copies of templates the user has used, and everything they build |

- **Using a template makes a copy** in the User Library. Copying a Vizlet template copies the Synapses and Engrams
  inside it. The template never changes.
- **The usual path:** start from a Vizlet template, tweak a few Engrams and Synapses.
- **Templates teach:** opening one shows a new user how the pieces fit.
- **Template inputs:** a template has a device nobody owns, named after what it needs ("Throttle"). It shows as missing until the user
  picks their own on its node ([D65](DECISIONS.md#d65-another-device-a-missing-device-an-unplugged-device); built in Refactor slice 29, 2026-12-29). *Before D65 this was a placeholder input that asked for a Signal.*
- **Starter sets** include replicas of Elite Intel and Frameshift Command displays, fed by their data. *Not in the first eight (Refactor slice 29,
  [D60](DECISIONS.md#d60-the-start-screen)), as nothing gives StarVizion game data yet.*
- **Who builds them:** Alan, Krondor and Dominic, as they test StarVizion.
- In the Editor, both libraries are in the Library drawer, filtered All / Synapses / Vizlets
  ([UI Layout](ui-layout.md#bottom-bar)).

## Open

- Which further stateful helpers ship (`hysteresis`, `falling`, `hold`, `rate`, `average`). `rising` is
  decided and `toggle` is dropped (D33). `spin()` and `deadzone()` are built (Refactor slice 22c, 2026-12-29, [D93](DECISIONS.md#d93-spin-adds-up-over-time)).
- Whether every typed Synapse must convert to a graph and back without loss.
- Each shape preset's settings (Alan, D33), and how far Formula shapes go: Alan expects them to draw much more than
  the fixed shapes; worked out as StarCalc grows.
- Performance warning thresholds.
- Trackpads: likely per-finger X/Y axes plus a touch button; check real device data first.
- Friendly names from BindForge ("axis 6" shown as "right controller slider"); BindForge would need to export them.
