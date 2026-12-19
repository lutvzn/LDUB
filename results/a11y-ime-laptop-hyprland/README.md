# Screen-reader and input-method checks

Laptop, Hyprland, 2026-12-19. Produced by `tools/a11y-ime-check.sh`; the test apps are in
`tools/textcheck` and the input method is `ldub-runner ime`.

| Check | GTK 4 | Qt 6 | Rune |
|---|---|---|---|
| Input method: preedit "にほんご" shown underlined | yes | yes | yes |
| Input method: committed "日本語" lands in the field | yes | yes | yes |
| Screen reader reads the field's name and text | yes | yes | yes |
| Screen reader moves the slider (AT-SPI Value) | yes | yes | yes |
| Screen reader toggles the check box (AT-SPI Action) | no action offered | yes | yes |
| Keyboard: Tab to the check box, Space toggles it | yes | yes | yes |
| Dashboard controls exposed with names (sliders, switch, check box, dropdown, progress) | yes | yes | yes |
| Dashboard list exposed as a list with items | yes | no, rows appear as labels | no, rows appear as labels |

Notes
- Accessibility was switched on the way a running screen reader does it (`org.a11y.Status IsEnabled`),
  and switched back off afterwards. Orca itself was not run; the checks read the same AT-SPI tree it reads.
- Rune's field does not take focus on open, so the script focuses it with Tab (`rune-focus.log`).
  GTK and Qt focus it themselves.
- The input method is a minimal `zwp_input_method_v2` client, not fcitx5 or IBus. It sends the
  requests those send on wlroots compositors: a preedit, then a commit.
- One compositor and one machine. Other compositors may differ, notably those without
  `zwp_input_method_manager_v2`.

Files: `*-ime.log` (input method steps), `*-field.log` and `*-keyboard.log` (what each app saw),
`*-field.json` and `*-dashboard.json` (AT-SPI trees and operations), `*-preedit.png` and `*-committed.png`.
