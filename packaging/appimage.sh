#!/usr/bin/env bash
# Packs a built StarVizion into an AppImage: appimage.sh PROGRAM NOTICES OUTPUT
#
# WHY: no libraries are packed. StarVizion needs only the C library and ALSA's, and ALSA's has to be the system's own, as
# it finds PipeWire or PulseAudio through the system's settings.
set -euo pipefail

program=$(realpath "${1:?the built program}")
notices=$(realpath "${2:?the licence notices}")
output=$(realpath "${3:?the AppImage to write}")
cd "$(dirname "$0")/.."

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

download() {
    curl --fail --silent --show-error --location --output "$work/$1" "$2"
    echo "$3  $work/$1" | sha256sum --check --quiet
}
download appimagetool https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage \
    ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
# WHY: the start of the AppImage, which opens it. Without it named, appimagetool takes whatever is newest. Its licences
# are in appimage-runtime-licences.txt: look at them again with another version.
download runtime https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64 \
    2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
chmod +x "$work/appimagetool"

app=$work/StarVizion.AppDir
install -D --mode=755 "$program" "$app/usr/bin/starvizion"
install -D --mode=644 packaging/starvizion.desktop "$app/usr/share/applications/starvizion.desktop"
install -D --mode=644 assets/icon/starvizion-256.png "$app/usr/share/icons/hicolor/256x256/apps/starvizion.png"
install -D --mode=644 assets/icon/starvizion.svg "$app/usr/share/icons/hicolor/scalable/apps/starvizion.svg"
install -D --mode=644 LICENSE "$app/usr/share/doc/starvizion/LICENSE"
install -D --mode=644 "$notices" "$app/usr/share/doc/starvizion/THIRD-PARTY-LICENCES.txt"
# WHY: not a link to the program: a Vizlet's window is named after the file that was started, and OBS would list it as
# "AppRun".
cat >"$app/AppRun" <<'END'
#!/bin/sh
exec "$(dirname "$(readlink -f "$0")")/usr/bin/starvizion" "$@"
END
chmod 755 "$app/AppRun"
ln -s usr/share/applications/starvizion.desktop "$app/starvizion.desktop"
ln -s usr/share/icons/hicolor/256x256/apps/starvizion.png "$app/starvizion.png"
ln -s starvizion.png "$app/.DirIcon"

# WHY: appimagetool is an AppImage too, and a container has no FUSE to open one with.
ARCH=x86_64 "$work/appimagetool" --appimage-extract-and-run --no-appstream --runtime-file "$work/runtime" "$app" "$output"
