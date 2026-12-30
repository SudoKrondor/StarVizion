**NeuroNodes go: Krondor and Alan, 2026-12-30**

Their chat, as Krondor passed it on. What came of it is [D109](../DECISIONS.md#d109-no-neuronodes-drawings-go-straight-into-the-vizlet), slice 48 in [refactor.md](../build-plan/refactor.md), with slice 47 right after it.

> **Krondor:** I am still not sold on the idea of NeuroNode. It seems like an unnecessary extra clutter that serves no purpose.
>
> **Alan:** Okay, so if we drop that, then you figure the synapses and engrams should go straight to the Vislet?
>
> **Krondor:** yes. Engrams that are static can go straight to Vizlet. (no animation = no Synapse). A Synapse output goes straight to Vizlet. Also their position in the stack - indicates which one is on top of another. That be your layers.
>
> **Alan:** That would allow for one less thing to manage
>
> **Krondor:** size and position on Synapse will allow you to make animation areas that are smaller than the Vizlet and position them relative to one another. (this is something that margin alone does not solve at all).
>
> **Alan:** I think too that as long as we don't end up piling on any new features to the Vislet node itself, and we keep it all back in the Synapse, we should be fine.
>
> **Krondor:** Vizlet's job is to display layers that are provided to it. Synapse job is to combine the elements and data. and animate / trigger it. Engram job is to provide a thing (text, canvas, shape, png, or audio). The other elements are connected to Synapse (Glia, Kinesis, and whatever else might be). Crotex is a reusable component.
>
> the color squares represent Synapses layered, anchored and with different sizes. Let's say that green one gets running text. The text would be bound inside that area, not the entire Vizlet window. You can build the whole full screen HUD if you want to.
>
> **Alan:** so that whole "area" is a vizlet and the colored boxes are your synapses?
>
> **Krondor:** yep
>
> **Alan:** that would give even more flexibility
>
> **Krondor:** when you drop a synapse, it will by default take the whole Vizlet. But you can adjust size, anchor and which one on top of another. Exactly. And it does not require extra nodes. You can take game like Elder Scrolls Online, and completely replace the HUD with your own full-screen vizlet if you want to. (that would require ESO plugin, but you can)
>
> **Alan:** yeah. ok, so are we at a place that we can refactor that?
>
> **Krondor:** yes. I believe so. It will be better to do this sooner than later.
>
> **Alan:** i agree

Krondor's picture, the whole area being the Vizlet and each colour a Synapse:

![Four Synapses of different sizes on top of each other in one Vizlet](synapse-size-2026-12-30/synapses-stacked-in-a-vizlet.png)
