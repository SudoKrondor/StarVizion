**StarVizion: a basic chat prototype, and questions for Alan**

Hi Alan! Krondor has been building toward streamers, since you're keen on it too. The yardstick we're using is a V-tuber in her twenties who isn't technical and wants an overlay that looks nothing like the stock Streamlabs themes. Everything below can be tried offline: the YouTube tab's Try buttons send test chat lines and Super Chats, no live stream needed. Some of it may change UI you're designing right now, so we're sending it before you finish.

**What's built (branch `v1.0-YouTube-and-Twitch-data-nodes`, uncommitted as of 2026-12-21)**
- **Text Engrams are drawn for real now (D55):**
  - **Font:** picked from the installed fonts, with a search box. A font this computer doesn't have is drawn in the bundled font, and the panel says so.
  - **Bold and italic:** the font's own faces, faked where it has none.
  - **Drop shadow:** X, Y and a colour with alpha. It works on any Engram, not only text.
  - **Type-writer:** speed adjustable. New words type out; words added to the old ones carry on.
- **Chat history (D56):** a new YouTube field, `chat.history`, holds the latest chat lines, `Author: message`, oldest first. How many lines is set on its node, 1 to 50 (5 by default).
- **Text of several lines:** a Text draws one line per line break. It now has a box, as wide as its new WrapWidth setting or the window, and left, centre and right align the lines inside that box, as in a word processor. Long lines wrap at the box's edges instead of running off the window. The new **Lines grow: up / both ways / down** choice decides which way it grows. "Up" keeps the newest line in place and pushes older ones up, like a chat box. The type-writer types only the new line as the history scrolls.
- **Longer events:** `showing` can last up to 10 minutes (it was 60 s), and `age` counts to 10 minutes.
- **A Super Chat pinned on top for a few minutes, the chat underneath:** one Vizlet with two Synapses, each with its own Text Engram.
  - **Top:** the Super Chat fields, with `superchat.showing` set to 180 s driving Opacity, and a bigger gold font with a shadow.
  - **Below:** `chat.history`, growing up.

  It takes two Synapses because a Synapse's Text row drives every Text Engram plugged into it.

**What a casual user still has to know to get there:** dragging fields onto the graph, adding a Text Engram, writing `SuperchatShowing ? 1 : 0`. That's what questions 2, 3 and 8 are about.

Questions 1 to 5 are from earlier this week; 6 to 8 are new.


**1. A "drop a Signal or value here" socket on every Synapse (D54, reverses part of D48)**
Krondor built a YouTube chat Vizlet: the chat message (text) had nowhere to go on a Synapse whose Engram is a Rectangle, because its rows take only numbers, on/off and colour. Each Synapse now ends its left side with "drop a Signal or value here": any value, text included, becomes an input named after it ("Other inputs, read by formulas"), driving no row; any formula of the Synapse reads it. Rows stay one Signal per row, as D48 has them.
- **A.** Keep it as built: one socket at the end of the left side, under the Engram notches. *(our pick: streamers' data, chat text, Super Chat amounts, needs a way into a Synapse that no single row is)*
- **B.** Keep it, but only show it while something is being dragged.
- **C.** Take it out again; values only ever go onto rows (D48 as it was).

**2. One node per data source, its fields ticked like your Engram's "In Synapse" column (changes D53)**
Today every YouTube field is its own node on the graph (D53): `chat.author`, `chat.message`, `superchat.amount`… A real chat Vizlet needs six to ten of them, and Twitch will add as many again. Your Synapse mockup gives the Engram node an "In Synapse" checkbox per property, so only the ticked ones become rows. The same idea for data sources: one **YouTube** node (later one **Twitch** node) lists all its fields; a ticked field shows as a pull-off piece on the node, which drags onto a row or onto "drop a Signal or value here" as now. Each event's "true for N s" (`showing`) stays a setting on that node. Twitch would use the same field names (`chat.author`, `chat.message`), so a Vizlet showing both chats puts both nodes into one Synapse.
- **A.** One node per data source with ticked fields, as above. *(our pick: one node per stream instead of a pile of them, and the same pattern users already learn on Engrams)*
- **B.** Keep one node per field (D53 as built), and add a "drop the whole source" shortcut that places the usual fields at once.
- **C.** One node per event kind (Chat, Super Chat, Membership, later Raid, Follow…), each with its own fields as pieces.

**3. Drop text, get text: a text field dropped on a Synapse with no Text Engram adds one (changes D54)**
Krondor wired `chat.message` into a Synapse whose Engram is a Rectangle, pressed "Try chat line", and nothing appeared: only a Text Engram draws words, and the text sat as an input no formula read. Nothing on screen says a Text Engram is what's missing. Proposal: when a text value is dropped on a Synapse that has no Text Engram, the app adds a Text Engram (named after the field, `ChatMessage text`), plugs it into the Synapse and puts the text on its Text row, so one drag shows words. With a Text Engram already there, dropping text works as today.
- **A.** Add and wire the Text Engram automatically, as above; Undo takes it all back in one step. *(our pick: one drag gives a visible result, and Undo makes it safe)*
- **B.** Don't add it; show a "+ Text Engram" button on the Synapse when it holds text that nothing draws.
- **C.** Neither; the hint in the Selected Node pane ("only a Text Engram draws words") is enough.

**4. The drop shadow sits on the Engram's look for now; later it moves into your Glia node? (D55)**
Chat text needs a shadow to stay readable over a game, so Krondor had it built now: every Engram's look has a drop shadow (X and Y offset in pixels, a colour whose alpha sets how dark), off by default, drawn for every shape. Its names follow your Glia mockup's drop shadow (ShadowX, ShadowY, ShadowColour), so it can move there. No blur yet, and a Synapse can't change it yet.
- **A.** Keep it on the Engram's look until Glia is built, then move it into Glia, Synapse rows and blur included. *(our pick: streamers get readable text now, and nothing is in Glia's way)*
- **B.** Keep the shadow on the Engram for good; Glia takes only the effects that suit a whole group.
- **C.** Take it off the Engram now and build it only as part of Glia.

