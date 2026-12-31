<p align="center"><img src="renderer/app-icon.png" width="96" height="96" alt="Pixel Pet icon"></p>

<h1 align="center">Pixel Pet</h1>

<p align="center"><b>A pixel-art companion that lives on your Windows taskbar.</b><br>
Meet Clawd, a little crab. It walks, plays, checks in on you, and can borrow an LLM as a tiny brain.</p>

<p align="center">
  <a href="https://github.com/jin3107/pixel-pet/releases/latest"><img src="https://img.shields.io/github/v/release/jin3107/pixel-pet?label=version&color=c2410c" alt="Latest release"></a>
  <a href="https://github.com/jin3107/pixel-pet/releases"><img src="https://img.shields.io/github/downloads/jin3107/pixel-pet/total?color=c2410c" alt="Downloads"></a>
  <a href="https://github.com/jin3107/pixel-pet/stargazers"><img src="https://img.shields.io/github/stars/jin3107/pixel-pet?style=flat&color=c2410c" alt="GitHub stars"></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/Windows-10%20%7C%2011-c2410c" alt="Windows 10 and 11"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-c2410c" alt="MIT license"></a>
</p>

<p align="center"><img src="docs/media/hero.gif" width="900" alt="Clawd walking in, dancing a hula, waving and walking off"></p>

<div align="center">

### Download

