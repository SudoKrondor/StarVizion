**HoloFrames, and showing and hiding a Vizlet: Krondor and Alan, 2026-12-31**

The main points of their discussion, as Krondor wrote them down. It took the place of answers to the three questions on HoloFrames of 2026-12-30.
What came of it is [D113](../DECISIONS.md#d113-a-holoframe-turns-its-vizlets-on-and-off-and-shows-and-hides-them), slice 31 in [refactor.md](../build-plan/refactor.md). Krondor headed the message "Slice 46", which is Text direction; what it says is about slice 31.

> ON/OFF means running / not running
> visible/invisible means vizlet is running, but either vizible or completely transparent and click-through enabled (effectively hiding from the screen)
>
> ---
>
> ## HoloFrame
>
> - HoloFrame allows a group of Vizlets to be visible/invisible all at the same time.
>
> - The HoloFrame allows Vizlets to be enabled with Start of the HoloFrame regardless of individual settings per Vizlet in the group.
>
> - The trigger for HoloFrame visible/invisible can be either start from the StarVision much like we start individual Vizlets or a signal from a plugin such as Elite Dangerous game. When the user is on the Star Map the HoloFrame turns off it's children. Subject to ED plugin.
>
> - Vizlets remember their positions, HoloFrame controls visibility of the group.
>
> - HoloFrame takes a plugin that can send visible/invisible state, and Vizlets can receive this state as a switch to make themselves visible/invisible.
>
> - HoloFrame appears in the library same as Vizlets.
>
> - If user deletes one of the vizlets that belongs to a HoloFrame we show a warning, and if they agree to delete it, we delete from everywhere, HoloFrame and StarVizion.
>
> - HoloFrame does not control the position of the Vizlets (we have decided against that). It only controls visible/invizible state for each Vizlet in the group.
>
> - N HoloFrames can run at the same times, and are not dependent on one another. The visibility of the Vizlets withing is controlled by whatever trigger each HoloFrame is configure for.
>
> - Elite Intel or FrameShift command plugins will have the game state, but we would need a small Elite Dangerous plugin that sends the state, so that users are not required to run Elite Intel or FrameShift Command for this information. These plugins are not part of this refactoring. But planned for the near future after the refactoring is complete.
>
> - If the same Vizlet ends up in more than one HoloFrame it stays vizible unless all HoloFrames that reference it signal it to hide.
>
> - If Vizlets were started by HoloFrame and that HoloFrame get's turned off, all it's children are getting turned off. (not set invisible, turned off completely).
>
> ---
>
> ## Show/Hide Vizlet animation and behavior.
> This is specifically when triggered by a state. Not when user turns them on or off.
>
> - The Vizlet window does not change geometry or being turned off. Because this will cause problems in OBS. Instead it becomes fully transparent with click through state on if it is off in the vizlet settings. Effectively dispreading from the view but still visible to OBS and Desktop+
>
> - The visible/invisible can be animated with a fade in/out or motion and it is property of the Vizlet - the last node in the chain. HoloFrame only changes state of the Vizlet, does not run the code for show/hide animation.
>
> - Vizlet windows must have the unique names because OBS and Desktop+ identifies the window by the window title.

**Krondor's answers to our questions about it, the same day**

1. *A Vizlet was already on before its HoloFrame started. Does it go off with the HoloFrame? We assumed it stays on.*

   > yes. Your assumption is correct.

2. *A Vizlet is in two running HoloFrames and one is turned off. Does it go off? We assumed it stays on until the last one is off, the same as the rule for hiding.*

   > yes. all HoloFrames have to signal "hide" for it to hide. If one is telling it "show" it remains shown.

3. *Where does the user set a HoloFrame's trigger?*

   > HoloFrame get their own Editor. Similar to Vizlet Editor, but only thing that is available there are the Vizlets and plugins that have game state triggers.

4. *Did you also settle the pivot for vertical text (slice 46)?*

   > We did not settle it because we need to see it in action having both direction and pivot available.

**Krondor on triggers, at the start of slice 31b, the same day**

The main points of three messages, in our words. What came of them is in D113 under "The words, which are never mixed up" and "Two types of trigger".

1. On "the last node in the chain", and on our pick that the HoloFrame's rule wins:
   - The words are about the diagram inside a Vizlet. Showing and hiding are settings of the Vizlet, not of its Synapses, as a Vizlet can have any number of Synapses.
   - A Vizlet for raids is controlled by a trigger from Twitch, or any plugin, inside the Vizlet. If the HoloFrame is OFF, everything in it is OFF. A user may have one HoloFrame for the game and another for OBS. So "the HoloFrame wins" assumes too much.
2. On ON and OFF:
   - OFF does not mean invisible. OFF means that the window is not there at all and cannot be captured. Hide and show are not the same as ON and OFF, and we have to be careful with these words.
   - OBS cannot capture a window again that was OFF. So the window is ON but hidden, a transparent panel that OBS still captures, and on "show" it does its thing.
3. On triggers, of which there are two types:
   - A: a raid, a Super Chat, bits. The signal is sent, the animation plays and ends, and does not play again until the signal is sent again.
   - B: show/hide. It controls whether the Vizlet can be seen, and plays no animation but that of showing and hiding, such as a fade.

Krondor then approved the rules in D113, that a Vizlet taken out of a HoloFrame that is ON stays ON, and the plan of the editor.
