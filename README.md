<p align="center">
  <img src="docs/images/hero.png" alt="Kolib on three e-readers: the library, the home screen, and the reading menu" width="880">
</p>

<p align="center">
  A simple, good-looking reading app for the Kobo Aura H2O Edition 2.<br>
  <a href="#install">Install</a> · <a href="docs/porting.md">Another Kobo?</a> · <a href="CONTRIBUTING.md">Contribute</a>
</p>

## Why Kolib

I wanted to read on my Kobo with something other than its own software. So I tried
[KOReader](https://koreader.rocks). It is remarkable: it opens nearly everything, runs on nearly everything, and has a
setting for nearly everything.

That was my problem. I only wanted to pick up my book.

So I made Kolib, around three ideas:

- **Your book first.** Open Kolib, tap the cover, you are back on your page.
- **Few settings.** The ones that matter when reading, and nothing to configure before starting.
- **Made for ink.** Real typography, plain black and white, pages instead of scrolling, nothing that moves.

## Reading

<img src="docs/images/reading.png" alt="A page of Around the World in Eighty Days, and the text settings with a live preview" width="880">

EPUB and kepub, with contents, search, bookmarks, and four fonts, plus your own. Text settings show their effect on the
page you are reading. Pin up to three pages, such as a map, and keep them one tap away. CBZ comics open full page, and zoom
where you tap.

## Your library

<img src="docs/images/library.png" alt="Books as a list with their progress, and the to-be-read pile" width="880">

By author, by series, as covers or as a list. And a real to-be-read pile, that you put in order yourself. When you finish
a volume, the home screen offers the next one.

## And a few games

<img src="docs/images/games.png" alt="A sudoku, and Crowns, a logic puzzle" width="880">

Sudoku, Crowns, Sun & Moon, minesweeper, and Twelve Heads, a solo card game with twelve portraits to bring down. All offline,
and no puzzle ever needs guessing.

## Kolib or KOReader?

| | Kolib | KOReader |
|---|---|---|
| Aim | Read simply | Do everything, your way |
| Formats | EPUB, kepub, CBZ | Those, PDF, DjVu and many more |
| Devices | One Kobo model so far | Kobo, Kindle, PocketBook, Android… |
| Settings | A handful | As many as you like |
| Wi-Fi, catalogues, plugins | No | Yes |

If you read PDFs, sync between devices or love to tweak, take KOReader. Both can live on the same Kobo.

## Install

> [!WARNING]
> Kolib is young, and was tried on **one** reader: a Kobo Aura H2O Edition 2, model 374. Model 378 is supported in the code
> but was never tried. There is no warranty. Copy your books to a computer first.

Kolib runs **next to** the Kobo software, without replacing it. Leave it from its menu, or turn the reader off and on, and the
Kobo software is back.

You need a USB cable and [NickelMenu](https://pgaskin.net/NickelMenu/), the menu Kolib is started from.

1. Install NickelMenu if you do not have it.
2. Download the latest `kolib-….zip` from the [releases](https://github.com/Gu1llaum-3/kolib/releases) and unzip it.
3. Plug the Kobo in and tap "Connect".
4. Start `install.command` (Mac), `install.bat` (Windows) or `install.sh` (Linux).
5. Unplug the Kobo, then choose NickelMenu > Kolib.

[The full guide](docs/install.md) takes you through each step, and covers updating, removing and problems. Kolib speaks
English and French, and starts in the language of your Kobo.

### Another Kobo

Each Kobo drives its screen, touch and lights differently, so Kolib may well not work on yours. The installer still lets you
try, and Kolib gives way to the Kobo software if it recognises no touch within two minutes.

Want it on your reader? [Porting to another Kobo](docs/porting.md) says what to look at, what to change, and how to send it.
Even the log of a failed try is useful.

### Known limits

- No USB connection while Kolib runs: go back to the Kobo software first.
- Protected books bought from Kobo are not shown, and Kobo's own reading progress is not imported.
- Wi-Fi is turned off while Kolib runs.

## Build it

With [mise](https://mise.jdx.dev), on a Mac or Linux:

```sh
mise trust && mise install
mise run dev      # Kolib in a window, with demo books
```

[CONTRIBUTING.md](CONTRIBUTING.md) has the rest, [docs/architecture.md](docs/architecture.md) explains how it is made, and
[docs/testing.md](docs/testing.md) what was tried on a real reader.

## Thanks and licence

Kolib is free software under the [GPL 3](LICENSE). It stands on [Slint](https://slint.dev) for its screens (used under
GPL 3) and [crengine-ng](https://gitlab.com/coolreader-ng/crengine-ng) for its pages (GPL 2 or later). The fonts Bricolage
Grotesque, Figtree, Literata, Bioterata and OpenDyslexic are under the SIL Open Font License, see `fonts/`.

FBInk, KOReader and Plato taught it how to talk to a Kobo; the code was then written anew. Kolib is not affiliated with
Rakuten Kobo. The book shown above is Jules Verne's *Around the World in Eighty Days*, from
[Project Gutenberg](https://www.gutenberg.org/ebooks/103).
