# LDUB — lutvzn's definitive UI benchmark

The same small desktop app built three times, as GTK 4 (gtk4-rs), Qt 6 Quick
(CXX-Qt) and Anomaly Rune. A runner measures memory, CPU, GPU and presented
frames for two pages: an empty **Baseline** and a busy **Dashboard**. [PLAN.md](PLAN.md) is the specification and
[AGENTS.md](AGENTS.md) holds the implementation rules.

## Layout

| Path | What |
| --- | --- |
| `crates/workload` | Shared page IDs, dimensions, keyframes, action schedules, checkpoint expectations and `verify()`, event recording, CLI arguments |
| `crates/runner` | `ldub-runner`: launches apps, places windows through niri IPC, samples `/proc`, writes JSONL and CSV |
| `apps/gtk4` | `ldub-gtk4`: GTK widgets, list models, frame clock, `GdkFrameTimings` presentation times |
| `apps/qt6` | `ldub-qt6`: QML with Quick Controls (Fusion), declarative animations; Rust singleton via CXX-Qt; `wp_presentation` feedback on Qt's Wayland surface |
| `apps/rune` | `ldub-rune`: Rune + rune-kit at `d8d023646447a5d64c9ee0eac125885314c74e19` (dev), `on_frame_presented` |
| `assets/` | 12 original SVGs, PNGs rasterized from them (`tools/make-assets.sh`), `SHA256SUMS` |

## Prerequisites

- Linux, Wayland session on **niri**, **Hyprland** (0.57, Lua dispatch) or **labwc**. The runner places windows with
  `niri msg` or `hyprctl`; labwc needs `wlr-randr`, and its runs check focus and visibility but not window size.
  `grim` for screenshots.
