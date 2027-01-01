# StarVizion 0.5.0

The first version to download, for testers. StarVizion turns live data, such as your stick and throttle or your stream chat, into animated windows for OBS, over your game or in VR.

Tell us what does not work in our [Matrix chat](https://app.element.io/#/room/#krondor:matrix.org).

## Install it on Windows

1. Download **StarVizion-Setup.exe** below and open it. Your browser may say that it is not often downloaded: keep it.
2. Windows shows "Windows protected your PC", because StarVizion has no paid certificate. Click **More info**, then **Run anyway**.
3. Follow the setup. It installs for you alone and needs no administrator.

If Windows says that **Smart App Control** blocked it, there is no way round that for a single program.

## Start it on Linux

1. Download **StarVizion-x86_64.AppImage** below, and put it where you want to keep it. It is the whole program, and nothing is installed.
2. Make it executable: in the file's properties, or with `chmod +x StarVizion-x86_64.AppImage`.
3. Open it. If it says that FUSE is missing, install `fuse3` with your distribution's package manager.

It needs a 64-bit distribution from 2022 or later, such as Ubuntu 22.04, Debian 12 or Fedora 36.

## Check your download

`SHA256SUMS.txt` has the checksum of both files. To compare, run `certutil -hashfile StarVizion-Setup.exe SHA256` on Windows, or `sha256sum StarVizion-x86_64.AppImage` on Linux. The `.minisig` files are for StarVizion's own updates.

Uninstalling StarVizion, or deleting the AppImage, leaves what you made. It is in `%APPDATA%\StarVizion` on Windows, and in `~/.local/share/StarVizion` and `~/.config/StarVizion` on Linux.
