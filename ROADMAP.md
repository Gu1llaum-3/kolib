# Roadmap

Ideas for Kolib, in no particular order. What was tried on a reader is in [docs/testing.md](docs/testing.md).

## Next

- **Comics**: the full page works, but is a little small on the H2O 2. To choose after trying manga: cropping white
  margins, next volume, right-to-left order, lightening, double pages, thumbnails. No panel-by-panel view: automatic
  detection was tried, and about one page in four was cut wrongly.
- **More Kobos**, with the help of people who have them: see [docs/porting.md](docs/porting.md).

## Ideas

- **Deleting a book**, after a confirmation. This breaks the rule of only writing to Kolib's own folder: the exception has to be
  decided, and the reaction of the Kobo software to a missing book checked. Hiding a book would be safe.
- **Wi-Fi**, only for the time of a synchronisation, reusing the networks saved by the Kobo software. Delicate point:
  getting an address normally rewrites `/etc/resolv.conf`, in the system.
- **FreshRSS**, to read articles offline, through its API compatible with Google Reader. Needs Wi-Fi.
- **OPDS catalogues**, to get books from Calibre or a public catalogue. Needs Wi-Fi and a fuller keyboard.
- **Parts to turn on or hide**: games, comics, statistics.
- **More games**, offline and without animation: solitaire, chess, draughts, nonograms. Stopping before the list gets long.
- **Paging lists by swiping**, on top of the page buttons.

## Later

- Reading statistics.
- CBR comics.
- Audiobooks on the Libra Colour.
- A warmer light in the evening.
- Real bold and italic for Literata.
