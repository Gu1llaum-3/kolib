# Contributing

Thank you for looking. Kolib is a small project with one maintainer: for anything larger than a fix, please open an issue
first.

Kolib aims to stay simple. Few settings, few icons, nothing that is not useful to reading. An idea can be good and still not
fit.

## Set up

You need [mise](https://mise.jdx.dev), git and a C++ compiler, on a Mac or Linux.

```sh
mise trust && mise install   # Rust, Zig, CMake and cargo-zigbuild, at fixed versions
mise run dev                 # the window; builds the reading engine the first time
```

| Task | Effect |
|---|---|
| `mise run verify` | Formatting, lint and tests |
| `mise run screenshots` | Every screen as a PNG, into `screenshots/` |
| `mise run build` | The program for the Kobo, into `dist/kolib` |
| `mise run kobo` | Build and copy to the Kobo plugged in |
| `mise run log` | Read the log of the Kobo plugged in |
| `mise run release` | Build the archive people download |

| Key in the window | Effect |
|---|---|
| E | Imitate the ink (delay, traces, flashes), or not |
| Z | Outline refreshed areas: green fast, blue interface, orange text, red flash |
| P | Sleep button |
| C | Plug or unplug the charger |
| ↑ ↓ | Pinch, for the text size |
| Esc | Quit |

With your own books: `mise run dev -- --books ~/Books --data data-personal`.

## Rules

- **Never put the reader at risk.** Write only to `.adds/kolib` and `.adds/nm/kolib`. No automatic start, no `KoboRoot.tgz`,
  nothing written to the system partitions or to `KoboReader.sqlite`. Always a way back to the Kobo software.
- **English** in code, comments, commits and documentation. Comments say why, not what.
- **Every text on screen in English and French**, in the same commit. In `ui/`: `@tr("English text")`, translated in
  `lang/fr/LC_MESSAGES/kolib.po`. In Rust: `localized!("{n} pages read", "{n} pages lues")`. Whole sentences, never pieces
  put together. If you do not speak French, say so in the pull request.
- **Made for ink.** Six greys, no shadow, no animation, pages rather than scrolling. Touch targets of at least 44 units (one
  unit is 1/132.5 inch).
- **Licences.** KOReader and Plato are under the AGPL: learn facts from them, do not copy code. Never add a book that is not
  in the public domain.

## Pull requests

1. Run `mise run verify`. There is no continuous integration: please run it yourself.
2. If you touched a screen, look at it in both languages and both sizes (`--model h2o2` and `--model libra`).
3. If you touched `src/kobo/`, run `mise run build`: the tests on a Mac do not compile that part.
4. Say what you tried, on which device, and what you did not. Update [docs/testing.md](docs/testing.md).

To bring Kolib to another reader, see [docs/porting.md](docs/porting.md).
