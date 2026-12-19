# LDUB results index

Generated from `results/*/summary.csv` and `runs.csv`. Dashboard page only; medians of valid runs.
Each cell lists GTK / Qt / Rune. `n` is valid runs per app (out of 3 per GPU mode, Qt sometimes more attempts).

## Laptop, niri (v2 suite)

### intel

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 163.1 | 165.0 | 163.3 |
| CPU, % of one core | 55.3 | 85.5 | 70.1 |
| Memory, MiB (PSS) | 50.8 | 117.8 | 64.5 |
| Time to first frame, ms | 165.1 | 225.9 | 89.5 |
| Valid runs | 3 | 3 | 3 |

### nvidia

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 140.9 | 162.5 | 135.5 |
| CPU, % of one core | 52.5 | 50.3 | 59.2 |
| Memory, MiB (PSS) | 123.1 | 148.4 | 133.3 |
| Time to first frame, ms | 348.9 | 266.7 | 286.2 |
| Valid runs | 3 | 3 | 3 |

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 113.3 | 164.9 | 118.5 |
| CPU, % of one core | 201.4 | 278.5 | 262.2 |
| Memory, MiB (PSS) | 279.4 | 198.4 | 164.7 |
| Time to first frame, ms | 588.4 | 256.9 | 264.8 |
| Valid runs | 3 | 3 | 3 |


## Laptop, labwc

### intel

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 164.2 | 165.0 | 164.7 |
| CPU, % of one core | 53.9 | 85.4 | 69.1 |
| Memory, MiB (PSS) | 50.2 | 93.7 | 64.0 |
| Time to first frame, ms | 156.9 | 199.6 | 99.4 |
| Valid runs | 3 | 3 | 3 |

### nvidia

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 163.9 | 164.6 | 164.3 |
| CPU, % of one core | 53.7 | 49.1 | 67.8 |
| Memory, MiB (PSS) | 105.4 | 120.0 | 115.2 |
| Time to first frame, ms | 335.1 | 239.1 | 357.2 |
| Valid runs | 3 | 3 | 3 |

Invalid attempts (excluded): gtk4 1.

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 122.7 | 165.0 | 122.1 |
| CPU, % of one core | 209.6 | 268.3 | 264.7 |
| Memory, MiB (PSS) | 299.0 | 166.9 | 134.6 |
| Time to first frame, ms | 577.4 | 230.4 | 284.4 |
| Valid runs | 3 | 3 | 3 |


## Laptop, Hyprland

### intel

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 157.9 | 165.0 | 162.1 |
| CPU, % of one core | 54.4 | 87.2 | 71.7 |
| Memory, MiB (PSS) | 49.5 | 92.7 | 64.3 |
| Time to first frame, ms | 157.5 | 225.4 | 98.6 |
| Valid runs | 3 | 3 | 3 |

Invalid attempts (excluded): qt6 1.

### nvidia

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 127.7 | 161.9 | 99.4 |
| CPU, % of one core | 53.9 | 51.8 | 56.3 |
| Memory, MiB (PSS) | 102.4 | 120.1 | 112.3 |
| Time to first frame, ms | 332.9 | 273.6 | 287.6 |
| Valid runs | 3 | 3 | 3 |

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 111.3 | 165.0 | 117.1 |
| CPU, % of one core | 200.1 | 273.3 | 258.1 |
| Memory, MiB (PSS) | 292.7 | 167.6 | 131.4 |
| Time to first frame, ms | 593.0 | 244.2 | 173.7 |
| Valid runs | 3 | 3 | 3 |


## oak (2560x1440), niri at 60 Hz

### intel

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 59.9 | – | 59.9 |
| CPU, % of one core | 51.6 | – | 54.8 |
| Memory, MiB (PSS) | 39.8 | – | 60.8 |
| Time to first frame, ms | 234.9 | – | 136.6 |
| Valid runs | 3 | 0 | 3 |

Invalid attempts (excluded): qt6 9.

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 55.1 | 59.8 | 59.2 |
| CPU, % of one core | 111.3 | 161.0 | 152.1 |
| Memory, MiB (PSS) | 262.9 | 173.2 | 131.9 |
| Time to first frame, ms | 1263.2 | 342.4 | 249.1 |
| Valid runs | 3 | 3 | 3 |


## oak, niri at 165 Hz

### intel

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 92.5 | 164.9 | 83.2 |
| CPU, % of one core | 81.3 | 105.4 | 75.6 |
| Memory, MiB (PSS) | 41.0 | 91.4 | 61.1 |
| Time to first frame, ms | 225.7 | 288.3 | 125.2 |
| Valid runs | 3 | 1 | 3 |

Invalid attempts (excluded): qt6 6.

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 55.2 | 92.3 | 60.1 |
| CPU, % of one core | 113.9 | 228.8 | 156.1 |
| Memory, MiB (PSS) | 268.2 | 174.7 | 131.7 |
| Time to first frame, ms | 1303.8 | 349.4 | 248.1 |
| Valid runs | 3 | 3 | 3 |


## oak, labwc at 165 Hz

