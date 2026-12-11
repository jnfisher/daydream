<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-starlight.svg">
    <img src="docs/images/banner.svg" alt="Daydream: a whimsical editor for MajorMUD worlds" width="100%">
  </picture>
</p>

<p align="center">
  <a href="https://github.com/jnfisher/daydream/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/jnfisher/daydream?style=for-the-badge&color=ff7eb6&labelColor=2e2650&logo=github&logoColor=white&label=release"></a>
  <a href="https://github.com/jnfisher/daydream/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/jnfisher/daydream/ci.yml?branch=main&style=for-the-badge&color=5fd8a8&labelColor=2e2650&label=tests"></a>
  <img alt="MajorMUD 1.11p" src="https://img.shields.io/badge/MajorMUD-1.11p-ffd25e?style=for-the-badge&labelColor=2e2650">
  <img alt="Windows, macOS, Linux" src="https://img.shields.io/badge/runs_on-Windows_·_macOS_·_Linux-6cc2ff?style=for-the-badge&labelColor=2e2650">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-a98bff?style=for-the-badge&labelColor=2e2650"></a>
</p>

<p align="center">
  <b>The world you built deserves a nicer place to dream it up.</b><br>
  Daydream is a modern, friendly editor for <b>MajorMUD 1.11p</b> worlds.<br>
  One small program, your browser, and every room, monster, item and quest at your fingertips.
</p>

<p align="center">
  🌈 <a href="#-quick-start">Quick start</a> &nbsp;·&nbsp;
  🏰 <a href="#-which-games">Which games</a> &nbsp;·&nbsp;
  🗺️ <a href="#-a-little-tour">A little tour</a> &nbsp;·&nbsp;
  🦄 <a href="#-meet-reverie">Meet Reverie</a> &nbsp;·&nbsp;
  🪄 <a href="https://jnfisher.github.io/daydream/">Step-by-step guides</a> &nbsp;·&nbsp;
  📖 <a href="docs/guide.md">The full guide</a>
</p>

<p align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/world-starlight.png"><img src="docs/images/world.png" alt="The World: map 1 of the stock world drawn on one canvas, rooms coloured by place, with Town Gates open in a card beside it" width="100%"></picture>
</p>

## ✨ What is it?

For decades, sysops have shaped their MajorMUD realms with Nightmare Redux: a trusty tool, but a
Windows-only one, with forms from another century. **Daydream is its sunny-side-up successor.**
It keeps the names and workflow NMR builders know (the same field labels, record numbers and
tools, down to the Universal Modifier) and wraps them in something that's genuinely fun to use:

- 🗺️ **A living map.** Every room on one canvas. Pan, zoom, dig new rooms with the arrow keys,
  stamp down a whole maze, paint monster regions, and playtest by *walking* through your world.
- 📚 **Cards, not forms.** Every record grouped by what it's for, with its links as chips you can
  click, each number drawn among its peers, and problems found (and fixed) as you type.
- 🧵 **Stories you can see.** Quests and conversations laid out as a graph, and played through
  as a pretend player before a real one ever finds them.
- ↩️ **Undo everything.** Every save waits in **Changes** until you publish, and each one can be
  taken back. Experiment freely.
- 🚀 **Publish without fear.** Daydream backs up first, writes only what you changed onto the
  game's files as play left them, and (on silvermere) can publish while players keep playing.
- 🌗 **Two themes.** **Daydream** by day, **Starlight** by night, plus map styles from Terminal to
  Blueprint to Classic NMR.
- 📱 **Anywhere.** Windows, macOS, Linux, even a Raspberry Pi; and it works on your phone.
- 🤖 **Agent-friendly.** A built-in MCP server lets an AI assistant read your world in NMR's terms
  and propose edits you can preview and undo.

## 🌈 Quick start

