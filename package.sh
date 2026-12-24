#!/bin/sh
# Builds the public LINUX-8080 install packages into dist/packages/:
#   .deb (Debian, Ubuntu, Mint…), .rpm (Fedora, openSUSE…), .pkg.tar.zst (Arch, Manjaro…)
#   and a .tar.gz with install.sh for any other distribution.
# The packages install the VST3 plug-in in /usr/lib/vst3, the CLAP plug-in in /usr/lib/clap
# and the stand-alone app in /usr/bin (with a menu entry).
# Public packages never contain the banks converted from the original (no original-banks feature).
# The .rpm needs rpmbuild (set RPMBUILD=/path/to/rpmbuild if it isn't on PATH).
set -e
cd "$(dirname "$0")"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
NAME=linux8080
OUT="$(pwd)/dist/packages"
WORK="$(pwd)/target/packaging"
rm -rf "$OUT" "$WORK"
mkdir -p "$OUT" "$WORK"

CARGO_TARGET_DIR=target/public cargo build --release
SO=target/public/release/liblinux808.so
APP=target/public/release/linux808

# --- the files, laid out as they are installed -------------------------------------------
ROOT="$WORK/root"
mkdir -p "$ROOT/usr/lib/vst3/LINUX-8080.vst3/Contents/x86_64-linux" "$ROOT/usr/lib/clap" "$ROOT/usr/bin" \
         "$ROOT/usr/share/applications" "$ROOT/usr/share/icons/hicolor/256x256/apps" "$ROOT/usr/share/doc/$NAME"
install -m 755 "$SO" "$ROOT/usr/lib/vst3/LINUX-8080.vst3/Contents/x86_64-linux/LINUX-8080.so"
install -m 755 "$SO" "$ROOT/usr/lib/clap/LINUX-8080.clap"
install -m 755 "$APP" "$ROOT/usr/bin/linux8080"
install -m 644 packaging/linux8080.desktop "$ROOT/usr/share/applications/linux8080.desktop"
install -m 644 packaging/linux8080.png "$ROOT/usr/share/icons/hicolor/256x256/apps/linux8080.png"
install -m 644 README.md "$ROOT/usr/share/doc/$NAME/README.md"
install -m 644 LICENSE "$ROOT/usr/share/doc/$NAME/LICENSE"
cat > "$ROOT/usr/share/doc/$NAME/copyright" <<EOF
LINUX-8080, copyright (C) 2026 cp1975-byte
Source: https://github.com/cp1975-byte/linux-808
License: GPL-3.0-or-later. The full text is in LICENSE, next to this file.
EOF
chmod 644 "$ROOT/usr/share/doc/$NAME/copyright"
SIZE_KB=$(du -sk "$ROOT/usr" | cut -f1)
SUMMARY="Analog rhythm machine: VST3 + CLAP plug-in and stand-alone app"

# --- .deb ---------------------------------------------------------------------------------
DEB="$WORK/deb"
cp -a "$ROOT" "$DEB"
mkdir -p "$DEB/DEBIAN"
cat > "$DEB/DEBIAN/control" <<EOF
Package: $NAME
Version: $VERSION
Architecture: amd64
Maintainer: LINUX-8080 <noreply@users.noreply.github.com>
Installed-Size: $SIZE_KB
Depends: libc6 (>= 2.39), libgl1, libx11-6, libx11-xcb1, libxcb1
Recommends: libpulse0 | libasound2t64 | libasound2
Conflicts: linux808
Replaces: linux808
Section: sound
Priority: optional
Homepage: https://github.com/cp1975-byte/linux-808
Description: $SUMMARY
 LINUX-8080 (formerly LINUX-808) is an analog-style rhythm composer:
 11 analog-style voices, a 16/32-step sequencer with variations A-H,
 per-instrument outputs, MIDI learn and MIDI/WAV export.
 Installs the VST3 plug-in in /usr/lib/vst3, the CLAP plug-in in /usr/lib/clap
 and the stand-alone app with a menu entry.
EOF
dpkg-deb --root-owner-group --build "$DEB" "$OUT/${NAME}_${VERSION}_amd64.deb" >/dev/null

# --- .rpm ---------------------------------------------------------------------------------
RPMBUILD=${RPMBUILD:-$(command -v rpmbuild || true)}
if [ -n "$RPMBUILD" ]; then
    # rpmbuild can't cope with spaces in paths: work in a temporary folder
    R=$(mktemp -d /tmp/linux8080-rpm.XXXXXX)
    mkdir -p "$R/SPECS" "$R/BUILD" "$R/RPMS"
    cp -a "$ROOT" "$R/root"
    cat > "$R/SPECS/$NAME.spec" <<EOF
Name:           $NAME
Version:        $VERSION
Release:        1
Summary:        $SUMMARY
License:        GPL-3.0-or-later
URL:            https://github.com/cp1975-byte/linux-808
BuildArch:      x86_64
AutoReqProv:    no
Obsoletes:      linux808 < 0.10.6
Requires:       libGL.so.1()(64bit), libX11.so.6()(64bit), libX11-xcb.so.1()(64bit), libxcb.so.1()(64bit)
%define _build_id_links none
%define debug_package %{nil}
%define __os_install_post %{nil}

%description
LINUX-8080 (formerly LINUX-808) is an analog-style rhythm composer.
Installs the VST3 plug-in in /usr/lib/vst3, the CLAP plug-in in /usr/lib/clap
and the stand-alone app with a menu entry.

%install
mkdir -p %{buildroot}
cp -a $R/root/usr %{buildroot}/

%files
/usr/lib/vst3/LINUX-8080.vst3
/usr/lib/clap/LINUX-8080.clap
/usr/bin/linux8080
/usr/share/applications/linux8080.desktop
/usr/share/icons/hicolor/256x256/apps/linux8080.png
/usr/share/doc/$NAME
EOF
    "$RPMBUILD" --quiet --define "_topdir $R" --define "_rpmdir $R/RPMS" -bb "$R/SPECS/$NAME.spec"
    cp "$R"/RPMS/x86_64/*.rpm "$OUT/${NAME}-${VERSION}-1.x86_64.rpm"
    rm -rf "$R"
else
    echo "rpmbuild not found: skipping the .rpm"
fi

# --- Arch .pkg.tar.zst --------------------------------------------------------------------
python3 -I packaging/make_arch.py "$ROOT" "$OUT/${NAME}-${VERSION}-1-x86_64.pkg.tar.zst" "$VERSION" "$SUMMARY" "$SIZE_KB"

# --- .tar.gz for any distribution ---------------------------------------------------------
T="$WORK/LINUX-8080-$VERSION-linux-x86_64"
mkdir -p "$T"
cp -a "$ROOT/usr/lib/vst3/LINUX-8080.vst3" "$T/"
install -m 755 "$SO" "$T/LINUX-8080.clap"
install -m 755 "$APP" "$T/linux8080"
install -m 755 packaging/install.sh "$T/install.sh"
install -m 644 packaging/linux8080.desktop packaging/linux8080.png README.md LICENSE "$T/"
tar -C "$WORK" --owner=0 --group=0 -czf "$OUT/LINUX-8080-$VERSION-linux-x86_64.tar.gz" "$(basename "$T")"

(cd "$OUT" && sha256sum * > SHA256SUMS)
echo "Packages are in $OUT:"
ls -1 "$OUT"
