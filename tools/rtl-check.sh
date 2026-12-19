#!/bin/sh
# Right-to-left text in each text-check app: commit Arabic, Hebrew and digits through the
# test input method, read it back over AT-SPI and screenshot it; then open the app in an
# Arabic locale to see whether its layout mirrors.
# usage: tools/rtl-check.sh OUTDIR
set -u
cd "$(dirname "$0")/.."
out=${1:?usage: tools/rtl-check.sh OUTDIR}; mkdir -p "$out"
bin=target/release
export QT_FORCE_STDERR_LOGGING=1
was=$(busctl --user get-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled | cut -d' ' -f2)
busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b true
trap 'busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b $was' EXIT
txt='مرحبا 123 שלום'
focus() {
    /usr/bin/python3 -I tools/a11y_probe.py $1 | jq -e 'any(.nodes[]; (.role == "text" or .role == "entry") and (.states | index("focused")))' > /dev/null || { wtype -k Tab; sleep 0.5; }
}
for a in gtk4 qt6 rune; do
    $bin/textcheck-$a > "$out/rtl-$a.log" 2>&1 & p=$!
    sleep 3; $bin/ldub-runner place $p > /dev/null; sleep 0.5; focus $p
    $bin/ldub-runner ime "$txt" "$txt" 0.5 > /dev/null 2>&1
    sleep 0.7; $bin/ldub-runner grab $p "$out/rtl-$a-text.png"
    /usr/bin/python3 -I tools/a11y_probe.py $p | jq -c '[.nodes[] | select(.role == "text" or .role == "entry") | .text]' > "$out/rtl-$a-text.json"
    kill $p; wait $p 2>/dev/null
    LANG=ar_EG.UTF-8 LC_ALL=ar_EG.UTF-8 $bin/textcheck-$a > /dev/null 2>&1 & p=$!
    sleep 3; $bin/ldub-runner place $p > /dev/null; sleep 0.7
    $bin/ldub-runner grab $p "$out/rtl-$a-locale.png"
    kill $p; wait $p 2>/dev/null
done
