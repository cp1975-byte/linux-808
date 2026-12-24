#!/bin/sh
# LINUX-8080 installer for any Linux distribution.
#   ./install.sh             install for this user  (~/.vst3, ~/.clap, ~/.local)
#   sudo ./install.sh        install for everyone   (/usr/lib/vst3, /usr/lib/clap, /usr)
#   ./install.sh --uninstall remove it again (use sudo if it was installed with sudo)
set -e
cd "$(dirname "$0")"

if [ "$(id -u)" = "0" ]; then
    VST3=/usr/lib/vst3; CLAP=/usr/lib/clap; BIN=/usr/bin; SHARE=/usr/share
else
    VST3="$HOME/.vst3"; CLAP="$HOME/.clap"; BIN="$HOME/.local/bin"; SHARE="$HOME/.local/share"
fi

# Copies from before the rename (LINUX-808): removed on install and on uninstall.
remove_old() {
    rm -rf "$VST3/LINUX-808.vst3"
    rm -f "$CLAP/LINUX-808.clap" "$BIN/linux808" \
          "$SHARE/applications/linux808.desktop" "$SHARE/icons/hicolor/256x256/apps/linux808.png"
}

if [ "$1" = "--uninstall" ]; then
    rm -rf "$VST3/LINUX-8080.vst3"
    rm -f "$CLAP/LINUX-8080.clap" "$BIN/linux8080" \
          "$SHARE/applications/linux8080.desktop" "$SHARE/icons/hicolor/256x256/apps/linux8080.png"
    remove_old
    echo "LINUX-8080 removed."
    exit 0
fi

mkdir -p "$VST3" "$CLAP" "$BIN" "$SHARE/applications" "$SHARE/icons/hicolor/256x256/apps"
remove_old
rm -rf "$VST3/LINUX-8080.vst3"
cp -r LINUX-8080.vst3 "$VST3/"
install -m 755 LINUX-8080.clap "$CLAP/LINUX-8080.clap"
install -m 755 linux8080 "$BIN/linux8080"
install -m 644 linux8080.desktop "$SHARE/applications/linux8080.desktop"
install -m 644 linux8080.png "$SHARE/icons/hicolor/256x256/apps/linux8080.png"

echo "LINUX-8080 installed:"
echo "  VST3 plug-in: $VST3/LINUX-8080.vst3"
echo "  CLAP plug-in: $CLAP/LINUX-8080.clap"
echo "  Stand-alone:  $BIN/linux8080"
echo "Rescan plug-ins in your music program to see it."
