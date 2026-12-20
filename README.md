# AfterDock

A Window Maker style dock clone for X11 and XWayland, written in Rust (`x11rb`).
Status: proof of concept. See [docs/DESIGN.md](docs/DESIGN.md).

```
cargo run -- wmclock "wmload -x"
```

Each argument is a dockapp command; its window is docked in a 64x64 slot.
Tests: `cargo test` (unit) and `tests/xvfb.sh` (needs Xvfb, wmclock, x11-utils).

![wmclock docked, under Xvfb](docs/poc-xvfb.png)
