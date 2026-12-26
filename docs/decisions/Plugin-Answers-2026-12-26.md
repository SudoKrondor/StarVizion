**Answers on the Plugin node (Refactor slice 13), 2026-12-26**

Alan's answers to [Questions-for-Alan-13.md](Questions-for-Alan-13.md), as Krondor passed them on, then Krondor's own on
Elite Intel, Frameshift Command and Twitch. Recorded as D83 in [DECISIONS.md](../DECISIONS.md).

## Alan's answers

> Go ahead and build it, with these changes.
>
> **The description:** A, build it like this. One concern from Alan: is it enough for Elite Intel and Frameshift Command?
> Alan wants both plugged in before 1.0, not necessarily in 0.5. Before you build it, check the description against what
> those two apps can really send. Make sure these can be added later without breaking a plugin:
>
> - a list whose entries each have their own details, such as a route
> - the game mode
> - "not running", when the app is closed
>
> **"What kind of effect they have":** Alan meant something wider, namely what a plugin makes available to StarVizion and
> what StarVizion can do with it. Your list of how items behave over time is fine for YouTube, so build it. But do not
> treat the description as final or public until Alan and Krondor have talked about how Elite Intel and Frameshift
> Command send their data.
>
> For that talk:
>
> - Alan's example: Elite Intel sends a plotted route with its number of stops, which ones are fuel stars, which are not,
>   and where a neutron star is coming up. A Vizlet draws it and keeps up as it changes.
> - Alan's idea: Elite Intel writes JSON and sends it to StarVizion, where the Elite Intel plugin turns it into items that
>   formulas can use.
> - The data comes in labelled bundles, such as ship, cargo and route. Our suggestion is that a bundle is one of the
>   plugin's groups.
> - The plugin does not say which Vizlet the data is for. Each Vizlet picks the items it needs with its own Plugin node.
>
> **Names in formulas:** C. Every plugin always has its name in front, YouTube too: YouTubeChatAuthor, TwitchChatAuthor.
> This replaces the plan's rule that today's YouTube names stay the same.
>
> **Several plugins on one Synapse:** A, for example YouTube and Twitch in one combined chat. One addition: whether a
> plugin can be used more than once is up to that plugin, so the description must be able to say it.
>
> - YouTube may need more than one channel, for someone who streams to several. Alan expects Twitch to allow only one.
> - Our suggestion: one YouTube channel in 0.5, with room in the description for more. Each channel would then need its
>   own name in formulas. A second node for the same channel on the same Synapse is still refused.
> - Several nodes of one plugin in different Vizlets, or on different Synapses, always work.
>
> **Order:** up to you and Krondor. Alan is fine with typing the names until slice 14.

## Krondor's answers

On Elite Intel, Krondor pointed to its Android Remote HUD, whose protocol is documented and which a third-party developer
is bringing to iOS. Should the Elite Intel plugin be a drop-in that draws by itself, or give data for users to arrange,
which most users could not do? Then, with the spelling tidied:

> I think we should leave FrameShift Command alone, at least for now. Dominik (FrameShift Command developer we collab
> with) has his own thing for VR. I do not think adding that to StarVizion will bring values to the users. Instead we
> should add the data thing for Twitch similar to that of YouTube. And later discuss triggers for events such as raids,
> subs, follows, bits etc.

Slice 13a was approved as planned, with the connection part of the description moved to 13b. Slice 14 keeps its place
in round 12.

## What Elite Intel and Frameshift Command send today

Checked in their code before the description was built, read only.

- **Neither has a feed StarVizion could read today.** Elite Intel's local socket answers requests, and only from
  Frameshift Command. Its Mobile HUD (`docs/integration/MobileHudProtocol.md` in Elite Intel) is a feed, paired with a QR
  code and a token, which sends cards (rows of values, progress bars and tracks, each with a state), one line of text,
  whether the game is running, and a palette. Its words are final and already translated.
- **A route.** Frameshift Command's waypoints each have a system, its address, coordinates, distance, fuel, whether it is a
  neutron star or a refuel stop, jumps, and more; an unknown value is empty. Elite Intel's route legs have the star's
  name and class, whether it can be scooped, jumps left and coordinates, and a list of neutron legs. Its cargo is a list
  of name, count and whether it is stolen.
- **The game mode.** Elite Intel reads Solo, Open or Group, and where the player is (16 situations, such as docked or
  in supercruise). Frameshift Command has Legacy, Live and Live Odyssey, and what the HUD is showing.
- **Not running.** Elite Intel knows whether the game is running, and its connection ends when it stops. Frameshift
  Command says whether it is there.
- Elite Intel writes its status about 8 times a second, changed or not. A star system's address is a 64-bit number, so
  both send it as text.

**What this means for the description.** Every one of the three can be added later without breaking a plugin, because
the description's types can only gain new kinds:

- a route, as a new kind of item that is a list, each entry with its own items;
- the game mode, as a new type that is one of a few words;
- "not running", as a state of the whole plugin, which every item can read as empty.

A plugin's labelled bundles (ship, cargo, route) fit its groups as they are.

## For the talk between Alan and Krondor

- Alan's route example, his JSON idea and the bundles as groups, above.
- **Elite Intel's Mobile HUD cards as a ready-made drawing** (our suggestion): the cards are drawn for the pilot, so a
  Vizlet could take a card whole and plug it into a NeuroNode, as a template, and a user arranges nothing. The single
  items stay there for those who want to build their own. Cards would be a second thing a plugin offers, beside its items,
  which the description can gain later.
- How StarVizion connects to Elite Intel: through the Mobile HUD's pairing, by QR code and token, or through a new
  socket of its own. Either way StarVizion only reads: it never sends the game input or reads its memory.
- Twitch: what its plugin has, like YouTube's chat, and later its events.
