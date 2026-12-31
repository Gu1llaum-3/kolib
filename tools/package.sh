#!/bin/sh
# Turns dist/kolib into dist/kolib-<version>.zip and its checksum.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p dist/kolib/licenses
cp fonts/OFL-*.txt dist/kolib/licenses/
python3 tools/licenses.py "${TARGET:-armv7-unknown-linux-musleabihf}" dist/kolib/licenses/libraries.txt
# The GPL asks that whoever gets the program can get its source.
echo "Kolib $version is under the GPL 3. Its source: https://github.com/Gu1llaum-3/kolib/tree/v$version" >dist/kolib/SOURCE.txt
chmod +x dist/kolib/install.sh dist/kolib/install.command
cd dist
rm -f "kolib-$version.zip"
zip -qrX "kolib-$version.zip" kolib
shasum -a 256 "kolib-$version.zip" | tee "kolib-$version.zip.sha256"
