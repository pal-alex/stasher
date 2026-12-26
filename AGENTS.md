# Stasher development

- Read docs/architecture.md before changing module boundaries.
- Keep the interface of each owner readable in its Rust module. Prefer small private helpers within that owner. Review files above 200 lines for distinct responsibilities.
- Represent each clipboard value once as a Clip. Convert external formats at the edge. Keep history IDs separate from visible row numbers.
- Route keyboard and pointer actions through the same behavior. Keep the compact menu usable without a mouse. Respect light and dark GTK themes.
- Keep application state private to its owner. Avoid cycles, generic helper modules and speculative interfaces. Prefer less production code after refactoring.
- Use tests/smoke.sh for desktop checks. Keep tests away from the real clipboard, session bus and history. Use synthetic data for screenshots.
- Run cargo fmt --check, cargo clippy --locked --all-targets -- -D warnings, cargo test --locked, cargo build --locked and tests/smoke.sh before release.
