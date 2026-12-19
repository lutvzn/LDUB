#!/bin/sh
# Run Orca itself against each text-check app and keep what it would say.
# usage: tools/orca-check.sh OUTDIR  (mutes the default speaker while Orca runs)
set -u
cd "$(dirname "$0")/.."
out=${1:?usage: tools/orca-check.sh OUTDIR}; mkdir -p "$out"
bin=target/release
muted=$(wpctl get-volume @DEFAULT_AUDIO_SINK@ | grep -c MUTED)
was=$(busctl --user get-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled | cut -d' ' -f2)
restore() {
    [ -n "${orca:-}" ] && kill $orca 2>/dev/null
    [ "$muted" = 0 ] && wpctl set-mute @DEFAULT_AUDIO_SINK@ 0
    busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b $was
}
trap restore EXIT
wpctl set-mute @DEFAULT_AUDIO_SINK@ 1
for a in ${APPS:-gtk4 qt6 rune}; do
    orca --replace --debug-file="$out/orca-$a.debug" > /dev/null 2>&1 & orca=$!
    sleep 6
    $bin/textcheck-$a > "$out/orca-$a-app.log" 2>&1 & p=$!
    sleep 3; $bin/ldub-runner place $p > /dev/null; sleep 2
    # Rune doesn't focus its field on open; give it the same start as the others.
    [ "$a" = rune ] && { wtype -k Tab; sleep 1.5; }
    wtype "Hi"; sleep 1.5
    wtype -k Tab; sleep 1.5      # check box
    wtype -k space; sleep 1.5    # toggle it
    wtype -k Tab; sleep 1.5      # slider
    wtype -k Right; sleep 1.5    # move it
    wtype -k Tab; sleep 1.5      # the list, where it takes focus
    wtype -k Down; sleep 1.5
    kill $p; wait $p 2>/dev/null
    kill $orca; wait $orca 2>/dev/null; orca=
    sleep 1
    grep -aE 'SPEECH OUTPUT' "$out/orca-$a.debug" > "$out/orca-$a-speech.txt"
done
