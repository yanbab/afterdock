//! Dockapp detection: pure logic, no X connection needed.

/// `WM_HINTS` flag bits (ICCCM 4.1.2.4).
const STATE_HINT: u32 = 1 << 1;
const ICON_WINDOW_HINT: u32 = 1 << 3;
const WITHDRAWN_STATE: u32 = 0;

/// What a window asks for in its `WM_HINTS` property.
#[derive(Debug, PartialEq, Eq)]
pub enum Dockapp {
    /// Withdrawn with an `icon_window`: that window is the 64x64 dockapp.
    IconWindow(u32),
    /// Withdrawn without `icon_window`: the top-level window itself is the dockapp.
    SelfWindow,
}

/// Interprets the raw 32-bit words of `WM_HINTS`
/// (flags, input, initial_state, icon_pixmap, icon_window, ...).
/// Returns `None` when the window is not a dockapp.
pub fn classify(hints: &[u32]) -> Option<Dockapp> {
    if hints.len() < 5 {
        return None;
    }
    let (flags, initial_state, icon_window) = (hints[0], hints[2], hints[4]);
    if flags & STATE_HINT == 0 || initial_state != WITHDRAWN_STATE {
        return None;
    }
    if flags & ICON_WINDOW_HINT != 0 && icon_window != 0 {
        Some(Dockapp::IconWindow(icon_window))
    } else {
        Some(Dockapp::SelfWindow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withdrawn_with_icon_window() {
        let h = [STATE_HINT | ICON_WINDOW_HINT, 0, 0, 0, 0x42, 0, 0, 0, 0];
        assert_eq!(classify(&h), Some(Dockapp::IconWindow(0x42)));
    }

    #[test]
    fn withdrawn_without_icon_window() {
        let h = [STATE_HINT, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(classify(&h), Some(Dockapp::SelfWindow));
    }

    #[test]
    fn normal_window_is_not_a_dockapp() {
        let h = [STATE_HINT | ICON_WINDOW_HINT, 0, 1, 0, 0x42, 0, 0, 0, 0];
        assert_eq!(classify(&h), None);
        assert_eq!(classify(&[0, 0, 0, 0, 0]), None);
        assert_eq!(classify(&[]), None);
    }
}
