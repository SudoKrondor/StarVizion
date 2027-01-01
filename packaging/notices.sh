#!/usr/bin/env bash
# Writes the licence notices of everything StarVizion contains to the file named, for both packages.
# Needs cargo, jq and cargo-about.
set -euo pipefail

output=$(realpath "${1:?the file to write}")
cd "$(dirname "$0")/.."

cargo about generate --locked --fail --config packaging/about.toml --manifest-path crates/starvizion/Cargo.toml \
    --output-file "$output" packaging/about.hbs

folder_of() {
    cargo metadata --locked --format-version 1 |
        jq --raw-output --arg name "$1" '.packages[] | select(.name == $name) | .manifest_path | rtrimstr("/Cargo.toml")'
}

add() {
    printf '\n================================================================================\n%s\n\n' "$1" >>"$output"
    cat "$2" >>"$output"
}

# WHY: cargo-about leaves SDL out, as the crate with its source is only needed to build, and it takes one licence text of
# each kind from a crate, while every font has its own.
sdl=$(folder_of sdl3-src)/SDL
add "SDL, https://www.libsdl.org" "$sdl/LICENSE.txt"
add "HIDAPI, part of SDL" "$sdl/src/hidapi/LICENSE-bsd.txt"
fonts=$(folder_of epaint_default_fonts)/fonts
add "The font Hack" "$fonts/Hack-Regular.txt"
add "The font egui-icons" "$fonts/egui-icons.txt"
add "The font emoji-icon-font" "$fonts/emoji-icon-font-mit-license.txt"
add "The start of every AppImage, in StarVizion for Linux only" packaging/appimage-runtime-licences.txt
