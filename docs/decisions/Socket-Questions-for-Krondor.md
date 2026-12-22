# Socket questions for Krondor: how Elite Intel and Frameshift Command send data to StarVizion

StarVizion moves data through one chain. The Input layer takes in controllers, plus a socket where other apps (Elite Intel, Frameshift Command) can send data. Every input becomes a Signal (controller Signals are numbered only; an app's Signal names come from the app). Signals feed Synapses, written in StarCalc, which filter, transform and combine them. Synapses feed NeuroNodes, the canvas layers that draw things. NeuroNodes sit inside Vizlets, the windows on screen. Data from the socket has to reach the screen at controller speed, and a NeuroNode redraws only when one of its inputs changes. The questions below are about the socket part of the Input layer.

*Update 2026-12-03:* whether to use a socket at all, a `.svplugin` input plugin, file-watching or a mix is Krondor's call. These questions only apply if a socket is part of the answer.

## Connection
1. Which transport should we use: Windows named pipe, TCP localhost, or WebSocket? Why?
2. Who's the server? Does StarVizion listen while the apps connect, or the reverse?
3. Should StarVizion accept several apps at once?
4. What happens if StarVizion starts after the apps, or restarts? Do they auto-reconnect?

## Messages
5. Which format: JSON lines, MessagePack, or something else?
6. Should a message carry one value or a batch?
7. Should every value carry a timestamp?
8. Which types should we support: number, bool, text, lists, vectors?

## Handshake and naming
9. On connect, should an app announce its name and list its signals with types and ranges?
10. What's the signal naming scheme? For example, fsc.target.locked or elite.ship.fuel.
11. How do we version the protocol so older apps keep working?

## Timing and load
12. Should apps send on change, on a fixed tick, or both?
13. What's the fastest rate we need to support?
14. If StarVizion falls behind, should it drop old values and keep only the latest?

## Two-way
15. Does StarVizion ever need to talk back, like "send me X" or "stop Y"?
16. Does Frameshift Command already have a socket? What does it look like, and can we reuse it?

## Scope
17. What exactly do Elite Intel and Frameshift Command send in v1?
