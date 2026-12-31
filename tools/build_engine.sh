#!/bin/sh
# Builds crengine-ng, the reading engine, and its libraries into target/engine/<target>.
# Without argument: for this computer. With a Rust target: for the Kobo, through Zig.
set -eu
cd "$(dirname "$0")/.."
ROOT=$PWD/target/engine
TARGET=${1:-host}
OUT=$ROOT/$TARGET
MARKER=$OUT/complete
PATCH_FILE=$PWD/engine/crengine.patch
FINGERPRINT=$(git hash-object tools/build_engine.sh "$PATCH_FILE" | tr "\n" " ")
[ -f "$MARKER" ] && [ "$(cat "$MARKER")" = "$FINGERPRINT" ] && exit 0

rm -rf "$OUT"
mkdir -p "$ROOT/sources" "$OUT/tools" "$OUT/build"

# Each repository is taken at a precise commit: git itself checks that the contents are right.
# One directory per version, patch included: changing it overwrites nothing.
fetch() { # name, repository, commit, optional patch
	d=$ROOT/sources/$1-$3${4:+-$(git hash-object "$4")}
	if [ ! -d "$d" ]; then
		echo "Downloading $1"
		rm -rf "$d.partial"
		git init -q "$d.partial"
		git -C "$d.partial" fetch -q --depth 1 "$2" "$3"
		git -C "$d.partial" merge -q --ff-only FETCH_HEAD
		[ -z "${4:-}" ] || git -C "$d.partial" apply "$4"
		mv "$d.partial" "$d"
	fi
	ln -sfn "$d" "$OUT/build/$1.src"
}
fetch zlib https://github.com/madler/zlib da607da739fa6047df13e66a2af6b8bec7c2a498                 # 1.3.2
fetch png https://github.com/pnggroup/libpng cd952f49f95bb27154ae77dbb103032d95f6e580              # 1.6.59
fetch jpeg https://github.com/libjpeg-turbo/libjpeg-turbo 1c00544ba99ec151c3f4aa3c93c099f9079950cc # 3.2.2
fetch freetype https://github.com/freetype/freetype c740f0fda4274d6ffd2e5b64a25b06ef69803a07       # 2.14.3
fetch harfbuzz https://github.com/harfbuzz/harfbuzz a0e2a3c00ecdfa256535300ca445b0272527b06e       # 14.6.0
fetch unibreak https://github.com/adah1972/libunibreak 304585d8e2d63187507368d612c3d5fff1486368    # 6.1
fetch crengine https://gitlab.com/coolreader-ng/crengine-ng.git 054956e710a0bfe7e348b0e9e29eb9bdcea2db13 "$PATCH_FILE"

set -- -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
	-DCMAKE_INSTALL_PREFIX="$OUT" -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_PREFIX_PATH="$OUT" \
	-DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DCMAKE_DISABLE_FIND_PACKAGE_PkgConfig=ON \
	-DZLIB_LIBRARY="$OUT/lib/libz.a" -DZLIB_INCLUDE_DIR="$OUT/include" -Wno-dev
if [ "$TARGET" != host ]; then
	# Both H2O 2 versions have a Cortex-A9.
	for o in cc c++ ar ranlib; do
		case $o in cc | c++) a="-target arm-linux-musleabihf -mcpu=cortex_a9" ;; *) a= ;; esac
		printf '#!/bin/sh\nexec zig %s %s "$@"\n' "$o" "$a" >"$OUT/tools/$o"
		chmod +x "$OUT/tools/$o"
	done
	# Only search in OUT: otherwise CMake picks up the Mac's libraries.
	set -- "$@" -DCMAKE_SYSTEM_NAME=Linux -DCMAKE_SYSTEM_PROCESSOR=arm \
		-DCMAKE_C_COMPILER="$OUT/tools/cc" -DCMAKE_CXX_COMPILER="$OUT/tools/c++" \
		-DCMAKE_AR="$OUT/tools/ar" -DCMAKE_RANLIB="$OUT/tools/ranlib" \
		-DCMAKE_FIND_ROOT_PATH="$OUT" -DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY \
		-DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=ONLY -DCMAKE_FIND_ROOT_PATH_MODE_PACKAGE=ONLY
fi

# The cores are shared between the builds started at the same time.
CORES=$(getconf _NPROCESSORS_ONLN)
JOBS=$((CORES / 4 > 0 ? CORES / 4 : 1))
build() { # name, options...
	n=$1
	shift
	echo "Building $n ($TARGET)"
	c=$OUT/build/$n
	if ! { cmake -S "$c.src" -B "$c" "$@" && cmake --build "$c" --parallel "$JOBS" && cmake --install "$c"; } >"$OUT/$n.log" 2>&1; then
		tail -n 40 "$OUT/$n.log" >&2
		echo "$n failed. Full log: $OUT/$n.log" >&2
		exit 1
	fi
}
build zlib "$@" -DZLIB_BUILD_SHARED=OFF -DZLIB_BUILD_TESTING=OFF
# libunibreak has no CMake files: a few C files are enough.
s=$(readlink "$OUT/build/unibreak.src")
rm "$OUT/build/unibreak.src"
mkdir "$OUT/build/unibreak.src"
cat >"$OUT/build/unibreak.src/CMakeLists.txt" <<EOF
cmake_minimum_required(VERSION 3.20)
project(unibreak C)
file(GLOB C $s/src/*.c)
list(FILTER C EXCLUDE REGEX "test")
add_library(unibreak STATIC \${C})
install(TARGETS unibreak DESTINATION lib)
file(GLOB H $s/src/*.h)
install(FILES \${H} DESTINATION include)
EOF
# These libraries do not depend on each other, except HarfBuzz on FreeType.
build png "$@" -DPNG_SHARED=OFF -DPNG_TESTS=OFF -DPNG_TOOLS=OFF -DPNG_FRAMEWORK=OFF &
P1=$!
build jpeg "$@" -DENABLE_SHARED=OFF -DWITH_TURBOJPEG=OFF -DWITH_TOOLS=OFF -DWITH_TESTS=OFF -DWITH_SIMD=OFF &
P2=$!
build unibreak "$@" &
P3=$!
build freetype "$@" -DFT_REQUIRE_ZLIB=ON -DFT_DISABLE_PNG=ON -DFT_DISABLE_HARFBUZZ=ON \
	-DFT_DISABLE_BROTLI=ON -DFT_DISABLE_BZIP2=ON
build harfbuzz "$@" -DHB_HAVE_FREETYPE=ON -DHB_HAVE_CORETEXT=OFF -DHB_BUILD_SUBSET=OFF
wait $P1
wait $P2
wait $P3
JOBS=$((CORES / 2 > 0 ? CORES / 2 : 1))
build crengine "$@" -DOFFLINE_BUILD_MODE=ON -DUSE_COLOR_BACKBUFFER=OFF -DGRAY_BACKBUFFER_BITS=8 \
	-DUSE_CHM=OFF -DUSE_ANTIWORD=OFF -DUSE_MD4C=OFF -DWITH_LIBPNG=ON -DWITH_LIBJPEG=ON -DWITH_FREETYPE=ON \
	-DWITH_HARFBUZZ=ON -DWITH_LIBUNIBREAK=ON -DWITH_LIBWEBP=OFF -DWITH_LIBJXL=OFF -DWITH_FRIBIDI=OFF \
	-DWITH_ZSTD=OFF -DWITH_UTF8PROC=OFF -DWITH_XXHASH=OFF -DWITH_FONTCONFIG=OFF

rm -rf "$OUT/build"
echo "$FINGERPRINT" >"$MARKER"
echo "Engine ready: $OUT"
