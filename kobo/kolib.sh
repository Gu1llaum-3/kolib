#!/bin/sh
# Runs Kolib in place of the Kobo software ("Nickel"), then always starts Nickel again.
# Nothing is written to the system: turning the reader off and on is enough to get the original Kobo back.
# Nickel starts this script, so we inherit its variables, which it will need when we hand back.
DIRECTORY=/mnt/onboard/.adds/kolib
cd "$DIRECTORY" || exit 1

[ -f kolib.log ] && [ "$(wc -c <kolib.log)" -gt 262144 ] && mv kolib.log kolib.old.log
exec >>kolib.log 2>&1
echo "== Launch $(date)"

# Before closing anything: is this model known, and can the screen be read?
if ! ./kolib check; then
	echo "Device refused, Nickel is left alone."
	exit 1
fi

sync
killall -q -TERM nickel hindenburg sickel fickel adobehost foxitpdf iink dhcpcd-dbus dhcpcd bluealsa bluetoothd fmon
n=0
while pidof nickel >/dev/null && [ $n -lt 20 ]; do
	usleep 250000
	n=$((n + 1))
done
pidof nickel >/dev/null && killall -q -KILL nickel
# With no Nickel to read it, this pipe would block plugging in over USB.
rm -f /tmp/nickel-hardware-status

# Wi-Fi off: it prevents sleep and drains the battery.
if [ -n "$WIFI_MODULE" ] && grep -q "^$WIFI_MODULE " /proc/modules; then
	killall -q -TERM udhcpc default.script wpa_supplicant
	usleep 500000
	ifconfig "${INTERFACE:-eth0}" down
	rmmod "$WIFI_MODULE"
	grep -q "^sdio_wifi_pwr " /proc/modules && rmmod sdio_wifi_pwr
fi

./kolib
echo "== Kolib ended, code $?"
sync

# Back to Nickel, in the environment it started us from.
cd /
unset OLDPWD
export LD_LIBRARY_PATH=/usr/local/Kobo
rm -f /tmp/nickel-hardware-status
mkfifo /tmp/nickel-hardware-status
/usr/local/Kobo/hindenburg >/dev/null 2>&1 &
LIBC_FATAL_STDERR_=1 /usr/local/Kobo/nickel -platform kobo -skipFontLoad >/dev/null 2>&1 &
[ "$PLATFORM" != "freescale" ] && udevadm trigger &
exit 0
