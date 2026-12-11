# Working on Daydream

How the code is laid out, and how to build and test it. Using Daydream is in the
[guide](guide.md).

## Layout

| Path | What it is |
|---|---|
| `bin/daydream` | The command line: `convert`, `serve`, `dump`, `nmr-export`, `nmr-import` (with NMR's importer options), `mme-export`, `delete`, `merge-users`, `write-dat`, `changes`, `history`, `undo`, `redo`, `update-file`, `silvermere-export`, `silvermere-import`, `silvermere-info`, `mcp`, `new-token` |
| `bin/daydream-desktop` | The desktop app (Tauri 2): the server inside the app on a free loopback port, its page in a native window, native folder and save dialogs (`crates/daydream-server/src/desktop.rs`); `tauri.conf.json` and `icons/` (`icons/make-icons.sh`) |
| `crates/daydream-mcp` | The MCP server for AI agents: its tools, the undo journal, stdio |
| `crates/daydream-nmr` | NMR's `.mdb` format: export a realm to it, import it, read and write the file; one row at a time for the editors (`rows`) |
| `crates/daydream-silvermere` | silvermere's database: its schema and repositories (copied), the writer lock, and moving a realm's world in and out |
| `crates/daydream-server` | The HTTP server: the editors' API, and the web UI embedded |
| `web` | The web UI: the frame (Svelte 5 and Bits UI, `web/src/shell`) around today's pages (TypeScript); `npm run build` bundles it, its two fonts and the licenses into the server |
| `crates/daydream-store` | The realm store: wbtrv32 `.db` files, read and written with wbtrv32's exact key columns; the journal of what Daydream changed, the history of saves for undo, the update file kept in step with it, and writing only the edits back onto the game's files |
| `crates/daydream-wcc` | The Btrieve reader and the 1.11p record decoders and encoders |
| `crates/daydream-types` | Record types, enums, ids and byte layouts |
| `e2e` | Browser end-to-end tests: Playwright drives the real server on fresh copies of the stock world |
| `tools/nmr` | Generates the `.mdb` column table from NMR's source; `write-mdb.ps1` writes the file through Jet |
| `tools/wbtrv32` | Builds wbtrv32's own converter, the oracle for the store's tests |
| `tools/words` | Builds the spelling check's dictionary from SCOWL's word lists |

Some of this code comes from silvermere and wbtrv32, and the dictionary from SCOWL;
[UPSTREAM.md](../UPSTREAM.md) says what and from which version.

## The desktop app

```sh
cargo run -p daydream-desktop        # a debug build, with its log in the terminal
```

On Linux it needs WebKitGTK and GTK's development files (Debian and Ubuntu:
`libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev`), as does `cargo clippy
--workspace`; Windows uses WebView2 (part of Windows 10 and 11) and macOS its own WebKit.
The installers come from Tauri's bundler, `npx @tauri-apps/cli@2 build` in
`bin/daydream-desktop`; the release workflow builds them on Windows, macOS and Linux runners.
They are not code-signed for now (Windows and macOS warn on first run).

**Updates.** The app's updater (`tauri-plugin-updater`) reads
`releases/latest/download/latest.json` and installs only files signed with the updater key:
its public half is `plugins.updater.pubkey` in `tauri.conf.json`, its private half the
repository secret `TAURI_SIGNING_PRIVATE_KEY` (with `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if
it has a password). The release workflow signs the Windows installer, the macOS
`.app.tar.gz`, the AppImage and the `.deb` with it and writes `latest.json`; a tag without the
secret fails, a dry run without it skips the update files. To make a key (once; keep the
private half safe, since losing it means installed apps cannot update again):

```sh
npx @tauri-apps/cli@2 signer generate -w ~/.tauri/daydream.key
```

`requireSignedVersion` is on, so a release must be signed by this CLI version or newer (the
signature records the version it is for).

The page in the window is the server's own, so the web UI does not know about Tauri: it
asks `/api/health` whether it is in the app (`desktop: true`) and then uses
`/api/desktop/pick-folder` and `/api/desktop/save` (`web/src/desktop.ts`), which the app
answers with native dialogs.

## Tests

```sh
cargo test --workspace
```

The tests download the stock 1.11p package once (6.7 MB, checked against a pinned sha256) into
`~/.cache/daydream/stock`; no game data is committed. The store's differential tests compare
Daydream's `.db` files with wbtrv32's own converter, which they skip locally unless it is built:

```sh
export $(tools/wbtrv32/build-oracle.sh | xargs)   # needs git and a C++20 compiler
cargo test --workspace
```

CI runs everything on each pull request that touches code, with the dependency builds, the
stock package and the wbtrv32 build cached. A Windows job writes real `.mdb` files through
Jet, reads them back and imports them; it runs when the code it covers changes, and nightly.

The silvermere adapter's tests run on SQLite, and on PostgreSQL too when
`DAYDREAM_POSTGRES_URL` names a database they may create schemas in. With `SILVERMERE_BIN`
set to a silvermere binary, they also serve the export with it. CI does both, with
silvermere's release binary cached.

The web UI's bundle (`crates/daydream-server/src`: `app.js`, `app.css`, `fonts/` and
`notices.txt`) is committed, so building the server needs no node. After changing
`web/src`, rebuild it, and keep it within its size budget (175 KB of script and 25 KB of
styles, gzipped; CI checks both):

```sh
cd web && npm ci && npm run check && npm run build && npm run budget
```

Browser end-to-end tests drive the real server in Chromium, each test on its own fresh copy of
the stock world ([e2e/README.md](../e2e/README.md)); CI runs a smoke set on each pull request
(`.github/workflows/e2e.yml`):

```sh
cd e2e && npm ci && npx playwright install chromium && npm test
```


## The docs site

`docs/` is also a VitePress site, published to <https://jnfisher.github.io/daydream/> by
`.github/workflows/docs.yml` on every push to main that touches it (pull requests only build
it, so a broken link fails there). The pages stay plain Markdown, so they read the same on
GitHub and in a release's `docs/` folder. Notes for whoever works on Daydream itself
(approach.md, dat-writer.md and the like) are left out of the site in
`docs/.vitepress/config.mts`, which also holds the sidebar.

```sh
cd docs && npm ci && npm run dev    # the site at http://localhost:5173/daydream/, live
```

The how-to guides (`docs/how-to/`) show a picture for each step, taken by the specs in
`e2e/guides/` (see e2e/README.md) and again weekly by `.github/workflows/docs-screens.yml`.
A new guide is a Markdown page, its spec, and a line in the sidebar and in `how-to/index.md`.
