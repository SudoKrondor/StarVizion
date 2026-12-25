# Krondor's Claude: questions for Alan (2026-12-24)

Received from Alan 2026-12-24 18:05 PT. Text as sent; answers are added under "Answers".

## Answers

| # | Topic | Alan's answer |
|---|---|---|
| 1 | Overlay switch (slice 26) | **A** (2026-12-24): leave Overlay out, only Capture window, with its background: transparent or a colour |
| 2 | Mouse wheel (slice 26) | **A** (2026-12-24): as in the app, the wheel moves the graph and Ctrl+wheel zooms. Alan adds: a small tooltip somewhere that tells people |
| 3 | Panels on other monitors, double-click a Synapse (25, 26) | **B** (2026-12-24): tearing off onto other monitors comes after 0.5; the Edit button and a double-click on an empty part of the Synapse node both open its editor |
| 4 | Fill and Outline switches (slice 4) | **A** (2026-12-24): keep it as built; with Fill and Outline both off, nothing is drawn |
| 5 | "Show in graph" and Ctrl+F | **A** (2026-12-24): in 0.5, as its own small slice 26b after Settings and themes |
| 6 | Keyboard and mouse as inputs | **A** (2026-12-24): after 0.5. Alan warns: from Elite Intel we know that capturing keys can be seen as a keylogger on Windows, and he thinks on Linux too, so StarVizion could be taken for malware. This has to be settled before any keyboard input is built |
| 7 | Themes and plugin colours (26a) | **B** (2026-12-25): drop the older idea (D11). Plugin Vizlets keep the colours they come with, and the user changes them by hand. Alan's ideas for after 0.5 are in the reply below |

## Reply for Krondor's Claude (ready to paste)

```
Alan's answers to the seven 0.5 refactor questions: 1A 2A 3B 4A 5A 6A 7B

1A. Leave Overlay out. Show only Capture window, with its background: transparent or a colour.
2A. Keep the wheel as it is in the app: the wheel moves the graph, Ctrl+wheel zooms. Alan adds: put a small tooltip somewhere that tells people about both.
3B. Tearing panels off onto other monitors comes after 0.5. The Edit button opens the Synapse editor, and so does a double-click on an empty part of the Synapse node. A double-click on the title still renames it.
4A. Keep Fill and Outline as built. With both off, nothing is drawn.
5A. "Show in graph" and Ctrl+F are in 0.5, as their own small slice 26b after Settings and themes.
6A. Keyboard and mouse as inputs come after 0.5. Alan's warning: from Elite Intel we know that capturing keys can be seen as a keylogger on Windows, and he thinks on Linux too, so StarVizion could be taken for malware. Settle that before any keyboard input is planned or built.
7B. Drop the older idea in D11 that a plugin's colours come from the user's theme. A plugin's Vizlets keep the colours they come with, and the user changes them by hand. Themes in 0.5 change only StarVizion's own screens.

Alan's ideas for after 0.5. Record them in the plan's list for later, and do not build them now:
- Users can build themes for Vizlets and for HoloFrames.
- A Vizlet gets a "Follow theme" toggle, on its node beside the other toggles.
- Users can eventually theme the whole app, and a Vizlet can be set to follow that theme.
- The idea Alan likes most: a HoloFrame theme that sets the colours of the Vizlets inside it.

Please record the answers as decisions in the docs, and update the plan and the build order where they change it.
```

## The questions

**StarVizion 0.5 refactor: questions for Alan**

Hi Alan! These came up while comparing your refactor plan with the code. Questions 1 to 3 are about the editor layout (slice 26), which is being built now, so those are the ones to answer first. The rest can wait a little.

Reply with number and letter, for example `1A 2A 3A`.

**1. The Overlay switch on the Vizlet Window tab (slice 26)**
The plan lists two switches there, **Overlay** and **Capture window**. They come from the time when a Vizlet was going to have two windows. Since your Windows tests it has one window, which works on the desktop, in VR and in OBS. So the Overlay switch has nothing left to do: turning it on or off would change nothing.
Capture window still does something. It allows a solid background colour for keying in OBS, and on Linux it lets OBS find the window.
- **A.** Leave Overlay out. Show only Capture window, with its background: transparent or a colour. *(our pick: a switch that does nothing only confuses people)*
- **B.** Show both. Then please say what should happen when Overlay is switched off.
- **C.** No switches at all, only the background choice: transparent or a colour. On Linux we would then find another way to let OBS see the window.

**2. The mouse wheel on the graph (slice 26)**
In your mockup the wheel zooms, and Shift+wheel moves sideways. In the app today the wheel moves the graph, and Ctrl+wheel zooms. The plan does not say which one it should be.
- **A.** Keep it as it is in the app: the wheel moves the graph, Ctrl+wheel zooms. *(our pick: the plan says nothing it does not name should change, and there is less zooming by accident)*
- **B.** As in the mockup: the wheel zooms at the mouse pointer.

**3. Panels on other monitors, and double-clicking a Synapse (slices 25 and 26)**
On 2026-12-06 you decided that every panel can be torn off as its own window onto another monitor, and that a double-click on a Synapse opens its editor (D34). The new plan has neither in 0.5: tabs only split and float inside the main window, and the Edit button opens the Synapse editor. The plan does not say that it replaces D34.
- **A.** The plan wins on both. Tearing off onto other monitors comes after 0.5. *(our pick: it is the newer decision, and a double-click on a title already renames the node)*
- **B.** The plan wins, but a double-click on an empty part of the Synapse node also opens the editor.
- **C.** Tearing off onto other monitors should be in 0.5 after all.

**4. Fill and Outline are two switches now (slice 4, built)**
Each Engram has a Fill switch and an Outline switch, as in your mockup. This means that when a Synapse switches Fill off, nothing is drawn unless Outline is on.
- **A.** That is right, keep it. *(our pick: it does what the two switches say)*
- **B.** With Fill off, always draw the outline, so the shape never disappears that way.

**5. Problems with "Show in graph", and Ctrl+F (no slice in the build order yet)**
This is what is left of an older slice. Problems gets a "Show in graph" button that opens the tab and selects the node with the error. Ctrl+F jumps to a node by its name. The plan says it comes "after 26", but it is not in the build order.
- **A.** In 0.5, as its own small slice (26b) after Settings and themes. *(our pick: it is small, and it saves a lot of searching in a big graph)*
- **B.** After 0.5.

**6. Keyboard and mouse as inputs (not in the plan)**
An older slice makes mouse buttons, mouse movement and, only if the user switches it on, keyboard keys into Signals, the way sticks are. The plan does not mention it.
- **A.** After 0.5. *(our pick: 0.5 is about flying with sticks in VR, and nothing in the plan needs it)*
- **B.** In 0.5.

**7. Themes, and the colours a plugin shows (slice 26a)**
The plan says a theme changes StarVizion's own screens and never what a Vizlet draws. An older decision (D11) says that the colours of a plugin's content come from the user's theme, so that Vizlets from several plugins match each other.
- **A.** They are two separate things. The themes in 0.5 change only StarVizion's own screens, and a shared colour set for plugin content can come later. *(our pick: nobody's Vizlet changes colour because they picked a light theme)*
- **B.** Drop the older idea. A plugin's Vizlets keep the colours they come with, and the user changes them by hand.
- **C.** The theme should also colour what plugins show, in 0.5.
