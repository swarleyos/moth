#!/bin/sh
# Installs MOTH from its packages, starts it and removes it. For a computer without
# MOTH, such as GitHub's. Needs xvfb.
set -eu
folder=$1

starts() {
    MOTH_HOME=$(mktemp -d)
    export MOTH_HOME
    xvfb-run -a dbus-run-session -- "$@" > "$MOTH_HOME/output" 2>&1 &
    pid=$!
    for _ in $(seq 120); do
        if grep -qs 'configuration loaded' "$MOTH_HOME"/logs/*; then
            kill $pid
            return 0
        fi
        sleep 0.5
    done
    echo "MOTH's interface did not load:"
    tail -n 50 "$MOTH_HOME/output" "$MOTH_HOME"/logs/* || true
    return 1
}

sudo apt-get install -y "$(realpath "$folder"/*.deb)" > /dev/null
test -f /usr/share/applications/MOTH.desktop
starts moth
echo 'ok    the .deb package installs and starts'
sudo apt-get remove -y moth > /dev/null
! command -v moth
echo 'ok    and is removed'

chmod +x "$folder"/*.AppImage
APPIMAGE_EXTRACT_AND_RUN=1 starts "$(realpath "$folder"/*.AppImage)"
echo 'ok    the AppImage starts'