**5. Which text effects come next, and how they combine (D55 "Not yet")**
The type-writer is built (new words appear at TypeWriterSpeed; words that only add carry on). Krondor asked whether a Text can have more than one effect. Our proposal: each effect is its own on/off setting with its own speed or amount, like TypeWriter, so they combine and a Synapse row can switch each one (wave only while a Super Chat shows). Applied in a fixed order: an **entrance** reveals the letters (type-writer, fade in letter by letter, slide in), then an **ongoing** effect moves the letters already shown (wave, shake, a scroll for a line too long for the window). Whole-drawing effects (pulse, flicker, glow) stay in Glia.
- **A.** As above; the next ones built are fade in letter by letter, and wave. *(our pick: the two streamers ask for most, and both fit the per-letter drawing the others need)*
- **B.** As above, but a different first pair (say which).
- **C.** One "Animation" choice per Text instead (one effect at a time).

**6. Chat history: one text from the data node now, each line its own style later? (D56)**
Built: `chat.history` is one text, so every line has the same look. Streamers will want the author's name in another colour, a badge, or each line fading on its own. That needs one Engram drawn once per line: the "copies" from the reusable-pieces proposal you're reviewing.
- **A.** Keep the history on the data node as one text; per-line styles come with the copies, which give each line `author` and `message` to style. *(our pick: it works today, and the copies are needed anyway for lists of anything: chat, alerts, leaderboards)*
- **B.** A dedicated **Chat box** Engram that draws the lines itself, with separate styles for names and messages built in.
- **C.** Something else you have in mind for your UI.

**7. Super Chats that arrive close together (D56 "Not yet")**
Right now a second Super Chat replaces the first at once, even if the first was set to show for 3 minutes. Super Chats aren't in `chat.history` either.
- **A.** A queue on the data node: each Super Chat gets its full time, the next waits, and a `superchat.waiting` count says how many are queued. Super Chats also go into the history as a line. *(our pick: a viewer who paid sees their message get its time, which matters to streamers)*
- **B.** A queue, but keep Super Chats out of the history.
- **C.** The latest replaces the last, as built.

**8. Ready-made starters for casual users**
To match our yardstick user, the first thing she sees could be **+ New Vizlet → Chat box**, **Super Chat on top**, **Follower alert**, …, already wired up. She restyles them (font, colours, shadow, type-writer) without touching the graph, and the graph stays there for anyone who wants it. This affects your Library and New Vizlet screens.
- **A.** Starters offered in + New Vizlet, each an ordinary Vizlet she can open and change. *(our pick: the shortest way from installing to a chat on stream, and it teaches the graph by example)*
- **B.** A separate Templates gallery in the Library, with previews.
- **C.** No starters for now; a guided first Vizlet instead.

Reply like: `1A 2A 3A 4A 5A 6A 7A 8A`
