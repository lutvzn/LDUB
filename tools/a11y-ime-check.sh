#!/bin/sh
# Screen-reader and input-method checks for all three toolkits. Needs a Wayland session
# whose compositor offers zwp_input_method_manager_v2, and the AT-SPI bus.
# usage: tools/a11y-ime-check.sh OUTDIR (uses the system Python for its AT-SPI bindings, plus jq and wtype)
set -u
cd "$(dirname "$0")/.."
out=${1:?usage: tools/a11y-ime-check.sh OUTDIR}; mkdir -p "$out"
bin=target/release
# Qt logs to the journal when stderr is not a terminal; the checks read its log.
export QT_FORCE_STDERR_LOGGING=1
was=$(busctl --user get-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled | cut -d' ' -f2)
# What a running screen reader does: tell apps that assistive technology is listening.
busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b true
trap 'busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b $was' EXIT
for a in gtk4 qt6 rune; do
    # A labelled text field: type Japanese through the test input method, then read it back.
    $bin/textcheck-$a > "$out/$a-field.log" 2>&1 & p=$!
    sleep 3; $bin/ldub-runner place $p > /dev/null; sleep 0.5
    # GTK and Qt focus the field themselves; otherwise focus it from the keyboard.
    if ! /usr/bin/python3 -I tools/a11y_probe.py $p | jq -e 'any(.nodes[]; (.role == "text" or .role == "entry") and (.states | index("focused")))' > /dev/null; then
        wtype -k Tab; echo "field focused with Tab" > "$out/$a-focus.log"; sleep 0.5
    fi
    $bin/ldub-runner ime にほんご 日本語 2 > "$out/$a-ime.log" 2>&1 & i=$!
    sleep 1; $bin/ldub-runner grab $p "$out/$a-preedit.png"
    wait $i; sleep 0.5
    $bin/ldub-runner grab $p "$out/$a-committed.png"
    # Then operate its check box and slider through AT-SPI alone; the app logs what it saw.
    /usr/bin/python3 -I tools/a11y_probe.py $p --operate > "$out/$a-field.json"
    kill $p; wait $p 2>/dev/null
    # Keyboard: from the text field, Tab to the check box and press Space.
    $bin/textcheck-$a > "$out/$a-keyboard.log" 2>&1 & p=$!
    sleep 3; $bin/ldub-runner place $p > /dev/null; sleep 0.5
    if ! /usr/bin/python3 -I tools/a11y_probe.py $p | jq -e 'any(.nodes[]; (.role == "text" or .role == "entry") and (.states | index("focused")))' > /dev/null; then
        wtype -k Tab; echo "field focused with Tab" > "$out/$a-focus.log"; sleep 0.5
    fi
    wtype -k Tab; sleep 0.3; wtype -k space; sleep 0.5
    kill $p; wait $p 2>/dev/null
    # The benchmark's Dashboard, script running: what a screen reader can see of it.
    $bin/ldub-$a --page dashboard > /dev/null 2>&1 & p=$!
    sleep 5; $bin/ldub-runner place $p > /dev/null; sleep 1
    /usr/bin/python3 -I tools/a11y_probe.py $p > "$out/$a-dashboard.json"
    kill $p; wait $p 2>/dev/null
done
