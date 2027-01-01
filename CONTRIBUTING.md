# Contributing to Pixel Pet

Thanks for wanting to help. Issues and pull requests are welcome: new tricks,
better animations, Linux or macOS support, bug fixes.

## Requirements

- Windows 10 or 11
- A [Rust](https://rustup.rs/) toolchain (MSVC)
- [NSIS 3](https://nsis.sourceforge.io/), only to build the installer
- [Node.js](https://nodejs.org/), only to work on animations

## Run from source

```powershell
git clone https://github.com/jin3107/pixel-pet.git
cd pixel-pet
cargo run --release --manifest-path native/Cargo.toml
```

A tray icon appears. A run from source also lists **Play a trick** and
**Say something now** there. Only one pet runs at a time, so quit an installed
one first.

## Tests and installer

```powershell
cargo test --release --manifest-path native/Cargo.toml
pwsh -File native/installer/build.ps1
```

The script writes `pixel-pet.exe` and `latest.yml` to `native/target/installer`.
A release tagged `vX.Y.Z` must carry both: the app updates from the installer,
and copies of version 1.16 or older read `latest.yml`.

## Animations

The sprite is an SVG animated by CSS in `renderer/`; the app plays frames
exported from it.

```powershell
npm run lab
```

- <http://localhost:3111/> is Frame Lab: preview states and hand-draw frames.
- <http://localhost:3111/export.html> renders every animation into
  `native/assets/clips.bin`. Commit that file with the change that caused it.

## Project structure

```
native/src/
  main.rs              windows, the 30 ms loop, drag and pat, care messages
  pet.rs               the state machine: walking, tricks, falling, dodging
  clips.rs             plays the exported frames
  accessories.rs       hats and extras drawn over a frame
  bubble.rs            the speech bubble
  tray.rs              tray icon and menu
  settings.rs          settings window
  config.rs            settings files and built-in messages
  awareness.rs         optional foreground-app watching
  brain.rs, secret.rs  Mini brain and its encrypted API key
  update.rs            update check and install from GitHub Releases
  migrate.rs           brings settings over from version 1.16 and older
native/installer/      NSIS script and build.ps1
renderer/              the sprite, its CSS animations, Frame Lab and the export page
scripts/lab-server.js  serves renderer/ and saves what the tools produce
```

## Guidelines

- **Keep the sprites pixel-accurate.** Plain axis-aligned `<rect>` elements, no
  rounded corners, no smooth easing on movement (use `steps(1)`, not
  `ease-in-out`). The sprite sits on one grid: columns at `x = 10 + 7.5k`,
  rows at `y = 2.5 + 7.5j`, feet on `y = 55`, facing right. Keep dark colours
  mid-tone so they stay visible on a dark taskbar.
- **New tricks** are either a sprite in `renderer/emotes.js`, or a
  `body.<state>` block in `renderer/css/states.css` with the state name added in
  `renderer/pet.js` and `renderer/export.js`. Then export, and add the trick to
  the lists in `native/src/pet.rs`.
- **Test by running it** and watching the pet on your desktop before opening a
  PR. This is a visual project, so screenshots or GIFs in the PR description help
  a lot.