1. **Download** the installer for your computer from the
   [latest release](https://github.com/jnfisher/daydream/releases/latest):

   | You have | Grab |
   |---|---|
   | 🪟 Windows | `Daydream-…-windows-setup.exe` |
   | 🍎 macOS (Intel or Apple silicon) | `Daydream-…-macos.dmg` |
   | 🐧 Linux | `Daydream-…-linux-x86_64.AppImage`, or the `.deb` |

2. **Install it and open Daydream.** On Windows, run the setup (no administrator needed); on a
   Mac, open the `.dmg` and drag Daydream into Applications; on Linux, make the AppImage
   executable and double-click it. Daydream opens in a window of its own.
3. **Pick your world.** Daydream looks for games where they usually live (`C:\WGSERV`,
   `C:\MBBSEmu`, `C:\Silvermere`, your home folder…) and lists them on the **Worlds** page. Click
   one and start dreaming. ☁️ Not listed? Click **Browse…** and choose your game's folder.

Close the window to stop Daydream. Opening it again while it runs brings its window back.

**Updates come to you.** When a new version is out, Daydream asks when it starts: click
**Update now** and it downloads, installs and restarts on its own (your worlds and changes are
kept). Or install a new download over the old one at any time.

<details>
<summary>😬 <b>My computer is suspicious of it</b></summary>

Daydream's installers aren't signed yet, so the first time you open it:

- **Windows** says "Windows protected your PC": choose **More info**, then **Run anyway**.
- **macOS** says Daydream "can't be opened" or is from an unidentified developer: click **Done**,
  open **System Settings → Privacy & Security**, scroll down and click **Open Anyway** next to
  Daydream, then **Open**. (On older macOS, Control-click Daydream in Applications and choose
  **Open**.) You only do this once.

Each release has a `SHA256SUMS` file to check your download against.
</details>

<details>
<summary>🖥️ <b>On a server, a Raspberry Pi, or from your phone</b></summary>

The plain `daydream` program runs the editor without a window and serves it to your browser.
Grab the archive for your system from the release (`…-x86_64-pc-windows-msvc.zip`,
`…-universal-apple-darwin.tar.gz`, `…-x86_64-unknown-linux-musl.tar.gz`, or
`…-aarch64-unknown-linux-musl.tar.gz` for a Pi), unpack it and run `daydream`: the editor opens
in your browser at <http://127.0.0.1:7340/>. Keep its window open while you edit; close it to
stop Daydream. **Port 7340 taken?** Set `DAYDREAM_LISTEN=127.0.0.1:7341` (or any address)
first. Reaching it from another machine or your phone takes an access token (`daydream
new-token`; see the [guide](docs/guide.md)). On a Mac, if it is refused the first time, run
`xattr -d com.apple.quarantine daydream` once in Terminal.
</details>

> [!TIP]
> No game handy? Daydream can fetch the stock 1.11p world for you to play with:
> `daydream convert --stock --realm ./realm`, then `daydream serve ./realm --open`.

## 🏰 Which games

Daydream edits a **working copy** of your world, so you can edit while the game runs. Your game's
own files are only touched when you press the rainbow **Publish** button.

| | Game | What Daydream reads | How it publishes |
|---|---|---|---|
| 🏛️ | **Worldgroup / The Major BBS** | the `WCC*.DAT` Btrieve files | through MajorMUD's update file at the next start (no downtime), or straight into the files while it's stopped |
| 🕹️ | **MBBSEmu** (and wbtrv32) | the `WCC*.db` files | straight into the `.db` files while it's stopped, each change onto the record as play left it |
| 🌙 | **[silvermere](https://github.com/jnfisher/silvermere)** | its SQLite or PostgreSQL database | **live**, while players keep playing (1.0.5+), or with a friendly countdown and restart |

It also speaks Nightmare Redux's `.mdb` export (both ways; real NMR imports what Daydream writes,
byte for byte, checked in CI) and writes the file MMUD Explorer reads.

## 🗺️ A little tour

<table>
<tr>
<td width="50%" valign="top">

**🌗 Two themes**<br>
**Daydream** by day, **Starlight** by night (here's the other one). Colour rooms by place, area,
monsters, light, or your own edits.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/map-daydream.png">
  <img src="docs/images/map-starlight.png" alt="The World map in Daydream's other theme">
</picture>
</td>
<td width="50%" valign="top">

**🚶 Walk your world**<br>
Press `P` and playtest: the game's own text, exits, locked doors and tolls, without a server.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/walk-starlight.png"><img src="docs/images/walk.png" alt="Walk mode: a pretend player walking north along Estwall Street, the room text shown as the game prints it"></picture>
</td>
</tr>
<tr>
<td valign="top">

**📚 The Library**<br>
Every record as a card. Here, a dwarven axe's Max Hit against its Speed, among every 1H Sharp
weapon in the world.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/item-starlight.png"><img src="docs/images/item.png" alt="The item card for the dwarven axe, with each number drawn among its peers and a scatter of Max Hit against Speed"></picture>
</td>
<td valign="top">

**🧵 Story**<br>
A merchant's whole conversation, from greeting to the scripts that take your platinum.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/story-graph-starlight.png"><img src="docs/images/story-graph.png" alt="The dwarven merchant's story: its talk block, topics, scripts, items and messages laid out as a graph"></picture>
</td>
</tr>
<tr>
<td valign="top">

**🚀 Publish**<br>
What goes out, the checks, and every step of how it gets into the game. Hold the button to send.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/publish-starlight.png"><img src="docs/images/publish.png" alt="The Publish page: one change to the dwarven axe, no blockers, and the steps to write it into Worldgroup"></picture>
</td>
<td valign="top">

**🔧 The Workshop**<br>
NMR's big tools, by their new names and their old ones. Each one previews before it changes a thing.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/workshop-starlight.png"><img src="docs/images/workshop.png" alt="The Workshop: Experience and gold, Drop rates, Bulk edit, Where is it, Renumber records, and NMR's lists"></picture>
</td>
</tr>
<tr>
<td valign="top">

**🏡 Home**<br>
Your world at a glance: what's waiting to publish, its health, and checks that read the wiring.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/home-starlight.png"><img src="docs/images/home.png" alt="Home: a greeting from Reverie, what is waiting to publish, health, wiring checks and record counts"></picture>
</td>
<td valign="top" align="center">

**📱 In your pocket**<br>
The whole editor fits on a phone.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/phone-starlight.png"><img src="docs/images/phone.png" alt="Daydream's Home on a phone" width="55%"></picture>
</td>
</tr>
</table>

There's plenty more: build tools and stamps, levels for towers and dungeons, map notes, a
monster's attacks rolled round by round, spelling and price checks, a Players place for users,
gangs and bank books, and Ctrl+K to find anything. It's all in **[the guide](docs/guide.md)**, and the
**[step-by-step guides](https://jnfisher.github.io/daydream/how-to/)** walk through the common jobs
with a picture for every step.

## 🦄 Meet Reverie

<p align="center">
  <img src="docs/images/reverie.svg" alt="Reverie dreaming" width="96">
  &nbsp;&nbsp;
  <img src="docs/images/reverie-happy.svg" alt="Reverie happy" width="96">
  &nbsp;&nbsp;
  <img src="docs/images/reverie-joy.svg" alt="Reverie delighted" width="96">
  &nbsp;&nbsp;
  <img src="docs/images/reverie-worry.svg" alt="Reverie worried" width="96">
</p>

Reverie is Daydream's unicorn: white, with a rainbow mane, and dreaming most of the time.
You'll find them around the app, happy to see you when you open a world, delighted when a
publish lands, and a little worried when something needs you.
If Nightmare Redux was the bad dream, Reverie is the good one. 🌈

## 🤖 For AI agents

Daydream is also an MCP server, so Claude, ChatGPT and friends can read your world in NMR's terms
and suggest content. Every edit they make is previewed, checked like an import, and lands in
**Changes**, where you can undo it.

```sh
claude mcp add daydream -- daydream mcp /path/to/realm   # Claude Code, over stdio
```

`daydream serve` answers MCP over HTTP at `http://127.0.0.1:7340/mcp` too. Reaching it from
another machine (with a token and HTTPS) is in the guide:
[AI agents](docs/guide.md#ai-agents-mcp) and
[Reaching Daydream from elsewhere](docs/guide.md#reaching-daydream-from-elsewhere).

## 🛠️ From source

Daydream is Rust (the server and the file formats) with a Svelte web UI baked in, so building it
needs only `cargo`:

```sh
cargo run -p daydream -- convert --stock --realm ./realm   # the stock 1.11p world
cargo run -p daydream -- serve ./realm --open              # and off you go
```

How the code is laid out, and how to run the tests: **[docs/development.md](docs/development.md)**.
Why it's built the way it is: **[docs/approach.md](docs/approach.md)**.

## 📖 Read more

| | |
|---|---|
| 📘 [The guide](docs/guide.md) | everything, in detail: starting, worlds, publishing, the map, the Library, Story, the Workshop, the command line |
| 🧭 [Approach](docs/approach.md) | the design: goals, stores, and the path back to the game's own files |
| 🧪 [Development](docs/development.md) | layout, building, testing |
| 📝 [Releases](https://github.com/jnfisher/daydream/releases) | what changed, and the downloads |

## 💜 License

MIT. See [LICENSE](LICENSE). Some code comes from silvermere and wbtrv32, and the spelling
dictionary from SCOWL; [UPSTREAM.md](UPSTREAM.md) says what and from which version.

<p align="center">
  <img src="docs/images/reverie-joy.svg" alt="" width="48"><br>
  <sub>Sweet dreams, builders.</sub>
</p>
