"""Read an app's accessibility tree over AT-SPI, as a screen reader sees it.

usage: python3 -I tools/a11y_probe.py PID [--operate]

Prints JSON: every node's role, name, states, value and text. With --operate it also
toggles the first check box and moves the first slider through AT-SPI, then reports
whether the app reflected each change.
"""
import json, sys, time, warnings
warnings.simplefilter("ignore", DeprecationWarning)
import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi

STATES = ["focusable", "focused", "checked", "pressed", "sensitive", "editable", "selected", "showing"]


def find_app(pid, timeout=10):
    end = time.time() + timeout
    while time.time() < end:
        desk = Atspi.get_desktop(0)
        for i in range(desk.get_child_count()):
            app = desk.get_child_at_index(i)
            try:
                if app and app.get_process_id() == pid:
                    return app
            except Exception:
                pass
        time.sleep(0.5)
    return None


def node(acc):
    ss = acc.get_state_set()
    n = {"role": acc.get_role_name(), "name": acc.get_name() or "",
         "states": [s for s in STATES if ss.contains(getattr(Atspi.StateType, s.upper()))]}
    # Call through the interface classes: on Accessible, get_text and friends mean something else.
    if acc.get_value_iface():
        n["value"] = [Atspi.Value.get_minimum_value(acc), Atspi.Value.get_current_value(acc), Atspi.Value.get_maximum_value(acc)]
    if acc.get_text_iface():
        n["text"] = Atspi.Text.get_text(acc, 0, Atspi.Text.get_character_count(acc))
    if acc.get_action_iface():
        n["actions"] = [Atspi.Action.get_action_name(acc, i) for i in range(Atspi.Action.get_n_actions(acc))]
    return n


def walk(acc, out, depth=0, limit=4000):
    if acc is None or len(out) >= limit or depth > 60:
        return
    try:
        n = node(acc)
    except Exception as e:
        out.append({"error": str(e)})
        return
    n["depth"] = depth
    n["_acc"] = acc
    out.append(n)
    for i in range(acc.get_child_count()):
        try:
            walk(acc.get_child_at_index(i), out, depth + 1, limit)
        except Exception as e:
            out.append({"error": str(e)})


def first(nodes, *roles):
    return next((n for n in nodes if n.get("role") in roles), None)


def main():
    pid = int(sys.argv[1])
    app = find_app(pid)
    if app is None:
        print(json.dumps({"pid": pid, "found": False}))
        return
    nodes = []
    walk(app, nodes)
    result = {"pid": pid, "found": True, "app": app.get_name(), "count": len(nodes)}
    if "--operate" in sys.argv:
        ops = {}
        box = first(nodes, "check box")
        if box:
            before = "checked" in box["states"]
            acts = box.get("actions", [])
            ok = Atspi.Action.do_action(box["_acc"], 0) if acts else False
            time.sleep(0.5)
            after = "checked" in node(box["_acc"])["states"]
            ops["check box"] = {"name": box["name"], "action": acts[:1], "did_action": bool(ok), "before": before, "after": after}
        slider = first(nodes, "slider")
        if slider and "value" in slider:
            lo, cur, hi = slider["value"]
            target = lo + (hi - lo) * (0.25 if cur > (lo + hi) / 2 else 0.75)
            ok = Atspi.Value.set_current_value(slider["_acc"], target)
            time.sleep(0.5)
            ops["slider"] = {"name": slider["name"], "from": cur, "asked": target, "accepted": bool(ok),
                             "now": node(slider["_acc"]).get("value", [None, None])[1]}
        result["operate"] = ops
    for n in nodes:
        n.pop("_acc", None)
    result["nodes"] = nodes
    print(json.dumps(result, ensure_ascii=False))


main()
