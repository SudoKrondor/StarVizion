**Proposal for Alan: fewer nodes for one drawing, a reusable piece, and a turned copy**

Screenshots: `setup.png` (the graph) and `vizlet.png` (the result: a throttle scale, a vertical line with a mark at each end, and a chevron that moves along it).

**What I ran into**

To draw that scale I needed three nearly identical chains, Engram → Synapse → NeuroNode, one per line (Vertical Line, Max Marker, Min Marker). The chevron needed a fourth. That makes 12 nodes plus the Signal for one small indicator.

- **Why three Synapses:** D33 says every Engram on a Synapse gets the same changes ("different movement needs separate Synapses"). The two marks need different Y values, so each needs its own Synapse, even though all three lines are static.
- **Why three NeuroNodes:** D43 says one NeuroNode takes exactly one drawing. So every NeuroNode in the graph has one input and one output. As a user I ask myself what the node is for, if all it does is pass the drawing on.
- **Nothing is reusable:** the scale cannot be saved and dropped in again as one thing. A second throttle means building the same 12 nodes again.
- **A horizontal copy** means building it all again and swapping X and Y by hand.

D27 (graph groups: box, collapse, save to the Library as `.svgroup`) already points at part of this. It is stored in `model` but not built in the editor yet, so this is a good time to settle what it needs to do.

---

**1. Placing several Engrams with one Synapse** (why the scale needs three Synapses)

- A. Keep D33: one Synapse per movement.
- B. A row can be split per Engram. The Y row reads "Max Marker: 100, Min Marker: −100, others: own value". The scale becomes three Engrams → one Synapse. **(our pick)** Engrams stay pure drawings, and Synapses still do all the changing, as D26 and D33 intend. Only the row learns to tell its Engrams apart, which "New Square only" rows already do in a small way.
- C. Each Engram gets an offset (X and Y from its size anchor, in pixels) in its own settings. This reverses D33's "no position of its own".

**2. What the NeuroNode is for** (today it is always one in, one out)

- A. Keep D43: one drawing per NeuroNode.
- B. Remove the NeuroNode as a node. A drawing plugs straight into a layer slot on the Vizlet node, and the slot shows LIVE or STATIC. This saves one node per drawing, and new users have one less idea to learn. It is the largest change: `.svneuronode` files and the layer list built from NeuroNode ids go.
- C. A NeuroNode takes any number of drawings, draws them in pin order, and is cached as one layer. **(our pick)** This gives the node a job. The static scale becomes one cached layer and the live chevron gets its own, which is how a user would want it for speed and for Z-order. The layer list and the files stay as they are.

**3. The reusable piece** (the throttle scale as one thing; name in question 6)

- A. Build D27 as decided: box nodes into a group, collapse it, save it to the Library, and every use is a copy (D44). To change a copy you open it.
- B. D27, plus **exposed settings**: the group's author picks values to show on the collapsed node (Length, Mark width, Colour), and formulas inside read them by name. **(our pick)** One Library item then covers every size without being opened. It is D48's constants Synapse moved to the group's edge, so it adds little that is new.
- C. A composite Engram: one Engram made of several shapes, each with its own offset. It works for a static drawing only, so a moving chevron cannot be part of it.
- D. Linked copies, where editing the original changes every copy. This conflicts with D44 ("nothing is shared live"). Listed only so it is ruled out on purpose.

With 3B, a Signal wired from outside into a Synapse inside the group becomes an input on the collapsed node (D27 already says so). The scale and chevron together become one **Throttle** piece with one Signal in.

**4. A horizontal (or mirrored) copy**

- A. Copy the piece and edit it by hand.
- B. Every placed piece has a **transform** on its collapsed node: X, Y, Rotation, Scale and Flip. It applies to everything that leaves the piece and turns around the piece's own centre. Horizontal = Rotation 90. **(our pick)** Every piece gets it free and the author does nothing extra. The chevron's travel turns with the line, which is what a horizontal throttle needs. One detail: positions in Fit units are turned into pixels before the rotation, so a turned piece keeps its shape in a window that is not square.
- C. The author adds an Orientation setting (through 3B) and writes `Vertical ? … : …` into the formulas. It is flexible, but every author has to do it for every piece.

With 4B, a Text Engram inside turns as well. A "keep text upright" switch could come later if anyone asks for it.

**5. Where a piece ends**

- A. At drawings. Its outputs are drawing pieces that plug into any NeuroNode (or any layer slot, with 2B). **(our pick)** Layers stay the Vizlet's to arrange, and a piece dropped into another Vizlet never adds layers by itself.
- B. A piece includes its NeuroNodes, and dropping it in adds those layers to the Vizlet.

**6. A name for the piece** (it replaces "group" in the UI)

- A. Group (as in D27).
- B. **Ganglion**, a cluster of nerve cells that works as a unit. **(our pick)** It fits Engram, Synapse and NeuroNode, and it is not yet used for anything else in StarVizion.
- C. Circuit (as in a neural circuit).
- D. CortexUnit, brought back (D23 dropped it as a roadmap item).

**What the throttle becomes with our picks:** three Engrams → one Synapse (the scale) and one Engram → one Synapse (the chevron) → one or two NeuroNodes. Boxed and saved as "Throttle", it is a single node with one Signal in and Length in its settings. The horizontal version is the same node with Rotation 90.

No code changes until you answer. Reply like `1B 2C 3B 4B 5A 6B`, with a note on any you would change.
