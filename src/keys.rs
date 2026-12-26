/// XKB keysym constants (from `<xkbcommon/xkbcommon-keysyms.h>`).
pub const XKB_KEY_BACKSPACE: u32 = 0xff08;
pub const XKB_KEY_ESCAPE: u32 = 0xff1b;
pub const XKB_KEY_RETURN: u32 = 0xff0d;
pub const XKB_KEY_TAB: u32 = 0xff09;
pub const XKB_KEY_LEFT: u32 = 0xff51;
pub const XKB_KEY_UP: u32 = 0xff52;
pub const XKB_KEY_RIGHT: u32 = 0xff53;
pub const XKB_KEY_DOWN: u32 = 0xff54;
pub const XKB_KEY_F1: u32 = 0xffbe;
pub const XKB_KEY_Q: u32 = 0x0071;
pub const XKB_KEY_F: u32 = 0x0066;
pub const XKB_KEY_M: u32 = 0x006d;
pub const XKB_KEY_P: u32 = 0x0070;
pub const XKB_KEY_SUPER_L: u32 = 0xffeb;
pub const XKB_KEY_SUPER_R: u32 = 0xffec;

/// Hardware power / sleep keysyms (`<xkbcommon/xkbcommon-keysyms.h>`).
pub const XKB_KEY_XF86_STANDBY: u32 = 0x1008_ff10;
pub const XKB_KEY_XF86_POWER_DOWN: u32 = 0x1008_ff21;
pub const XKB_KEY_XF86_POWER_OFF: u32 = 0x1008_ff2a;
pub const XKB_KEY_XF86_SLEEP: u32 = 0x1008_ff2f;
pub const XKB_KEY_XF86_SUSPEND: u32 = 0x1008_ffa7;

/// Returns `true` if `keysym` is a hardware power/sleep button.
pub fn is_power_key(keysym: u32) -> bool {
    matches!(
        keysym,
        XKB_KEY_XF86_POWER_OFF
            | XKB_KEY_XF86_POWER_DOWN
            | XKB_KEY_XF86_SLEEP
            | XKB_KEY_XF86_STANDBY
            | XKB_KEY_XF86_SUSPEND
    )
}

/// Linux evdev button codes (from `<linux/input-event-codes.h>`).
pub const BTN_LEFT: u32 = 0x110;
pub const BTN_RIGHT: u32 = 0x111;

/// High-level compositor action bound to a key combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Quit,
    SleepDisplay,
    LaunchTerminal,
    CloseFocused,
    CycleFocus,
    ToggleFullscreen,
    ToggleMaximize,
    SnapLeft,
    SnapRight,
    RestoreFloating,
}

/// Resolve a pressed key event to a compositor action.
///
/// `wlr::KeyEvent::keysym()` is layout-agnostic and unshifted (e.g. `Super+Shift+q`
/// always delivers `XKB_KEY_Q` with `modifiers.shift() == true`).
pub fn resolve_keybinding(event: &wlr::KeyEvent<'_>) -> Option<Action> {
    if !event.pressed() {
        return None;
    }

    let mods = event.modifiers();
    let sym = event.keysym();

    // Hardware power / sleep button puts the display to sleep (with CRT animation).
    if is_power_key(sym) {
        return Some(Action::SleepDisplay);
    }

    // Emergency exit bindings (also handy on a bare-metal TTY).
    if mods.ctrl() && mods.alt() && !mods.logo() {
        match sym {
            XKB_KEY_BACKSPACE | XKB_KEY_ESCAPE => return Some(Action::Quit),
            _ => {}
        }
    }

    // Alt-based bindings (handy in nested Wayland sessions where the host grabs Super).
    if mods.alt() && !mods.ctrl() && !mods.logo() {
        match sym {
            XKB_KEY_ESCAPE => return Some(Action::Quit),
            XKB_KEY_TAB | XKB_KEY_F1 => return Some(Action::CycleFocus),
            _ => {}
        }
    }

    // Super (Logo) compositor bindings.
    if mods.logo() && !mods.ctrl() && !mods.alt() {
        if mods.shift() {
            return match sym {
                XKB_KEY_Q => Some(Action::Quit),
                XKB_KEY_P => Some(Action::SleepDisplay),
                _ => None,
            };
        }
        return match sym {
            XKB_KEY_RETURN => Some(Action::LaunchTerminal),
            XKB_KEY_Q => Some(Action::CloseFocused),
            XKB_KEY_TAB => Some(Action::CycleFocus),
            XKB_KEY_F => Some(Action::ToggleFullscreen),
            XKB_KEY_M => Some(Action::ToggleMaximize),
            XKB_KEY_LEFT => Some(Action::SnapLeft),
            XKB_KEY_RIGHT => Some(Action::SnapRight),
            XKB_KEY_UP => Some(Action::ToggleMaximize),
            XKB_KEY_DOWN => Some(Action::RestoreFloating),
            _ => None,
        };
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keybindings_ignore_releases() {
        let ev = wlr::KeyEvent::for_test(XKB_KEY_ESCAPE, wlr::Modifiers::default(), false, 1);
        assert_eq!(resolve_keybinding(&ev), None);
    }

    #[test]
    fn keybindings_no_modifiers_pass_through() {
        let ev = wlr::KeyEvent::for_test(XKB_KEY_Q, wlr::Modifiers::default(), true, 1);
        assert_eq!(resolve_keybinding(&ev), None);
    }

    #[test]
    fn power_key_triggers_display_sleep() {
        let ev = wlr::KeyEvent::for_test(XKB_KEY_XF86_POWER_OFF, wlr::Modifiers::default(), true, 1);
        assert_eq!(resolve_keybinding(&ev), Some(Action::SleepDisplay));
    }
}
