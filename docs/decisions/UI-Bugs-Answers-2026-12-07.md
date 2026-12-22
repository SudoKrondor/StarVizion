# UI bugs from the proof-of-concept build (2026-12-07)

Alan reported three UI bugs from the proof-of-concept build on Windows; Krondor asked follow-up questions about the
flash in Matrix and Alan answered the same day.

## The bugs and their causes

1. **Signals scrollbar covered the values.** egui 0.37 defaults to floating scroll bars, drawn over the content and
   widening, in a dark colour, when hovered. The Signals list also shrank to its rows' width, which put the bar on the
   value column. Now one style for the whole app (`theme.rs`): thin, room reserved beside the content, no dark track,
   shown only while the list is hovered or scrolling; the Signals and YouTube lists fill the panel.
2. **The Library drawer flashed.** See below.
3. **Empty boxes instead of icons.** egui 0.37's `default_fonts` holds only Ubuntu-Light and Hack; its symbol fonts
   moved behind `monochrome_emoji_fonts`, which eframe does not forward. StarVizion now enables it on `egui`. Five
   symbols those fonts still lack were swapped for ones they have (`●` `⏺`, `↶ ↷` `↺ ↻`, `✓` `✔`, `→` `➡`). A test
   fails if any literal in the app crate holds a character the fonts cannot draw.

## The flash: Alan's answers

1. Which Library: **B**, the drawer opened from the bottom bar.
2. When: random, not every click, no pattern; once it stopped until he restarted the app.
3. What it looks like: **C**, see-through: black over his black desktop, and both windows visible with one half
   behind it.
4. With Vizlet windows on or off: **C**, either way. It happens on the Library and Problems drawers, never on Output
   Log.

**Cause.** A resizable egui panel is painted only as tall as its contents. Output Log's scroll area fills the drawer;
Library and Problems hold a heading and one line. Switching from Output Log to either left most of the drawer
unpainted for a frame, and the main window is transparent (eframe gives Vizlet windows a transparent surface only if the main window has one), so the desktop showed
through. The drawer then shrank to fit, so the flash stopped until something made the drawer tall again. Fixed by
having the drawer always take its full height; a test switches between the drawers and checks the height holds.
