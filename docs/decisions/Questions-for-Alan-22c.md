**`spin()` is in the plan, as slice 22c**

It is a small slice of its own, in round 13, right before the new Vizlets that are easy to find (26c). It fits what is built: `smooth()` and `rising()` already remember inside the function, separately for each Engram and each copy. Two things you wrote clash with something, and one is not said, so we ask before building it.

**How it fits what is built**

- **Where it works:** in every property row, in the Multiplier box and in the Synapse's StarCalc text, also around `smooth()`. In an Engram it is refused, with a message that says to use a Synapse.
- **In a choice such as `Fire ? spin(Roll, 180) : 0`** it stands still while the other side is chosen, and goes on from the same angle, as `smooth()` does.
- **It starts at 0** when the Vizlet opens. The angle is not saved.

*Answered by Alan, 2026-12-29: 1A 2A 3A, with `deadzone` as the name in 2A. Alan's words are in [Requests-2026-12-29.md](Requests-2026-12-29.md), and the decision is [D93](../DECISIONS.md#d93-spin-adds-up-over-time).*

**Three questions.** Reply like `1A 2A 3A`.

**1. Does the number itself wrap at 360?**

You wrote that it wraps around by itself without a visible jump. If the number goes from 360 back to 0, Rotation does not show it, but maths on it does: `spin(Roll, 180) / 2` would jump by half a turn, and `smooth(spin(Roll, 180), 3)` would whirl all the way back.

- **A.** The number keeps counting: 360, 361, and so on, or below 0 the other way. Rotation already turns any number into the right angle, so nothing jumps, and it stays exact for far longer than a flight. Who wants 0 to 360 for a text writes `% 360`. *(our pick: no jump anywhere)*
- **B.** The number wraps at 360, and maths on it can jump.

**2. A stick that does not rest at exactly 0**

At 0 it stops, but a real stick often rests a little beside it, at 0.01 for example. `spin(Roll, 180)` would then keep turning slowly, almost 2 degrees a second, with your hands off the stick. StarVizion does not hide such small values today.

- **A.** `spin()` takes the value as it is, and we add a second function with it: `deadband(value, size)`. It gives 0 while the value is within `size` of 0, and grows from 0 after that, without a step. You write `spin(deadband(Roll, 0.05), 180)`. *(our pick: useful for other things too, such as a dot that should rest in the middle, and `spin()` stays exact for a value that is not a stick)*
- **B.** `spin()` ignores a value below 0.05 by itself. Shorter to write, but it also ignores a small value that you mean.
- **C.** Neither. The user writes `abs(Roll) < 0.05 ? 0 : Roll`.

**3. Changing the Synapse while it turns**

When something on a Synapse is changed, such as a formula, its functions forget what they remembered. With `smooth()` nobody notices. With `spin()` the drawing jumps back to angle 0 at each change, while you edit. It does not happen in a flight.

- **A.** Leave it so. *(our pick: it is the rule for the other two, and an easy way to get back to 0)*
- **B.** Keep the angle when the formula with `spin()` in it did not change itself. More work, and it can go wrong with two `spin()` in one Synapse.
