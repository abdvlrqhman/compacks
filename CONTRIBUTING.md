# Contributing

Thanks for helping. Compacks is small on purpose: one Rust crate, a handful of dependencies, no runtime services.

```sh
cargo test                      # unit + end-to-end tests on the fixtures in tests/fixtures
cargo clippy --all-targets -- -D warnings
cargo fmt
```

- **A new harness format** goes in `src/adapters.rs` (one function that yields `Event`s) plus a fixture in
  `tests/fixtures/gen.py` and a test in `tests/pipeline.rs`.
- **Extraction changes** must keep `eval/needles.py` at 100% on the `holdout2` phrasings, and should not lower the
  real-session numbers (`eval/`, see docs/benchmarks.md). Don't tune against `holdout2`: add new phrasings to `dev`.
- **Images** are generated: `cd scripts && npm install && node hero.mjs && node art.mjs && node chart.mjs && sh shots.sh`.
- Keep the CLI's output plain when piped: agents read it.

By contributing you agree your work is licensed under Apache-2.0.
