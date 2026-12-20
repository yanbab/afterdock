# AfterDock design

AfterDock is a Window Maker style dock: a column of 64x64 slots, each holding a
dockapp. It targets plain X11, including XWayland (GNOME Shell, Domicile) and
Window Maker itself.

## How dockapps work

A dockapp is a 64x64 X11 client. It sets `WM_HINTS` with
`initial_state = WithdrawnState` and an `icon_window`, then waits for the window
manager to adopt that icon window. Some dockapps set no `icon_window`; then the
top-level window itself is the dockapp. AfterDock is therefore a real X11
client: it finds these windows, `XReparentWindow`s them into its own window and
sends them a synthetic `ConfigureNotify` (ICCCM 4.1.5) with their root position.

## Decisions

- **Hybrid (option D).** A small Rust core (`x11rb`, pure XCB protocol, no libX11)
  does embedding, slots and config. The catalog browser ("Browse dockapps") will
  be a separate process, probably a Piloti React app, talking to the dock over a
  Unix socket. Not started.
- **Own repository** (`yanbab/afterdock`), packaged as its own `.deb`.
- **Rust**, `x11rb`.
- **X11 only**: no `wlr-layer-shell`.

## XWayland caveats

- The compositor owns `SubstructureRedirect` on the root, so no `MapRequest`
  arrives for withdrawn windows. AfterDock launches the dockapps itself and
  watches `CreateNotify`, `MapNotify` and `WM_HINTS` `PropertyNotify`
  (`SubstructureNotify` is enough), then reads the hints and reparents.
  A dockapp started by someone else is found by the initial `QueryTree` scan or
  when its hints change.
- Position: the dock window sets `_NET_WM_WINDOW_TYPE_DOCK`. Reserving screen
  space (`_NET_WM_STRUT_PARTIAL`) and placement depend on the compositor
  honouring them; Domicile could. Not done yet.
- Shaped dockapps (XShape) are not handled yet; XWayland supports XShape but
  compositors differ.

## POC scope (this commit)

`afterdock "wmclock" "wmload -x"` creates the dock window, launches each
command, adopts the withdrawn windows into successive slots (the dock grows),
resends `ConfigureNotify` when the dock moves, frees a slot when its dockapp
dies, and exits on `WM_DELETE_WINDOW`.

Code: `src/dockapp.rs` (pure `WM_HINTS` classification, unit tested),
`src/main.rs` (X11 part). `tests/xvfb.sh` is the smoke test.

## Not done

- Config file, saved slot order, drag and drop to reorder, right-click menu.
- Struts, positioning options, shaped windows, tiles/background drawing.
- Dockapps that need a real window manager's behaviour (see below).
- The catalog (dockapps.net scraping and thumbnail cache, the
  `github.com/window-maker/dockapps` monorepo for source builds, Debian `wm*`
  and `*dockapp` packages through `apt-cache` and PackageKit/polkit) and the
  browser UI.

## Catalog plan (later)

Prefer a Debian package when one exists, else a source build from the dockapps
monorepo. Cache metadata and thumbnails locally, respect dockapps.net's terms
and rate limits.
