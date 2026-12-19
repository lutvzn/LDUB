#!/bin/sh
# IBus with its Anthy Japanese engine: type romaji, convert with Space, commit with Enter.
# GTK and Qt use their IBus input-method modules; Rune only takes input methods through
# the compositor (text-input-v3), which this IBus can't serve on wlroots-style compositors.
# usage: tools/ibus-check.sh OUTDIR  (starts its own ibus-daemon and stops it afterwards)
set -u
cd "$(dirname "$0")/.."
out=${1:?usage: tools/ibus-check.sh OUTDIR}; mkdir -p "$out"
bin=target/release
export QT_FORCE_STDERR_LOGGING=1
pgrep -x ibus-daemon > /dev/null && { echo "ibus-daemon already running; not touching it" >&2; exit 1; }
ibus-daemon --daemonize --panel=disable 2> "$out/ibus-daemon.log"
trap 'ibus exit 2>/dev/null' EXIT
sleep 3; ibus engine anthy; sleep 1; echo "engine: $(ibus engine)" > "$out/ibus-engine.txt"
for a in gtk4 qt6 rune; do
    case $a in
        gtk4) env GTK_IM_MODULE=ibus $bin/textcheck-$a > "$out/ibus-$a.log" 2>&1 & p=$! ;;
        qt6) env QT_IM_MODULE=ibus $bin/textcheck-$a > "$out/ibus-$a.log" 2>&1 & p=$! ;;
        rune) $bin/textcheck-$a > "$out/ibus-$a.log" 2>&1 & p=$! ;;
    esac
    sleep 3; $bin/ldub-runner place $p > /dev/null; sleep 0.5
    [ $a = rune ] && { wtype -k Tab; sleep 0.5; }
    ibus engine anthy; sleep 0.5
    wtype nihongo; sleep 1; $bin/ldub-runner grab $p "$out/ibus-$a-preedit.png"
    wtype -k space; sleep 1; $bin/ldub-runner grab $p "$out/ibus-$a-convert.png"
    wtype -k Return; sleep 1; $bin/ldub-runner grab $p "$out/ibus-$a-committed.png"
    kill $p; wait $p 2>/dev/null
    echo "$a final text: $(grep -a '^text:\|text: ' "$out/ibus-$a.log" | tail -1)"
done
