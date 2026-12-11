# Browser end-to-end tests

Playwright drives the real Daydream server in Chromium. Every test gets its own server on a
free port, serving its own fresh copy of the stock 1.11p world, with its own `DAYDREAM_HOME`,
so tests run in parallel and never see each other's edits or the machine's own games.

## Run them

```sh
cd e2e
npm ci
npx playwright install chromium   # once per machine
npm test                          # or: npx playwright test tests/library.spec.ts -g "Delete"
```

Before the tests, global setup runs `cargo build -p daydream` (quick when nothing changed)
and, the first time, makes the stock world in `e2e/.cache/stock-realm` with
`daydream convert --stock`, which uses the stock package `cargo test` already keeps in
`~/.cache/daydream/stock` (downloading it if it is missing). Delete `e2e/.cache` to make it again.

The server embeds the committed UI bundle, so after changing `web/src` run `npm run build`
in `web/` first; global setup's cargo build then picks it up.

| Variable | What it does |
|---|---|
| `DAYDREAM_BIN` | Use this server binary; skip the cargo build |
| `DAYDREAM_E2E_NO_BUILD` | Skip the cargo build and use `target/debug/daydream` as it is |
| `DAYDREAM_STOCK_ZIP` | Make the stock world from this copy of the stock package zip |
| `DAYDREAM_E2E_DATS` | Make the stock world from this folder of stock 1.11p `.DAT` files instead (Nightmare-Redux's `_fresh dats.7z`, `MajorMUD v1.11p final`, names uppercased) |

Debugging: `npx playwright test --headed`, `--debug`, or `--trace on` then
`npx playwright show-trace test-results/<test>/trace.zip`. A failing test attaches a
screenshot and the server's log.

## Write one

```ts
import { expect, test } from '../harness/fixtures';

test('editing an item saves it', async ({ app, api }) => {
  const card = await app.record('Items', [14]);   // opens #/items/14, waits for the card
  await card.set('AC', 181);                      // a field by the label the card shows
  await card.save();                              // waits for "Saved item 14"
  expect((await api.row('Items', [14])).values['AC']).toBe(181);   // read back
  await app.changes.expectCount(1);
});
```

The fixtures (`harness/fixtures.ts`):

- `world`: the test's server (`url`, `realm`, `games`, `home`, `log()`, and `restart()`, which stops
  it and starts it again on the same files, to check an edit survives reopening the game). Set it up per file or
  `describe` with `test.use({ worldOptions: { … } })`:
  - `prepare({ dir, realm, games, home })` changes files before the server starts (put a game
    folder in `games`, break a record);
  - `args` adds `daydream serve` arguments;
  - `noRealm` starts with no game open, the stock world under `games` for the picker to find.
- `api`: the server's JSON API (`harness/api.ts`): `row`, `rowIfAny`, `rows`, `save`, `insert`,
  `remove`, `changes`, `history`, `undo`, `redo`, `games`, `openGame`, and `get`/`post`/`call`
  for any other route. Use it to set a world up quickly and to check what the UI wrote.
- `app`: page helpers (`harness/app.ts`): `goto(hash)`, `place('World')`, `table('Items')`
  (the list: `find`, `row`, `chip`, `create`), `record(table, key)` (the card: `field`, `set`,
  `value`, `view`, `save`, `discard`, `copy`, `delete`), `changes` (the tray: `expectCount`,
  `open`, `rows`, `undo`, `redo`, `takeBack`), `toast(text)`, `undoKey`/`redoKey`.
- `harness/editors.ts`: the per-type editors' parts: `section(card, 'Abilities')` (`set`, `add`,
  `clear`, `pickFor`), `Picker`, `editText`, `Attacks` (a monster's), and `GridView` (the
  spreadsheet grid and its Columns picker).
- `harness/games.ts`: game folders for the picker to find, put in `prepare` (`putWorldgroup`,
  `putMbbsemu`, `putSilvermere`; their files are made once from the stock world into `e2e/.cache`),
  `FakeGame` (a stand-in game process running in a folder), and the `Worlds` page and `WorldPill`.
- `harness/places.ts`: Home, the search palette, the inspector, Compare, a card's problems, Story,
  the Combat lab and the theme menu.
- `page` fails the test on an uncaught error in the page; `test.use({ failOnPageError: false })`
  turns that off.

Reach the UI through the helpers, and add new ones to `harness/app.ts` (a class per place) rather
than putting selectors in tests, so a change to the markup is fixed in one spot. Prefer roles
and accessible names; where there are none, name the CSS class in the helper.

The stock world has no players, bank books or gangs: add them in `prepare` or through `api`.

## In CI

`.github/workflows/e2e.yml` builds the server once and hands it to the test jobs, which build
nothing; the stock package, silvermere's release and Chromium are cached.

- Every pull request: `npm run test:smoke` (about 50 tests: the harness, Library, Home and
  search, the themes, Story and the Combat lab), about a minute of tests, beside CI.
- Pull requests touching `web/`, `e2e/`, `crates/daydream-server/` or the workflow, pushes to
  main that do, nightly and by hand (Actions → Browser tests → Run workflow): the whole suite,
  split over two runners. The smoke run is skipped then.

In CI a failing test is retried once with a trace, and a pass on the retry is reported as
flaky. A failing run uploads `e2e-report-*` (the HTML report, traces and screenshots):
unzip it and run `npx playwright show-report playwright-report`.

When adding a spec file, think about whether it belongs in the smoke list in `package.json`:
keep the smoke run to about a minute.

## The docs site's pictures

The how-to guides on the docs site (`docs/how-to/`) show a picture for each step. They are
taken by `guides/`, a spec per guide that does each step on a fresh world as the guide tells a
reader to, and saves `docs/how-to/images/<guide>-<step>.png` with the control to press outlined
(`guides/shots.ts`). They run on their own config, never with the tests above:

```sh
npm run screens                                   # every guide, then shrinks the pictures (needs Pillow)
npx playwright test -c playwright.guides.config.ts guides/new-item.spec.ts   # one guide
```

Change a guide's steps and its spec together, and keep the picture names in step with the
Markdown that shows them. `.github/workflows/docs-screens.yml` takes them all again weekly and
opens a pull request when any changed.
