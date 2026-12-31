# Porting to another Kobo

Kolib was made on a Kobo Aura H2O Edition 2. Books, screens and games do not depend on the device: everything that does is
in `src/kobo/` and `kobo/kolib.sh`.

## The risk

Kolib writes nothing to the system, and turning the reader off and on brings the Kobo software back. On an unknown model,
expect a frozen, blank or scrambled screen, not a broken reader. Nobody has checked this on your model though: copy your
books first, and only try if you accept that risk.

## Trying

The installer offers to continue on an unknown model. It then writes the file `.adds/kolib/experimental`, which you can
edit:

```
374 300
```

- The first number is the model to imitate: `374` or `378`. They differ in the screen command and the direction of touch.
- The second is the density of your screen, in dots per inch. 300 on most recent models.

Without this file, Kolib refuses an unknown model before closing the Kobo software. With it, two safeguards remain: Kolib
still checks that it can open the screen and touch before closing anything, and it closes after two minutes without a
recognised touch.

Start Kolib, wait two minutes, then read `.adds/kolib/kolib.log`.

## What to find out

| What | Where it is in Kolib | How the H2O 2 does it |
|---|---|---|
| Model number | `src/kobo/mod.rs` | last digits of `.kobo/version`: 374 or 378 |
| Screen size, density | `src/kobo/mod.rs`, `src/kobo/screen.rs` | 1080 × 1440, 265 dpi |
| Screen command | `src/kobo/screen.rs` | i.MX `mxcfb` update, with two different layouts |
| Touch device and direction | `src/kobo/touch.rs` | `/dev/input/event1`, sideways, mirrored on 378 |
| Buttons, sleep cover | `src/kobo/touch.rs` | `/dev/input/event0` |
| Front light | `src/kobo/lights.rs` | `lm3630a_leda` and `lm3630a_ledb` in `/sys/class/backlight` |
| Battery | `src/kobo/power.rs` | `mc13892_bat` in `/sys/class/power_supply` |
| Sleep | `src/kobo/power.rs` | kernel state files, retried when refused |
| Wi-Fi, start and return | `kobo/kolib.sh` | the variables given by the Kobo software |

[FBInk](https://github.com/NiLuJe/FBInk), [KOReader](https://github.com/koreader/koreader) and
[Plato](https://github.com/baskerville/plato) know most Kobos and are the best places to find these facts. KOReader and Plato
are under the AGPL: take the numbers and the order of the steps, not their code.

Recent models, with a colour screen or a MediaTek processor, use other screen commands. Expect more work there.

## Order of work

1. Add a variant to `Version`, and its number in `version()`.
2. Get one full image on screen, then partial updates.
3. Touch: all four corners, then swipe and pinch.
4. Return to the Kobo software, several times.
5. Light, battery, sleep. A night of sleep shows whether the battery holds.

`mise run dev -- --model libra` shows Kolib at another size on the computer.

## Sending it

Open an issue as soon as you start: someone may already be on it. Say which model and Kobo software version you have, and
join the log. In the pull request, list what you tried on the reader and what you did not. A port that only covers a part
is welcome if it says so, and if models 374 and 378 behave as before.
