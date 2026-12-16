# StarVizion addendum for /version-tag-diff

Read by the user-level `version-tag-diff` skill.

## Version and tags

- The version lives in the root `Cargo.toml` under `[workspace.package] version`; every crate inherits it.
- Between releases it reads `X.Y.Z-dev` (the version being worked towards). A release is tagged `vX.Y.Z` (tag pattern `v*`).

## Users

The readers are pilots: people flying games with HOTAS, gamepads and VR headsets.

User-visible areas: overlays, the Vizlet editor, VR behaviour, devices, settings, installers, supported platforms.

Changes that ask something of the user include: a new permission (for example evdev access on Linux), a settings, Library file (`.svvizlet`, `.svsynapse`, `.svengram`, `.svneuronode`, later `.svholoframe`) or `.svdevice` migration, a dropped platform or VR runtime.

## Plugin developers

If `starvizion-provider-api` changed, add the plugin developer section with its new version and whether the change is compatible.
