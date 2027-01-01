# StarVizion's icons

- **`starvizion`, the application:** a stick's gauge with a star at the tip of the stick.
- **`vizlet`, the window of a Vizlet:** an eye with the same star as its pupil.

Cyan `#00E5FF` and pink `#FF4FD8` are the site's colours.

The SVGs are the source. Small sizes are drawn on their own, with fewer and thicker lines, as the large one blurs there:

| Source | Sizes |
| --- | --- |
| `starvizion.svg`, `vizlet.svg` | 48 px and up |
| `starvizion-small.svg`, `vizlet-small.svg` | 24 and 32 px |
| `starvizion-tiny.svg`, `vizlet-tiny.svg` | 16 px |

After changing one, make the other files again, in this folder:

```bash
render() { rsvg-convert -w "$3" -h "$3" "$2.svg" -o "$1-$3.png"; }
for icon in starvizion vizlet; do
  render $icon $icon-tiny 16
  for size in 24 32; do render $icon $icon-small "$size"; done
  for size in 48 64 128 256 512; do render $icon $icon "$size"; done
done
magick starvizion-{16,24,32,48,64,128,256}.png starvizion.ico
```

The two of 128 px are built into the program (`crates/starvizion/src/window_icon.rs`).