**[pixel-pet.exe](https://github.com/jin3107/pixel-pet/releases/latest/download/pixel-pet.exe)** · Windows installer

[All releases](https://github.com/jin3107/pixel-pet/releases) · [Build from source](#building-from-source)

Under 1 MB, written in Rust. Once installed, the tray menu (**Check for updates**) fetches new
versions for you.

</div>

> [!NOTE]
> The installer is not code-signed, so Windows SmartScreen may warn you the first time
> ("More info", then "Run anyway"). The interface comes in Vietnamese (the default) and English:
> pick one in **Cài đặt...** (Settings).

<table align="center">
  <tr>
    <td align="center" width="33%"><h3>25</h3>tricks for Clawd</td>
    <td align="center" width="33%"><h3>0</h3>telemetry, accounts<br>or ads</td>
    <td align="center" width="33%"><h3>MIT</h3>free and open source</td>
  </tr>
</table>

## Why Pixel Pet

- **It stays out of the way.** A transparent, always-on-top, click-through window: it never blocks
  what is underneath, and it sidesteps your pointer when you come close.
- **It feels alive.** It wanders the taskbar, breaks into tricks on its own, and walks over to your
  cursor when the mouse has been still for a while.
- **It naps.** Leave the mouse and keyboard alone for three minutes and Clawd dozes off, then stretches
  when you come back.
- **It knows the date.** Around Christmas, Tết and the Mid-Autumn Festival it dresses up.
- **It dresses up for you.** Pick a hat and a cape from the tray menu.
- **It looks after you.** A short check-in now and then: drink water, stretch, rest your eyes.
- **It is all pixels.** Every frame is flat rectangles painted on one grid, sharp at any
  display scale.

If Pixel Pet makes you smile, a ⭐ on GitHub helps other people find it.

## See it move

<table>
  <tr>
    <td width="25%" valign="top"><img src="docs/media/held.gif" alt="Clawd swinging as it is dragged"><br><b>Pick it up</b><br>Drag it around: the body swings behind your pointer and the arms flail.</td>
    <td width="25%" valign="top"><img src="docs/media/parachute.gif" alt="Clawd coming down under a striped parachute"><br><b>Drop it</b><br>It free-falls, and sometimes opens a parachute and drifts down.</td>
    <td width="25%" valign="top"><img src="docs/media/rocket.gif" alt="Clawd flying with two rockets"><br><b>Rocket pack</b><br>Now and then a release lights two rockets and it flies somewhere else first.</td>
    <td width="25%" valign="top"><img src="docs/media/surf.gif" alt="Clawd riding a surfboard"><br><b>Surfing</b><br>Rides a board along the taskbar.</td>
  </tr>
  <tr>
    <td width="25%" valign="top"><img src="docs/media/code.gif" alt="Clawd typing on a laptop"><br><b>Coding</b><br>Pulls out a laptop, sits down and types.</td>
    <td width="25%" valign="top"><img src="docs/media/hula.gif" alt="Clawd dancing a hula"><br><b>Hula</b><br>Puts on a grass skirt and sways.</td>
    <td width="25%" valign="top"><img src="docs/media/soccer.gif" alt="Clawd juggling a ball"><br><b>Keepy-uppy</b><br>Juggles a ball off its head and arms.</td>
    <td width="25%" valign="top"><img src="docs/media/pat.gif" alt="Clawd with happy eyes and little hearts"><br><b>Pet it</b><br>Hover its head for happy eyes and hearts.</td>
  </tr>
  <tr>
    <td width="25%" valign="top"><img src="docs/media/walk.gif" alt="Clawd walking sideways"><br><b>Walk</b><br>Scuttles sideways along the taskbar.</td>
    <td width="25%" valign="top"><img src="docs/media/sleep.gif" alt="Clawd dozing off"><br><b>Nap time</b><br>Sinks down and snores after three idle minutes.</td>
    <td width="25%" valign="top"><img src="docs/media/stretch.gif" alt="Clawd stretching"><br><b>Stretch</b><br>Wakes up with a long stretch, and sometimes stretches just because.</td>
    <td width="25%" valign="top"><img src="docs/media/wave.gif" alt="Clawd waving"><br><b>Wave</b><br>Raises a claw and says hello.</td>
  </tr>
  <tr>
    <td width="25%" valign="top"><img src="docs/media/breakdance.gif" alt="Clawd breakdancing"><br><b>Breakdance</b><br>Spins on its head and lands on its feet.</td>
    <td width="25%" valign="top"><img src="docs/media/confetti.gif" alt="Clawd popping confetti"><br><b>Confetti</b><br>Throws a little party.</td>
    <td width="25%" valign="top"><img src="docs/media/point.gif" alt="Clawd pointing"><br><b>Look there</b><br>Points at your cursor when it has been resting nearby.</td>
    <td width="25%" valign="top"><img src="docs/media/jump.gif" alt="Clawd jumping"><br><b>Jump</b><br>A quick hop on the spot.</td>
  </tr>
  <tr>
    <td width="25%" valign="top"><img src="docs/media/climb.gif" alt="Clawd going up and down"><br><b>Climb</b><br>Climbs up, hangs around, then comes down.</td>
    <td width="25%" valign="top"><img src="docs/media/think.gif" alt="Clawd thinking under a light bulb"><br><b>Thinking</b><br>Mulls something over under a light bulb.</td>
    <td width="25%" valign="top"><img src="docs/media/dance.gif" alt="Clawd dancing"><br><b>Dance</b><br>Busts a few moves.</td>
    <td width="25%" valign="top"><img src="docs/media/sway.gif" alt="Clawd swaying from side to side"><br><b>Sway</b><br>Rocks gently from side to side.</td>
  </tr>
  <tr>
    <td width="25%" valign="top"><img src="docs/media/happyjump.gif" alt="Clawd jumping for joy"><br><b>Happy jump</b><br>Leaps for joy.</td>
    <td width="25%" valign="top"><img src="docs/media/excited.gif" alt="Clawd wiggling with excitement"><br><b>Excited</b><br>Cannot keep still.</td>
    <td width="25%" valign="top"><img src="docs/media/meditate.gif" alt="Clawd meditating"><br><b>Meditate</b><br>Closes its eyes and floats into calm.</td>
    <td width="25%" valign="top"><img src="docs/media/lightbulb.gif" alt="Clawd having an idea"><br><b>Bright idea</b><br>A light bulb goes on.</td>
  </tr>
  <tr>
    <td width="25%" valign="top"><img src="docs/media/spark.gif" alt="Clawd holding a sparkler"><br><b>Spark</b><br>Lights a sparkler.</td>
    <td width="25%" valign="top"><img src="docs/media/desktop.gif" alt="Clawd typing on a desktop computer"><br><b>Desktop</b><br>Sits at a tiny retro computer.</td>
    <td width="25%" valign="top"><img src="docs/media/facepalm.gif" alt="Clawd facepalming"><br><b>Facepalm</b><br>One of those days.</td>
    <td width="25%" valign="top"><img src="docs/media/disappointed.gif" alt="Clawd looking disappointed"><br><b>Disappointed</b><br>Droops for a moment.</td>
  </tr>
  <tr>
    <td width="25%" valign="top"><img src="docs/media/dizzy.gif" alt="Clawd with spiral eyes"><br><b>Dizzy</b><br>Spiral eyes and wobbly legs.</td>
    <td width="25%" valign="top"><img src="docs/media/lookaround.gif" alt="Clawd looking around"><br><b>Look around</b><br>Checks what is going on.</td>
    <td width="25%" valign="top"><img src="docs/media/snowman.gif" alt="Clawd building a snowman"><br><b>Snowman</b><br>Rolls up a snowman and dresses it.</td>
    <td width="25%" valign="top"><img src="docs/media/skate.gif" alt="Clawd ice skating in a blue beanie"><br><b>Ice skating</b><br>Pulls on a beanie and glides about.</td>
  </tr>
  <tr>
    <td width="25%" valign="top"><img src="docs/media/noel.gif" alt="Clawd waving in a Santa hat"><br><b>Christmas</b><br>A Santa hat from 15 December.</td>
    <td width="25%" valign="top"><img src="docs/media/tet.gif" alt="Clawd dancing in a red turban"><br><b>Tết</b><br>A red turban over the Lunar New Year.</td>
    <td width="25%" valign="top"><img src="docs/media/trungthu.gif" alt="Clawd swaying with a star lantern"><br><b>Mid-Autumn</b><br>Carries a star lantern.</td>
    <td width="25%"></td>
  </tr>
</table>

**Hover its head** to pet it (hearts), **click and
hold** to pick it up.

## What Clawd does

On its own it walks, codes (sits down to type on a laptop), juggles a ball, surfs,
jumps, climbs, thinks, stretches, hula dances, waves and plays through a set of emotes, and naps
when you are away. It is built from pixel
rectangles on one grid (no images), so it blinks, dangles when picked up, gets happy `^ ^` eyes when
petted, `X` eyes when dropped, and opens a parachute.

## Dress him up

Clawd is the default look. The tray menu adds to it:

- **Accessories** (Phụ kiện): a witch hat, a helmet or a knit beanie. They are drawn on the same
  pixel grid and stay on through walking, naps and stretches.
- **Extras** (Đồ đi kèm): a purple cape with the witch hat or on its own, a scarf with the
  beanie. The helmet goes without.
- **In the air**: the hat stays on and the parachute takes its colours (knitted, for the beanie).
  Instead of the rocket pack, the witch rides a broom that sheds glitter and the helmet flies a
  little plane.
## Screenshots

### Settings

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-general-dark.png">
    <img alt="Settings, General tab: pet name, check-in messages, how often they appear, language and theme" src="docs/images/settings-general-light.png" width="420">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-brain-dark.png">
    <img alt="Settings, Mini brain tab: provider, model and API key" src="docs/images/settings-brain-light.png" width="420">
  </picture>
</p>

### Check-ins

<p align="center">
  <img alt="Clawd with a speech bubble asking whether you have had water yet" src="docs/images/care-message.png" width="240">
</p>

About once an hour it pauses and shows a short check-in (drink water, stretch,
rest your eyes...). The bubble is its own overlay window, not an OS
notification, so it appears even if system notifications are off. You choose
which messages are used, add your own, and set the interval in **Settings**;
the tray menu (**Reminders**) switches them off or says one right away.
(If you turn on app awareness, below, it speaks at moments that fit what you are
doing instead of on this timer.)

## Optional features

Both are **off by default**. Switch them on from the tray menu; Mini brain is
also configured in **Settings**.

### Notice what I am doing

With **Pet watches the app in use** on, the pet reads the foreground window's
program name and title every 30 seconds. From
that it works out a category (coding, chat, browsing, video, docs, game, ...),
which it uses to:

- mirror you: Clawd types on its laptop while you code and dances while you listen
  to music;
- speak up at sensible moments instead of on a blind timer: when you come back
  after a break, when you have been focused or scrolling for a long time, or
  late at night. It stays quiet during games, video, music and fullscreen apps,
  and never talks more than once every 25 minutes.

What it keeps: a short timeline of app and category kept **in memory only**
(nothing is written to disk, a restart starts fresh). Banking sites, password
managers and private/incognito windows are reported as "private" with the title
dropped. It never takes screenshots.

### Mini brain

With **Mini brain** on, an LLM picks the pet's next action and occasionally says
a short line. It works with any OpenAI-compatible endpoint: Groq, Google Gemini,
xAI, a local Ollama server (no key needed), or your own.

- **Safe by construction:** the model can only choose among the actions that
  pet actually has, and the normal behavior keeps running while it thinks. If it
  is slow, offline, out of credit or answers badly, the pet simply carries on as
  usual and retries later.
- **What is sent:** the hour, the activity category (for example "coding"), the
  pet's name and current action, and its last few choices. Never window
  titles or app names.
- **Your key:** pasted in Settings (or saved from the clipboard in the tray menu),
  it is encrypted for your Windows account before it is saved, only ever sent to
  the provider it was saved for, and never shown again. The environment
  variables `BRAIN_API_KEY` or `XAI_API_KEY` take precedence if set.
- **Cost:** at most one short request every 30 seconds while it is on (it only
  asks when the pet is ready for its next action). Free tiers exist at some
  providers and change often, so check theirs.

## Privacy

There is no telemetry. An installed copy asks GitHub for new releases every few
hours; nothing else goes over the network unless you turn on **Mini brain**, and
then only to the endpoint you chose. Settings live in `%APPDATA%\pixel-pet-native`.

## Upgrading from 1.16 or earlier

Versions up to 1.16 were built with Electron. Updating to 1.17 keeps your name,
messages, interval, accessories, app watching, Mini brain settings and API key,
and whether the pet starts with Windows. Windows asks for administrator
permission once, to remove the old version. Image skins are no longer supported.

## Requirements

- Windows 10 or 11

## Building from source

The app lives in `native/` and needs a Rust toolchain (MSVC). The installer also
needs NSIS 3.

```powershell
cargo run --release --manifest-path native/Cargo.toml    # run the pet
cargo test --release --manifest-path native/Cargo.toml   # tests
pwsh -File native/installer/build.ps1                    # build the installer
```

The animation frames are drawn with the web tools in the repository root:
`npm install`, then `npm run lab` for Frame Lab.

[CONTRIBUTING.md](CONTRIBUTING.md) has the project layout and known setup issues. To report a
security problem, see [SECURITY.md](SECURITY.md).

## Credits and disclaimer

Clawd is inspired by the pixel mascot of Claude. Pixel Pet is an independent fan
project and is not affiliated with or endorsed by Anthropic.

## License

MIT, see [LICENSE](LICENSE).