- Runtime libraries: GTK 4.24, Qt 6.11 (qtbase, qtdeclarative, qtsvg, qtwayland), Vulkan/GL drivers.
- Building: `podman`. Builds run in `tools/Containerfile` (Fedora 45: Rust 1.100, lld, GTK 4.24 and Qt 6.11.2 devel
  pinned to the host's runtime versions). The repo is mounted at the same path, and the binaries run on the host.
  Building natively also works if those dev packages, `cargo` and `lld` are installed: `cargo build --release --locked`.

## Run the suite

```sh
tools/build.sh                                                   # locked release build + tests + target/release/BUILDINFO
target/release/ldub-runner suite --gpu intel --out results/v2-intel   # 18 runs, about 8 minutes
```

Leave the machine alone while it runs: each run focuses a floating 960 × 640 window and checks that it is still
focused, sized and visible at the end. A run interrupted that way is marked invalid and retried (up to 3 attempts).
Re-running the same command resumes an interrupted suite.

### GPU modes

`--gpu MODE` (on `suite`, `run`, `probe` and `shots`) picks the device the apps render on through each toolkit's
standard switches. Every app keeps its usual renderer (GTK Vulkan, Qt Quick OpenGL, Rune wgpu Vulkan); only the
device changes. Each mode exposes only that device's Vulkan and EGL drivers. A mapped NVIDIA driver adds 40–70 MiB of
PSS to a process whether or not it renders with it: in `default` mode GTK (Vulkan loader) and Qt (glvnd EGL) map it
and Rune does not, which skews memory. The compositor always composites
on the Intel GPU that drives the panel.

| Mode | Environment given to the app | Checked per run |
| --- | --- | --- |
| `default` | none (each toolkit's own choice; the Intel GPU on this laptop) | nothing extra |
| `intel` | `VK_DRIVER_FILES`=Intel ICD, `__EGL_VENDOR_LIBRARY_FILENAMES`=Mesa, `WGPU_ADAPTER_NAME=Intel` | DRM client on the Intel GPU, no NVIDIA context |
| `amd` | `VK_DRIVER_FILES`=RADV ICD, Mesa EGL, `WGPU_ADAPTER_NAME=AMD` | DRM client on the AMD GPU, no NVIDIA context |
| `nvidia` | PRIME offload (`__NV_PRIME_RENDER_OFFLOAD=1`, `__GLX_VENDOR_LIBRARY_NAME=nvidia`), `VK_DRIVER_FILES`=NVIDIA ICD, EGL vendor NVIDIA, `WGPU_ADAPTER_NAME=NVIDIA` | listed by `nvidia-smi pmon` during warmup |
| `cpu` | only Mesa software drivers: `VK_DRIVER_FILES`=lavapipe, `LIBGL_ALWAYS_SOFTWARE=1`, `WGPU_ADAPTER_NAME=llvmpipe`, `RUNE_CPU_FIRST=off` | no DRM client, no NVIDIA context |

```sh
for m in intel nvidia cpu; do target/release/ldub-runner suite --gpu $m --out results/v2-$m; done   # ~25 min
```

Notes:
- GTK 4.24 takes the first Vulkan device; the NVIDIA optimus layer alone left GTK on the Intel GPU.
- NVIDIA's render nodes expose no fdinfo engine counters. In `nvidia` mode the runner runs `nvidia-smi pmon -s u` for
  the measurement window and reports `gpu_sm_pct[nvidia …]`: the mean of whole-percent SM samples once a second. It is
  a different counter from the i915 busy time and is not directly comparable with it.
- In `nvidia` mode frames are rendered on the RTX 4060 and copied to the Intel GPU for display (PRIME).
- `cpu` mode uses Mesa's lavapipe/llvmpipe rather than GTK's cairo or Qt's software renderer, so the renderer stays
  the same. Rune's CPU painter can't be measured at the pinned revision: it sends no Wayland presentation feedback,
  so Rune never reports a presented frame. `RUNE_CPU_FIRST=off` keeps Rune on wgpu, where it would otherwise idle on
  that painter when only software adapters exist.
- Every run records AC power at start and end, and a run on battery is invalid.

Other commands:

```sh
ldub-runner run --app qt6 --page dashboard       # one run, metrics printed
ldub-runner probe                                # both pages once per app,   , short windows
ldub-runner shots --out results/shots            # screenshots at the fixed checkpoints (not timed)
ldub-runner summarize results/v2-intel/raw.jsonl    # regenerate summary.csv and runs.csv from raw data
ldub-runner meta                                 # machine/build metadata
```

Each app also runs interactively (`target/release/ldub-gtk4`, etc.) with a page selector in the header.

## Output

All published result sets and their differences are indexed in [docs/RESULTS.md](docs/RESULTS.md).

- `raw.jsonl`: one `meta` record (revision, build info, toolkit packages, CPU, GPUs, drivers, OS, compositor and
  outputs, power settings, renderer environment, protocol, asset hashes, workload differences). Then for every run:
  `run_start`, the 250 ms `sample`s (`/proc/<pid>/stat` ticks, `smaps_rollup` RSS/PSS, deduplicated DRM clients) and
  the app's buffered `event`s (`present` and `discard` with presentation timestamps, `check`, `ready`, `note`), then
  `run_end` (window state at start and end, exit code, status, reasons, runner CPU per sample).
- `summary.csv`: framework × page × metric, with median, min, max, valid-run count, total and software-rendered runs, a note
  for unsupported or partly unavailable metrics, and the documented workload difference.
- `runs.csv`: every run with its status and the reasons a run is invalid.
- `runs/<id>/`: each run's events file and app stderr.

## Measurement details

- **Readiness.** Each app prints `LDUB-READY {json}` after the first *presented* frame that follows the page mount once
  all its images are loaded. The runner then floats, sizes and focuses the window, waits 5 s and samples for 15 s on
  absolute CLOCK_MONOTONIC deadlines. Apps quit by themselves after the window (`--quit-after`) and only then write
  their events, so nothing is written to disk during measurement.
- **Frames.** All three apps report Wayland presentation times (CLOCK_MONOTONIC): GTK through `GdkFrameTimings`,
  Qt through its own `wp_presentation` feedback requested in `QQuickWindow::afterRendering` before each swap, and Rune
  through `FramePresented`. Discarded updates are counted separately and excluded. Static pages report redraws per
  second; intervals are reported only for the continuously moving Dashboard.
- **Protocol.** 5 s warm-up, 15 s measured, 3 repetitions: shortened on request from PLAN.md's 15 s / 30 s / 5.
  `suite --warmup 15 --measure 30 --repeats 5` restores it. The values used are recorded in every `run_start`.
- **Time to open.** `open_first_frame_ms`: from just before the runner spawns the app to the app's first presented
  frame (presentation timestamp, same CLOCK_MONOTONIC). `open_ready_ms`: to READY, the first presented frame with the
  page's assets loaded. Warm start: the files are in the page cache after the first run. Waking a runtime-suspended
  NVIDIA GPU adds about 0.7 s to any app that loads its driver, so this is only meaningful with the GPU modes below.
- **GPU.** `drm-engine-*` busy ns (or `drm-cycles-*` / `drm-total-cycles-*`) from the app's own fdinfo, deduplicated by
  (`drm-pdev`, `drm-client-id`) and divided by elapsed time and `drm-engine-capacity-*`. A driver without counters
  yields `null` with the reason.
- **Validity.** A run is excluded when it misses assets, a checkpoint fails `ldub_workload::verify`, fewer checkpoints
  than expected fall in the window, the window is hidden, unfocused or resized, the app exits early, it ran on
  battery or on another device than its GPU mode asked for. Outside `cpu` mode, runs with neither a DRM client nor an
  NVIDIA context are marked `software` and kept apart.

## The Dashboard (workload version 2)

Left column: the controls (scripted sweep, toggles, menu, reset) over two progress bars and a spinner. Right column:
a 1,000-row scrolling list, 280 numbers that all change on every frame, and 32 artwork tiles (12 PNG and 12 SVG
artworks) fading, sliding, scaling and rotating. It replaces version 1's six feature pages, so that the frame budget
is tight enough for toolkit speed to show. Version 1's results are not comparable and are not published;
this runner refuses to re-summarize them. The published results are in `results/v2-{intel,nvidia,cpu}`.

## Workload differences

These are recorded in `raw.jsonl` and shown in `summary.csv`:

- **Images:** GTK draws the SVG tiles as vectors through `GtkSvg` and scales 128 px PNG textures while drawing;
  Qt (`sourceSize`) and Rune (`svg`, `load_scaled`) rasterize at display size when loading.
- **Tile checkpoints:** Qt Animators run on the render thread and Rune sequences run in its compositor, so tile values
  cannot be read back. Those checks record `unobservable`; verify them with `ldub-runner shots`.
- **Styling:** native per toolkit. Qt imports `QtQuick.Controls.Fusion` at compile time, or a KDE platform theme
  would switch it to Breeze.
- **Qt timing:** Qt sets `QSG_USE_SIMPLE_ANIMATION_DRIVER=1`, so animations advance by elapsed time like the other
  apps'; the default fixed step per frame fell behind the script under load. The list's first leg is also shortened
  by however late the period started.
- **Rune startup:** Rune starts CPU-rendered and moves to the GPU later. That happens before READY.

## Interaction check (PLAN.md step 3)

This check was made on version 1's pages; the Dashboard reuses those widgets but was not checked again by hand.
Interactive mode (no `--page`) leaves the controls and the list to the user (`Args::automated`); the rest keeps animating. Keyboard and pointer were checked with real input in
each app: `wtype` drives the virtual keyboard and `ldub-runner pointer` the wlr virtual pointer, with screenshots via
`ldub-runner grab`.

| Check | GTK 4 | Qt 6 | Rune |
| --- | --- | --- | --- |
| Tab to page selector, Space opens it, arrows + Return switch page | ✓ | ✓ | ✓ |
| Pointer opens page selector and picks a page | ✓ | ✓ | ✓ |
| Slider: arrow keys / pointer drag | ✓ / ✓ | ✓ / ✓ | ✓ / ✓ |
| Switch, checkbox: Space / click | ✓ / ✓ | ✓ / ✓ | ✓ / ✓ |
| Dropdown: Space, arrows, Return / click open + click option | ✓ / ✓ | ✓ / ✓ | ✓ / ✓ |
| Reset button: keyboard / click restores defaults | ✓ / ✓ | ✓ / ✓ | ✓ / ✓ |
| List: Tab focus + PageDown/End / mouse wheel | ✓ / ✓ | ✓ / ✓ | ✓ / ✓ |
| Visible keyboard focus indicator | ✓ | ✓ | ✓ |

Fixes found by this check: GTK's Reset did nothing interactively (its page state was kept alive only by the
script). Qt's ListView had no keyboard scrolling, so it now takes Tab focus and handles Up/Down/PageUp/PageDown/Home/End,
with a focus frame. Screen readers were not tested; widgets carry accessible names/labels.

```sh
target/release/ldub-qt6 & ldub-runner place $!            # interactive app, placed like a timed run
ldub-runner pointer <pid> click 146 297                    # window-local logical px
wtype -k Tab -k space                                      # keyboard
ldub-runner grab <pid> shot.png
```

## Scope

First image decode is not measured separately. PLAN.md's original seven-page workload is version 1.

## License

[MIT](LICENSE). The toolkits and crates it builds against have their own licenses.
