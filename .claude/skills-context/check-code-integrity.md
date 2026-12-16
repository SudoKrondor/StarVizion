# StarVizion addendum for /check-code-integrity

Read by the user-level `check-code-integrity` skill. Everything here is in addition to the generic criteria.

## Scope

The workspace crates (`crates/`, `plugins/`) and their manifests (`Cargo.toml`, `Cargo.lock`). Docs: `docs/`, `README.md`, `CLAUDE.md`.

## Checks

- **Vocabulary**: names that drift from the product vocabulary (Vizlet, NeuroNode, HoloFrame, StarCalc, provider).
- **Crate layering**: a dependency that runs against the layering in `README.md`; a domain crate (`model`, `starcalc`, `provider-api`) that gains platform, vendor or game-specific knowledge.
- **Hard rules from `CLAUDE.md`**: anything that sends, intercepts or remaps input, writes a game file, reads game memory or touches a game process; anything a pilot needs for controller visualization that now depends on a plugin or on Elite Intel; sandboxed packaging (Flatpak, Snap).
- **Public API**: any change to `starvizion-provider-api` that is not semver-compatible, a missing version bump, a new public type that should be `#[non_exhaustive]`, a public item without a doc comment.
- **User data**: a change to the format of a Library file (`.svvizlet`, `.svsynapse`, `.svengram`, `.svneuronode`, later `.svgroup` and `.svholoframe`) or a `.svdevice` file that breaks loading of files an earlier release wrote, or lacks a version and migration.
- **Security**: keyboard capture not opt-in, key events reaching logs or providers, provider input trusted without validation or bounds.
- **Unsafe code**: `unsafe` outside an FFI or platform module, a missing `// SAFETY:` comment or `# Safety` section, an unsafe block larger than the call that needs it, a domain crate without `#![forbid(unsafe_code)]`.
- **Performance**: per-frame allocation or parsing on the render thread.
- **Error handling**: `unwrap()`/`expect()` on data the outside world controls, `String` or `Box<dyn Error>` returned from a library crate, fallbacks without a `// WHY:` comment.
- **Testing**: tests that need real hardware (controllers, headsets).
- **Dependencies**: whether each one goes through `[workspace.dependencies]`.
- **Linting**: any `#[allow(..)]`, `#[expect(..)]` or crate-level lint change.
- **Decisions**: a new architectural decision not recorded in `docs/DECISIONS.md` with who decided it and when.
