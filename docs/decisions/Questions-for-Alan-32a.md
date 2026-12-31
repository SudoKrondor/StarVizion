**StarVizion: what the Twitch plugin offers (2026-12-30)**

Twitch now has an icon and a node like YouTube's. For now it only works with the Try buttons. Signing in and the live channel come next. This is the list of what a Vizlet can show from Twitch. Please say if it is right.

- **Chat:** Author, Message, History, Count, Age, Showing
- **Cheer:** Author, Message, Bits
- **Subscription:** Author, Kind (new, renewed, gifted), Tier (Tier 1, Tier 2, Tier 3, Prime), Months, Gifts, Message
- **Follow:** Author
- **Raid:** Author, Viewers
- **Connection:** Connected, Status

Cheer, Subscription, Follow and Raid also have Count, Waiting, Age and Showing. All five kinds have a trigger, so each can start an animation or a sound.

How it behaves: everything except chat lines takes turns, as Super Chats do. Fifty gifted subscriptions are one alert with Gifts at 50. Cheers are not in the chat history, as Super Chats are not.

**1. Is the list complete for a first version?**

- A. Yes, build it like this (our pick: it covers what most alerts on Twitch show)
- B. Something is missing: please say what, for example channel point rewards or hype trains

**2. What do we call the person who did it?**

- A. "Author" everywhere, also for a follow and a raid (our pick: a formula made for one kind works for another after changing one word, and YouTube has the same word)
- B. A word for each kind: "Follower" for a follow, "Channel" for a raid

**3. Should a trigger be able to react to big cheers only?** YouTube's Super Chat trigger can be limited to some tiers. Twitch's cheers have no such choice yet.

- A. Not now. A formula can compare Bits (our pick: we can add it later without breaking anything)
- B. Yes, with steps of bits to tick on the node, such as 1, 100, 1000, 5000 and 10000

Reply like this: `1A 2A 3A`
