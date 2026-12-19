# LDUB agent instructions

Always follow the current best practices of each UI framework for the version
used by LDUB. Check upstream documentation and examples before choosing APIs.
Keep the workload defined in [PLAN.md](PLAN.md) equivalent across implementations.

- **GTK 4:** Follow [gtk4-rs](https://gtk-rs.org/gtk4-rs/stable/latest/book/) conventions.
  Use GTK widgets, signals and list models. Keep GTK access on the main thread,
  avoid reference cycles and use the frame clock for custom motion.
- **Qt 6:** Follow [Qt Quick best practices](https://doc.qt.io/qt-6/qtquick-bestpractices.html)
  and [CXX-Qt](https://kdab.github.io/cxx-qt/book/). Use Quick Controls, property
  bindings, models and declarative animations. Keep UI objects on the GUI thread
  and avoid unnecessary per-frame calls across the Rust/QML boundary.
- **Anomaly Rune:** Follow the [Rune guide](https://github.com/anomalyco/rune/blob/dev/crates/rune/README.md)
  at the pinned revision. Prefer `rune-kit` controls, stable element keys,
  built-in motion and live values for frequent updates. Stop scheduling work
  when the view settles. Pin all Rune crates to the same Git URL and revision.

Share fixtures and behavior while keeping UI code idiomatic. Preserve keyboard
access, accessibility, normal caching and rendering quality. Never skip visible
work, force idle redraws or tune one implementation by weakening its workload.
Document unavoidable differences and verify affected pages in all three apps
before comparing results. Use visible release builds for performance runs;
reserve headless rendering and screenshots for correctness checks.
