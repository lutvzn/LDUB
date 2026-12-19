# Accessibility and input methods, round two

Laptop, Hyprland, 19 December 2026. Follows [round one](../a11y-ime-laptop-hyprland/README.md),
which used a minimal input method and an AT-SPI probe. This round uses the real tools:
Orca 51.2, IBus 1.5.35 with Anthy, fcitx5 5.1.25 with Anthy (from a container), and adds
lists and right-to-left text. The apps are the `tools/textcheck` apps, now with a
three-item list.

| Check | GTK | Qt | Rune |
|---|---|---|---|
| List exposed as a list with its items | yes, ListBox does it by itself | yes, with `Accessible.role: Accessible.List` | yes, with `role("list")` and `role("listitem")` |
| List reachable by keyboard | yes | yes, with `activeFocusOnTab` | yes, with `focus_group()` and focusable items |
| Orca reads the field, check box (and its toggle), slider (and its new value) | yes | yes | yes |
| Orca reads the list: "Fruit, List with 3 items, Apple", then "Banana" on Down | yes | yes | yes (adds "not selected") |
| fcitx5 + Anthy: "nihongo", Space, Enter gives 日本語, with underlined preedit | yes | yes | yes |
| IBus + Anthy: the same | yes | yes | no: Rune got the raw keys ("nihongo") |
| Arabic, Hebrew and digits typed in: read back unchanged over AT-SPI | yes | yes | yes |
| ...drawn in the right order, Arabic joined | yes | yes | yes |
| ...Hebrew drawn with normal letter spacing | yes | yes | no: letters evenly spaced, the word gap nearly disappears |
| Layout mirrors in an Arabic locale | yes, by itself | no | no |
| Layout mirrors when the app asks | n/a | yes: `LayoutMirroring` in QML plus `-reverse` | yes: `.dir(Direction::Rtl)` on the root |

Notes

- **What the app has to do.** GTK gives lists, keyboard access and mirroring by default. Qt and
  Rune need one or two lines each; rune-kit has no list control, so the roles and focus group
  are set by hand.
- **IBus and Rune.** Rune takes input methods only through the compositor (text-input-v3 on
  Wayland, XIM on X11). Fedora's IBus has no Wayland input-method component, so on Hyprland it
  reaches only apps with an IBus module (GTK, Qt). On GNOME, where IBus is built into the
  compositor, Rune would get it the same way it gets fcitx5 here; not tested.
- **Qt and the locale.** Qt takes its layout direction from its translations; this app loads
  none, so an Arabic locale alone leaves it left to right.
- **Orca's key echo.** Orca spoke typed keys only for Qt; on Hyprland it can't watch the
  keyboard itself. GTK and Rune still read every focus and value change.
- **Speakers** were muted while Orca ran and restored afterwards; the accessibility bus
  setting was restored to off.

Files: `*-list.json` (AT-SPI trees), `orca-*-speech.txt` (what Orca said; its full debug logs
are not committed, as they record other apps on the bus), `ibus-*` and `fcitx5-*` (logs and
preedit, conversion and commit screenshots), `rtl-*` (text read back, screenshots, locale and
mirroring screenshots, `rtl-rune-hebrew.png` for the spacing problem).

Scripts: `tools/orca-check.sh`, `tools/ibus-check.sh`, `tools/fcitx5-check.sh` (image:
`localhost/ldub-fcitx5`, the build image plus `fcitx5 fcitx5-anthy dbus-daemon`),
`tools/rtl-check.sh`. Mirroring with `-reverse` and Rune's Hebrew-only screenshot were run by
hand.
