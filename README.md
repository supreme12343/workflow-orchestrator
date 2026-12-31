# 18 — Workflow Orchestrator

DAG task executor: topological sort (Kahn's algorithm), cycle detection,
parallel levels, and simulated execution with retries — dependents of a
failed task are skipped. Std-only, offline.

## Run

```sh
cargo run                      # built-in CI-style pipeline (flaky test retries)
cargo run -- example.workflow  # your own file
cargo test
```

## File format

One task per line, `#` starts a comment:

```
fetch
build: fetch
test: build ; retries=2 ; fail=1
deploy: test
```

`fail=N` simulates N failures before success, to exercise retries.

## License

AGPL-3.0-only. See [../LICENSE](../LICENSE).

## UI

Agent Console (Raylight design, same for all 20 tools): `cargo run --bin ui -- 7878`, then open http://127.0.0.1:7878 — see [UI.md](UI.md).
