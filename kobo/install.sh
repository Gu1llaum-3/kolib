#!/bin/sh
# Installs or updates Kolib on the Kobo plugged into this Mac or Linux computer.
# Only writes to .adds/kolib and .adds/nm/kolib: books, KOReader and the Kobo software are left alone.
# KOBO=/path/to/the/Kobo picks the device by hand.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
PORTING=https://github.com/Gu1llaum-3/kolib/blob/main/docs/porting.md
export COPYFILE_DISABLE=1 # no "._" files from macOS

stop() {
	echo >&2
	printf '%s\n' "$@" >&2
	exit 1
}

if [ -z "${KOBO:-}" ]; then
	for d in /Volumes/* "/media/${USER:-}"/* "/run/media/${USER:-}"/* /media/*; do
		[ -f "$d/.kobo/version" ] || continue
		[ -z "${KOBO:-}" ] || stop "Several Kobos are plugged in. Keep only one, then start again."
		KOBO=$d
	done
fi
[ -n "${KOBO:-}" ] && [ -f "$KOBO/.kobo/version" ] ||
	stop "No Kobo found." "Plug it in with a USB cable, tap \"Connect\" on its screen, then start again."
[ -d "$KOBO/.adds/nm" ] ||
	stop "NickelMenu is missing: it is the menu that starts Kolib." \
		"1. Download KoboRoot.tgz from https://github.com/pgaskin/NickelMenu/releases/latest" \
		"2. Put it in the hidden .kobo folder of the Kobo, without opening it." \
		"3. Eject the Kobo, unplug it, and wait for it to restart." \
		"Then start this again."
[ -f "$HERE/kolib" ] && [ -f "$HERE/kolib.sh" ] && [ -f "$HERE/nickelmenu" ] ||
	stop "Some files are missing next to this script. Unzip the whole archive first."

model=$(tr -d '\r\n' <"$KOBO/.kobo/version" | tail -c 3)
experimental=
case $model in
374 | 378) echo "Kobo Aura H2O Edition 2 found in $KOBO" ;;
*)
	echo "This Kobo (model $model) is not an Aura H2O Edition 2, the only one Kolib was made for."
	echo "It will most likely not work. How to adapt it: $PORTING"
	printf 'Install it anyway, to try? [y/N] '
	read -r answer || answer=
	case $answer in y | Y | yes) experimental=1 ;; *) stop "Nothing was installed." ;; esac
	;;
esac

to=$KOBO/.adds/kolib
mkdir -p "$to"
# Under another name first: an interrupted copy must not leave half a program behind.
for f in kolib kolib.sh; do
	cp "$HERE/$f" "$to/$f.new"
	cmp -s "$HERE/$f" "$to/$f.new" || stop "The copy went wrong. Is the Kobo full?"
done
for f in kolib kolib.sh; do mv -f "$to/$f.new" "$to/$f"; done
if [ -n "$experimental" ] && [ ! -f "$to/experimental" ]; then echo "374 300" >"$to/experimental"; fi
cp "$HERE/nickelmenu" "$KOBO/.adds/nm/kolib"
sync

echo "Kolib is installed."
if command -v diskutil >/dev/null && diskutil eject "$KOBO" >/dev/null 2>&1; then
	echo "Unplug the Kobo, then open NickelMenu > Kolib."
else
	echo "Eject the Kobo, unplug it, then open NickelMenu > Kolib."
fi
