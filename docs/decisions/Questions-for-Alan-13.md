**Questions for Alan: the Plugin node (Refactor slice 13)**

The plan says slice 13 is shown to you and Krondor before it is built, because the plugin's description becomes part of the public plugin interface. Here it is, with five questions. Reply like `1A 2A 3A 4A 5B`, and add a line where you want something changed.

**What slice 13 does.** A plugin fills in one description. StarVizion builds the Plugin node from it: folding groups, and a row for each item with its live value and an In Synapse switch. Dragging the plugin's icon from Input sources onto the graph makes the node. The node plugs into a Synapse, and the switched-on items can then be used in that Synapse's formulas. The node for each single YouTube field goes. Krondor split the slice in two:

- **13a:** the description, YouTube filling it in, the node, its socket on the Synapse, the formulas, and the icon dragged onto the graph.
- **13b:** the connection under the icon (key, address, Connect, Try buttons) built from the description, a Library card for each plugin, and the Selected Node pane.

**Before you start that build:** Vizlets with YouTube fields lose those fields and their wires. Nothing is converted, because every Vizlet so far is test data (Krondor, 2026-12-26).

**What a plugin says about itself**

- **Who it is:** an id that never changes (`youtube`), its name, its version, and its icon. In 0.5 the icon is a coloured button with letters: red with YT. A real picture can come later.
- **Its groups,** each with a title and whether it starts open: CHAT, SUPER CHAT, MEMBERSHIP.
- **Its items,** each with:
  - an id, such as `chat.author`. It never changes, because saved Vizlets use it.
  - the word on its row: Author.
  - its type: number, on/off, colour or text.
  - how it behaves over time (question 2).
  - a number the user sets on the node, where it has one: the seconds of a Showing (1 to 600, 5 at first) and the lines of a history (1 to 50, 5 at first).
  - one line on how to use it, shown when the mouse is over the row (the app has no notes on screen).
  - whether it starts switched on in a new node.
- **For a streaming plugin, its connection:** the boxes it needs, such as the key (shown as dots) and the stream's address; its Try buttons; and its "Type your own" forms.

YouTube keeps every item it has today, also those the mockup leaves out: `connected`, `status` and the three `age` items.

**1. Is that the right list?**

- **A.** Yes, build it like this. *(our pick: it has everything the mockup's node and connection show, and more can be added later without breaking a plugin)*
- **B.** Something is missing or too much. Tell us what.

**2. "How to use them, and what kind of effect they have"**

We read "kind of effect" as how an item behaves over time:

- a **value**, such as the author;
- a **count**, which rises with each event;
- an **age**, the seconds since the last event, which keeps changing;
- a **Showing**, on for a while after each event;
- a **history**, the last few lines.

StarVizion needs to know this, for example to keep redrawing while an age is counting.

- **A.** Yes, that is what you meant. *(our pick: it is what Showing and history need to get their number on the node)*
- **B.** You meant something else, such as what an item does in the Synapse. Tell us.

**3. The names in formulas**

Today's names stay: `chat.author` is `ChatAuthor`. When two plugins on one Synapse both have one, such as YouTube and Twitch both with a chat author, they need different names.

- **A.** The plugin's name goes in front only when two names clash, and then on both: `YouTube_ChatAuthor` and `Twitch_ChatAuthor`. *(our pick: it is how device Signals and YouTube fields work today, and the usual case stays short)*
- **B.** A plugin's names always have its name in front, as the mockup has for Twitch (`TwitchChatAuthor`), but YouTube keeps its short names.
- **C.** Every plugin, YouTube too, always has its name in front: `YouTubeChatAuthor`.

**4. Several plugins on one Synapse**

The mockup lets several plugins plug into one Synapse, which a combined YouTube and Twitch chat needs.

- **A.** Several plugins, but not two of the same one. A second YouTube node on the same Synapse is refused with a short message. *(our pick: two YouTube nodes there would give every item twice, under the same names)*
- **B.** One plugin per Synapse.

Two YouTube nodes on different Synapses of one graph work either way, for example one keeping Super Chats on for two minutes and another showing ten lines of chat.

**5. The gap until slice 14**

The Plugin node has one piece for the whole node and none for each item. So after slice 13, an item is used by typing its name in a formula, such as `Canvas = ChatHistory`. Slice 14 adds the item buttons at the Canvas row, which you drag into the formula. Today a YouTube field can be dropped on a row and works without typing.

- **A.** Keep the order. Slice 14 comes in round 12, and until then items are typed.
- **B.** Do slice 14 straight after 13a and 13b. *(our pick: it needs only slices 10 and 13, which will be done, so moving it costs nothing and closes the gap)*

**For you to know, no answer needed:** what goes into the public plugin interface now is only this description. How StarVizion runs a plugin (asking it for values, connecting, the Try buttons) stays inside StarVizion until the plugin trial in D8 decides how a plugin is called. That keeps what third-party developers depend on as small as possible.
