# Questions for Alan: Kinesis (Refactor slice 9)

Position, rotation, scale and the pivot are now on a Kinesis, which plugs into a Synapse. Please try the two things below in the new build. **Before you start it:** your database is converted, a copy is made first, and an older build does not open it afterwards.

## 1. Turning several Engrams as one picture

Two Engrams on one Synapse each turn around their own pivot. To turn them together, plug that Synapse into a second Synapse and give the second one its own Kinesis. The picture then turns around the Vizlet's centre, or around the pivot of that second Kinesis.

Is that too clumsy?

- **A.** Keep it. *(our pick: it needs nothing new, and the same way also moves and scales a whole picture)*
- **B.** Add a switch on the Kinesis, "Turn as one", so that one Synapse is enough.

## 2. A whole picture pushed to the edge

A drawing stops when its pivot reaches the Vizlet's edge. When a second Synapse moves a picture of several Engrams, each Engram stops by itself. Push it far enough and they pile up at the edge, so the picture loses its form.

- **A.** Leave it. *(our pick: every Engram stays partly in sight, which is your rule for a single one)*
- **B.** The picture stops as a whole when its own pivot reaches the edge. It keeps its form, but parts of it can go out of sight.
