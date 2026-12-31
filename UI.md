# UI — Agent Console

One Raylight design for all 20 tools; only the project name/description change.

- Raylight design: https://www.raylight.app/editor/e87e73c0-a0d0-48e1-9925-9712079f20b0
- Tokens: bg `#0B0F14`, panel `#121A24`, sidebar `#101823`, accent `#22D3EE`, run `#F59E0B`, text `#E6EDF3`
- Layout: sidebar (Overview/Run/History/Settings), header, task input + RUN, Plan/Execute/Verify cards, output panel
- Implementation: std-only Rust local web UI in `src/bin/ui.rs` (no crates, no network beyond localhost)

```sh
cargo run --bin ui -- 7878
# open http://127.0.0.1:7878
```
