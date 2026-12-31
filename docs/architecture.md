# How Kolib is made

Rust, [Slint](https://slint.dev) for the screens, and [crengine-ng](https://gitlab.com/coolreader-ng/crengine-ng) in C++ to
lay out books.

```
ui/                 the screens, in Slint and in English
lang/fr/            their French translation
src/main.rs         command line
src/app.rs          links books, screens and device; the loop and the actions
src/app/            one file per part: shelves, reading, bookmarks, settings, games…
src/books/          EPUB and CBZ files, covers, reading progress
src/library.rs      filters, sorts, groups and searches books
src/reading.rs      a book open in the engine
src/preparation.rs  lays books out ahead of time, in another process
src/comic_pages.rs  comics, page by page
src/ink.rs          decides what to refresh on the e-ink, and how
src/device.rs       what Kolib asks of a device, provided by:
  src/desktop.rs      a window on the computer
  src/screenshots.rs  no screen, for PNG files and tests
  src/kobo/           the reader: screen, touch, light, sleep
src/sudoku.rs, crowns.rs, sun_and_moon.rs, minesweeper.rs, twelve_heads.rs   rules of the games, without the screen
engine/             the bridge to crengine-ng, and a patch
kobo/               the launcher, the NickelMenu entry and the installers
tools/              scripts to build the engine, the archive and the demo books
```

Slint says which area it redrew, `ink.rs` chooses the refresh mode, the device shows it. The same drawing is used
everywhere: the window shows exactly the pixels the Kobo receives.

## Things to know

- **Actions**. Slint calls the functions of the interface while it is working. They only store an `Action`, handled next.
- **Refreshes**. `Cause` decides the refresh mode. A new screen without `Cause::Screen` counts as a detail and leaves
  traces of the previous one.
- **Place in a book**. Progress is a position in the text, not a page number: it survives a change of text size. Unread
  resets progress but keeps bookmarks.
- **Preparation**. The first opening of a book can take long on the Kobo, so the likely next ones are laid out in advance. An
  interrupted preparation is started again.
- **Saved files**. One JSON file per subject in `.adds/kolib/data`. An unreadable `state.json` is set aside, never
  overwritten.
- **Safeguard**. After an install, Kolib closes if it recognises no touch within two minutes. Once this program has
  recognised a finger, the safeguard is off.
- **Sleep**. The Kobo kernel sometimes wakes up by itself: `power.rs` puts it back to sleep until the button is pressed. The
  first attempts can be refused, while the power supply of the screen settles.

## Reading engine

- crengine-ng, not KOReader's crengine: the first is GPL 2 *or later*, the second GPL 2 only, which cannot be combined with
  the GPL 3 of Slint.
- `tools/build_engine.sh` builds it with its libraries, at fixed versions. `engine/crengine.patch` adds the hyphen missing
  with Literata, removes a language lookup repeated for every piece of text (most of the opening time of a kepub), allows
  refusing the justification a book imposes, and keeps the list of fonts out of the cache fingerprint, so that adding a font
  does not throw away the prepared books.
- The directory of the hyphenation rules must end with `/`, and the built-in languages must be on. Otherwise crengine
  hyphenates badly without saying so.
- Bioterata needs the full mode of HarfBuzz, which is slower: it is only used for fonts with the `calt` rule.
- `kolib measure BOOK` opens a book ten times without cache and details each step. The Kobo takes about 30 times longer than a
  recent Mac.
- `fontique` must keep the version used by Slint: it makes fontconfig optional, and the Kobo has none.
- Left out: right-to-left scripts and WebP images in EPUB. Literata is a variable font, of which crengine only takes the regular
  drawing: bold and italic are synthesised.