### intel

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 112.1 | 165.0 | 108.8 |
| CPU, % of one core | 94.6 | 108.6 | 94.9 |
| Memory, MiB (PSS) | 41.8 | 88.8 | 61.2 |
| Time to first frame, ms | 212.1 | 275.0 | 99.9 |
| Valid runs | 3 | 1 | 3 |

Invalid attempts (excluded): qt6 7.

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 58.7 | 99.1 | 62.9 |
| CPU, % of one core | 118.0 | 232.8 | 159.8 |
| Memory, MiB (PSS) | 269.7 | 158.1 | 129.6 |
| Time to first frame, ms | 1250.8 | 320.5 | 233.6 |
| Valid runs | 3 | 3 | 3 |


## oak, Hyprland at 165 Hz

### intel

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 90.6 | 164.5 | 83.9 |
| CPU, % of one core | 80.6 | 96.6 | 74.9 |
| Memory, MiB (PSS) | 44.6 | 85.5 | 61.2 |
| Time to first frame, ms | 220.4 | 282.1 | 144.6 |
| Valid runs | 3 | 2 | 3 |

Invalid attempts (excluded): qt6 6.

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 55.1 | 98.2 | 60.5 |
| CPU, % of one core | 114.2 | 230.7 | 156.2 |
| Memory, MiB (PSS) | 269.7 | 158.9 | 128.8 |
| Time to first frame, ms | 1281.1 | 332.7 | 242.4 |
| Valid runs | 3 | 3 | 3 |

Invalid attempts (excluded): qt6 1.


## ally (1920x1080, 120 Hz), niri

### amd

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 119.8 | 120.0 | 120.0 |
| CPU, % of one core | 44.7 | 52.9 | 56.9 |
| Memory, MiB (PSS) | 51.8 | 102.3 | 69.3 |
| Time to first frame, ms | 126.9 | 156.7 | 83.5 |
| Valid runs | 3 | 3 | 3 |

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 110.8 | 120.0 | 113.7 |
| CPU, % of one core | 185.5 | 249.3 | 283.1 |
| Memory, MiB (PSS) | 282.3 | 161.2 | 130.4 |
| Time to first frame, ms | 497.6 | 184.8 | 134.4 |
| Valid runs | 3 | 3 | 3 |


## ally, labwc

### amd

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 119.7 | 120.0 | 120.0 |
| CPU, % of one core | 49.5 | 55.4 | 54.3 |
| Memory, MiB (PSS) | 49.5 | 99.5 | 67.4 |
| Time to first frame, ms | 121.5 | 157.4 | 67.5 |
| Valid runs | 3 | 3 | 3 |

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 114.1 | 120.0 | 116.2 |
| CPU, % of one core | 188.9 | 240.3 | 286.3 |
| Memory, MiB (PSS) | 275.8 | 158.6 | 128.1 |
| Time to first frame, ms | 489.2 | 177.1 | 131.7 |
| Valid runs | 3 | 3 | 3 |


## ally, Hyprland

### amd

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 117.1 | 120.0 | 120.0 |
| CPU, % of one core | 47.1 | 54.9 | 57.3 |
| Memory, MiB (PSS) | 52.2 | 97.0 | 66.7 |
| Time to first frame, ms | 127.8 | 155.9 | 80.7 |
| Valid runs | 3 | 3 | 3 |

### cpu

| Metric | GTK | Qt | Rune |
|---|---|---|---|
| Frames per second | 108.0 | 120.0 | 112.7 |
| CPU, % of one core | 180.8 | 244.5 | 282.1 |
| Memory, MiB (PSS) | 281.2 | 168.3 | 126.6 |
| Time to first frame, ms | 496.5 | 194.7 | 143.5 |
| Valid runs | 3 | 3 | 3 |


## Reading these results

- Medians are over valid runs only; a row with fewer valid runs is less reliable.
- Qt on oak's Intel GPU failed its timing check in most attempts, so its Intel figures are from very few runs.
- Results from different machines or refresh rates should not be compared directly.
- The Qt scheduler fix differs between result sets; see below.

## Build differences between result sets

- `results/v2-*`: laptop, niri, before any Qt scheduler fix.
- `results/labwc-{intel,nvidia,cpu}`, `results/hyprland-{intel,nvidia,cpu}`: laptop, run with an uncommitted fix in `ScrollingPage.qml` (second timer entry at period-0.25 s). That fix is not in the committed tree.
- `results/*-oak*`, `results/*-ally*`: run with the `Schedule.qml` fix (timer interval capped at 250 ms). This fix is committed.
- The laptop's labwc and Hyprland sets were not rerun with the committed `Schedule.qml` fix.


## Screen readers and input methods

See [results/a11y-ime-laptop-hyprland/README.md](../results/a11y-ime-laptop-hyprland/README.md): all three accept a Japanese input method and expose their controls to screen readers; GTK offers no AT-SPI action on its check box, and only GTK exposes the list as a list.

Round two, with Orca, IBus, fcitx5, lists and right-to-left text: see [results/a11y-ime-2-laptop-hyprland/README.md](../results/a11y-ime-2-laptop-hyprland/README.md). Lists and Orca work in all three; fcitx5 works in all three, IBus not in Rune on Hyprland; Rune spaces Hebrew letters wrongly; only GTK mirrors its layout from the locale by itself.
