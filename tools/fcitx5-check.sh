#!/bin/sh
# fcitx5 with its Anthy Japanese engine, run from a container (localhost/ldub-fcitx5: the
# build image plus fcitx5, fcitx5-anthy and dbus) as a Wayland input method. All three apps
# get it through the compositor (text-input-v3). Type romaji, convert with Space, commit with Enter.
# usage: tools/fcitx5-check.sh OUTDIR
set -u
cd "$(dirname "$0")/.."
out=${1:?usage: tools/fcitx5-check.sh OUTDIR}; mkdir -p "$out"
bin=target/release
export QT_FORCE_STDERR_LOGGING=1
cfg=$(mktemp -d); cp -r tools/fcitx5/config/. "$cfg/"
podman run -d --rm --name ldub-fcitx5 --userns=keep-id --security-opt label=disable \
    -v "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY:/tmp/rt/$WAYLAND_DISPLAY" -v "$cfg:/tmp/cfg" \
    -e XDG_RUNTIME_DIR=/tmp/rt -e WAYLAND_DISPLAY="$WAYLAND_DISPLAY" -e XDG_CONFIG_HOME=/tmp/cfg -e HOME=/tmp/cfg \
    localhost/ldub-fcitx5 dbus-run-session -- fcitx5 --verbose=*=4 > /dev/null
trap 'podman logs ldub-fcitx5 > "$out/fcitx5.log" 2>&1; podman stop -t 2 ldub-fcitx5 > /dev/null; rm -rf "$cfg"' EXIT
sleep 5
for a in gtk4 qt6 rune; do
    $bin/textcheck-$a > "$out/fcitx5-$a.log" 2>&1 & p=$!
    sleep 3; $bin/ldub-runner place $p > /dev/null; sleep 0.5
    [ $a = rune ] && { wtype -k Tab; sleep 0.5; }
    wtype nihongo; sleep 1; $bin/ldub-runner grab $p "$out/fcitx5-$a-preedit.png"
    wtype -k space; sleep 1; $bin/ldub-runner grab $p "$out/fcitx5-$a-convert.png"
    wtype -k Return; sleep 1; $bin/ldub-runner grab $p "$out/fcitx5-$a-committed.png"
    kill $p; wait $p 2>/dev/null
    echo "$a final text: $(grep -a 'text: ' "$out/fcitx5-$a.log" | tail -1)"
done
