# LDUB — lutvzn's definitive UI benchmark

Build the same small, interactive desktop app three times. For each page, show
how much memory, CPU and GPU the app uses and how smoothly it updates. Keep
results per workload so a fast animation cannot hide an expensive idle window.

## Design

Start with Linux on Wayland. Use a Cargo workspace with three independent
release binaries, one shared Rust workload crate and one Rust CLI runner.

| Binary | UI implementation |
| --- | --- |
| `ldub-gtk4` | GTK 4 via gtk4-rs, GTK widgets and the GDK frame clock |
| `ldub-qt6` | Qt 6 Quick Controls in QML, with Rust state and actions via [CXX-Qt](https://github.com/KDAB/cxx-qt) |
| `ldub-rune` | [Anomaly Rune](https://github.com/anomalyco/rune) and `rune-kit`, pinned to the same Git revision from `dev` |

Share page IDs, fixture files, dimensions, action schedules and expected states.
Each app owns its widgets, layout, rendering and animation. Allow native styling.
Interactive mode has a page selector; automated mode opens the requested page
directly with the same shell and mounts only that page.

## Workload (version 2)

Fewer, busier pages, so that runs are quick and toolkit speed matters.

| Page | Content and measured behavior |
| --- | --- |
| Baseline | Empty app shell at rest. Startup time, memory and fixed overhead. |
| Dashboard | All at once in two columns. Two labeled sliders, a switch, checkbox, button and eight-option dropdown, swept and operated by script; two progress bars moving in opposite directions and an indeterminate indicator; a 1,000-row list with icons scrolled down and back; 280 numbers that change every frame; 32 PNG and SVG artwork tiles that fade, slide, scale and rotate. |

Use a five-second repeating script. Specify keyframes, distances, easing, action
times and checkpoint values in the shared crate. Drive actions by elapsed time so
slower apps still attempt the same work. Exercise real controls and verify visible
changes, including the open dropdown.

## Run protocol

1. Build with locked dependencies and matching release settings. Record the
   revision, toolkit versions, renderer, CPU, GPU, driver, OS, compositor,
   power profile, display refresh rate, scale and workload version.
2. Use one unobscured 960 × 640 logical-pixel content area at 1× scale on the
   same fixed-refresh display. Keep animation settings consistent. Flag software
   rendering or renderer changes and separate those runs from hardware results.
3. Launch a fresh process per framework, page and repetition. Wait for a visible
   window and loaded assets. Warm up for 5 seconds, then measure for 15 seconds
   using monotonic timestamps. Keep active scripts running across the boundary.
4. Run three repetitions, rotating framework order. Preserve failed runs with
   reasons. Exclude runs with missing assets, incorrect actions or hidden windows.
5. Save raw timestamped samples and metadata as JSON Lines. Export a CSV by
   framework and page with the median and range across valid runs and the valid
   run count. Keep the raw data sufficient to regenerate every summary.

## Measurements

The runner samples the app process, including all its threads, every 250 ms.
Exclude the runner and compositor. Buffer frame events separately and flush
after measurement. Use `null` with a reason for unavailable metrics.

| Metric | Collection and reporting |
| --- | --- |
| Memory | Read `/proc/<pid>/smaps_rollup`. Report median and sampled peak RSS and PSS in MiB. PSS apportions shared pages across processes. |
| CPU | Divide the change in user + system CPU seconds from `/proc/<pid>/stat` by elapsed seconds. Report mean percent, where 100% is one logical core. |
| GPU | Read [DRM client counters](https://docs.kernel.org/gpu/drm-usage-stats.html) from `/proc/<pid>/fdinfo`. Deduplicate device/client IDs. Report each engine's busy-time delta divided by elapsed time and engine capacity as a percentage. Never substitute system-wide load. |
| Frame rate | Count distinct presented main-window updates per measured second. Report median and p95 intervals in ms for continuous motion. On static pages, report redraws per second; zero is expected at rest. |

Validate [Wayland presentation feedback](https://wayland.app/protocols/presentation-time)
for all three apps first. Align the presentation clock with the measurement
window and exclude discarded updates. If only submission timestamps are
available, label them separately. Never compare submissions, animation ticks
or predicted refreshes with presented FPS. Instrumentation must let idle apps sleep.

## Implementation order and acceptance

1. **Prove measurement feasibility.** Build the baseline and one moving tile
   in each toolkit. Check GPU attribution, frame event coverage, idle behavior
   and sampling overhead on the target machine before adding more pages.
2. **Build the runner.** Implement page selection, readiness, timed runs and
   output. Test CPU units, duplicate DRM descriptors, missing counters,
   discarded frames and percentile calculations against recorded fixtures.
3. **Complete the pages.** Check every app against the same states and asset
   hashes. Review screenshots at fixed checkpoints outside timed runs. Verify
   keyboard and pointer interaction manually in each app.
4. **Publish a reproducible comparison.** Document build prerequisites and a
   single suite command. Account for all runs (3 apps × 2 pages × 3 repeats).
   Verify that the CSV regenerates from raw data and identifies unsupported
   metrics, failed runs and any workload differences.
