# Notes for coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) first: its rules apply to you too. [docs/architecture.md](docs/architecture.md)
explains the code, [docs/testing.md](docs/testing.md) what was tried on a reader.

- Everything in the repository is in English: code, comments, commits, logs, documentation. French only appears as a
  translation of the interface.
- Every text added to or changed on screen is translated in the same commit. The test `everything_is_translated` catches
  what is missing in `ui/`, not in Rust. Never compare a displayed text to decide what to do: it changes with the language.
- French texts say "tu", in short sentences, with the typographic apostrophe (’).
- Never copy to a Kobo (`mise run kobo`) without being asked: it is somebody's everyday reader.
- `src/kobo/` is not compiled on a Mac. Run `mise run build` after touching anything it uses.
- Say plainly what was tried, where, and what was not.
