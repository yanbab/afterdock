//! AfterDock POC: a Window Maker style dock.
//!
//! Launches the given dockapps, finds their withdrawn windows, reparents them
//! into one dock window (one 64x64 slot each) and sends the synthetic
//! `ConfigureNotify` a dockapp expects after being adopted.

mod dockapp;

use std::collections::HashSet;
use std::error::Error;
use std::process::Command;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::*;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::COPY_FROM_PARENT;

use dockapp::{classify, Dockapp};

type Res<T> = Result<T, Box<dyn Error>>;

const SLOT: u16 = 64;

struct Atoms {
    wm_protocols: Atom,
    wm_delete_window: Atom,
    net_wm_window_type: Atom,
    net_wm_window_type_dock: Atom,
}

struct Dock<'a> {
    conn: &'a RustConnection,
    root: Window,
    win: Window,
    atoms: Atoms,
    /// Dockapp windows in slot order.
    slots: Vec<Window>,
    /// Windows already examined and adopted or rejected-as-adopted.
    adopted: HashSet<Window>,
}

impl<'a> Dock<'a> {
    fn new(conn: &'a RustConnection, screen_num: usize) -> Res<Self> {
        let screen = &conn.setup().roots[screen_num];
        let root = screen.root;
        let win = conn.generate_id()?;
        conn.create_window(
            COPY_FROM_PARENT as u8,
            win,
            root,
            0,
            0,
            SLOT,
            SLOT,
            0,
            WindowClass::INPUT_OUTPUT,
            COPY_FROM_PARENT,
            &CreateWindowAux::new()
                .background_pixel(screen.black_pixel)
                .event_mask(EventMask::STRUCTURE_NOTIFY),
        )?;
        let intern = |name: &str| -> Res<Atom> { Ok(conn.intern_atom(false, name.as_bytes())?.reply()?.atom) };
        let atoms = Atoms {
            wm_protocols: intern("WM_PROTOCOLS")?,
            wm_delete_window: intern("WM_DELETE_WINDOW")?,
            net_wm_window_type: intern("_NET_WM_WINDOW_TYPE")?,
            net_wm_window_type_dock: intern("_NET_WM_WINDOW_TYPE_DOCK")?,
        };
        conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, b"AfterDock")?;
        conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"afterdock\0AfterDock\0")?;
        conn.change_property32(PropMode::REPLACE, win, atoms.wm_protocols, AtomEnum::ATOM, &[atoms.wm_delete_window])?;
        conn.change_property32(
            PropMode::REPLACE,
            win,
            atoms.net_wm_window_type,
            AtomEnum::ATOM,
            &[atoms.net_wm_window_type_dock],
        )?;
        // Watch top-level windows appear (dockapps are launched by us, so the
        // window manager's SubstructureRedirect is not needed, nor available).
        conn.change_window_attributes(
            root,
            &ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY),
        )?
        .check()?;
        conn.map_window(win)?;
        conn.flush()?;
        Ok(Dock { conn, root, win, atoms, slots: Vec::new(), adopted: HashSet::new() })
    }

    /// Looks at a top-level window and adopts it if it is a dockapp.
    fn examine(&mut self, window: Window) -> Res<()> {
        if window == self.win || self.adopted.contains(&window) {
            return Ok(());
        }
        // Be told when WM_HINTS is set later than the window's creation.
        self.conn.change_window_attributes(
            window,
            &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
        )?
        .check()?;
        let reply = self
            .conn
            .get_property(false, window, AtomEnum::WM_HINTS, AtomEnum::WM_HINTS, 0, 9)?
            .reply()?;
        let Some(words) = reply.value32() else { return Ok(()) };
        let hints: Vec<u32> = words.collect();
        let target = match classify(&hints) {
            Some(Dockapp::IconWindow(w)) => w,
            Some(Dockapp::SelfWindow) => window,
            None => return Ok(()),
        };
        self.adopted.insert(window);
        self.adopted.insert(target);
        self.adopt(target)
    }

    fn adopt(&mut self, client: Window) -> Res<()> {
        let slot = self.slots.len();
        let y = slot as i16 * SLOT as i16;
        // Grow the dock for the new slot.
        self.conn.configure_window(
            self.win,
            &ConfigureWindowAux::new().height(SLOT as u32 * (slot as u32 + 1)),
        )?;
        // Watch the dockapp die or leave; the reparent itself must not look like that.
        self.conn.change_window_attributes(
            client,
            &ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY),
        )?
        .check()?;
        self.conn.reparent_window(client, self.win, 0, y)?;
        self.conn.configure_window(client, &ConfigureWindowAux::new().x(0).y(y as i32).width(SLOT as u32).height(SLOT as u32))?;
        self.conn.map_window(client)?;
        self.slots.push(client);
        self.conn.flush()?;
        self.send_configure_notify(client, slot)?;
        eprintln!("afterdock: adopted window 0x{client:x} in slot {slot}");
        Ok(())
    }

    /// The synthetic ConfigureNotify (ICCCM 4.1.5) tells a reparented client its
    /// position in root coordinates, as a real window manager would.
    fn send_configure_notify(&self, client: Window, slot: usize) -> Res<()> {
        let pos = self.conn.translate_coordinates(self.win, self.root, 0, slot as i16 * SLOT as i16)?.reply()?;
        let ev = ConfigureNotifyEvent {
            response_type: CONFIGURE_NOTIFY_EVENT,
            sequence: 0,
            event: client,
            window: client,
            above_sibling: x11rb::NONE,
            x: pos.dst_x,
            y: pos.dst_y,
            width: SLOT,
            height: SLOT,
            border_width: 0,
            override_redirect: false,
        };
        self.conn.send_event(false, client, EventMask::STRUCTURE_NOTIFY, ev)?;
        self.conn.flush()?;
        Ok(())
    }

    fn resend_all(&self) -> Res<()> {
        for (slot, &w) in self.slots.iter().enumerate() {
            self.send_configure_notify(w, slot)?;
        }
        Ok(())
    }

    /// Drops a dockapp that went away and closes the gap.
    fn release(&mut self, client: Window) -> Res<()> {
        let Some(idx) = self.slots.iter().position(|&w| w == client) else { return Ok(()) };
        self.slots.remove(idx);
        for (slot, &w) in self.slots.iter().enumerate().skip(idx) {
            self.conn.configure_window(w, &ConfigureWindowAux::new().y(slot as i32 * SLOT as i32))?;
        }
        let n = self.slots.len().max(1) as u32;
        self.conn.configure_window(self.win, &ConfigureWindowAux::new().height(SLOT as u32 * n))?;
        self.conn.flush()?;
        for (slot, &w) in self.slots.iter().enumerate().skip(idx) {
            self.send_configure_notify(w, slot)?;
        }
        eprintln!("afterdock: released window 0x{client:x}");
        Ok(())
    }

    fn run(&mut self) -> Res<()> {
        // Windows that already exist (dockapp started before the dock, or fast).
        let children = self.conn.query_tree(self.root)?.reply()?.children;
        for w in children {
            let _ = self.examine(w);
        }
        loop {
            let event = self.conn.wait_for_event()?;
            match event {
                Event::CreateNotify(e) if e.parent == self.root => {
                    let _ = self.examine(e.window);
                }
                Event::MapNotify(e) if e.event == self.root => {
                    let _ = self.examine(e.window);
                }
                Event::PropertyNotify(e) if e.atom == u32::from(AtomEnum::WM_HINTS) => {
                    let _ = self.examine(e.window);
                }
                Event::DestroyNotify(e) => self.release(e.window)?,
                Event::ReparentNotify(e) if e.parent != self.win => self.release(e.window)?,
                Event::ConfigureNotify(e) if e.window == self.win => self.resend_all()?,
                Event::ClientMessage(e)
                    if e.window == self.win
                        && e.type_ == self.atoms.wm_protocols
                        && e.data.as_data32()[0] == self.atoms.wm_delete_window =>
                {
                    return Ok(());
                }
                _ => {}
            }
        }
    }
}

fn main() -> Res<()> {
    let commands: Vec<String> = std::env::args().skip(1).collect();
    if commands.iter().any(|c| c == "-h" || c == "--help") {
        println!("usage: afterdock [\"dockapp [args]\"]...\n\nLaunches each dockapp and docks it in one 64x64 slot.");
        return Ok(());
    }
    let (conn, screen_num) = x11rb::connect(None)?;
    let mut dock = Dock::new(&conn, screen_num)?;
    let mut children = Vec::new();
    for cmd in &commands {
        let mut parts = cmd.split_whitespace();
        let Some(prog) = parts.next() else { continue };
        match Command::new(prog).args(parts).spawn() {
            Ok(child) => children.push(child),
            Err(e) => eprintln!("afterdock: cannot start {prog}: {e}"),
        }
    }
    let result = dock.run();
    for mut c in children {
        let _ = c.kill();
        let _ = c.wait();
    }
    result
}
