use crate::crt::DisplayPower;
use crate::keys::{
    Action, BTN_LEFT, BTN_RIGHT, XKB_KEY_SUPER_L, XKB_KEY_SUPER_R, is_power_key, resolve_keybinding,
};
use crate::state::{Compositor, GrabMode, MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH};

impl Compositor {
    fn dispatch_action(&mut self, action: Action) {
        match action {
            Action::Quit => {
                eprintln!("[input] quit shortcut triggered");
                self.quit = true;
            }
            Action::SleepDisplay => self.start_display_sleep(),
            Action::LaunchTerminal => self.spawn_terminal(),
            Action::CloseFocused => self.close_focused(),
            Action::CycleFocus => self.cycle_focus(),
            Action::ToggleFullscreen => {
                if let Some(id) = self.focused {
                    let cur = self.windows.get(&id).is_some_and(|w| w.fullscreen);
                    self.set_window_fullscreen(id, !cur);
                }
            }
            Action::ToggleMaximize => {
                if let Some(id) = self.focused {
                    let cur = self.windows.get(&id).is_some_and(|w| w.maximized);
                    self.set_window_maximized(id, !cur);
                }
            }
            Action::SnapLeft => self.snap_focused(true),
            Action::SnapRight => self.snap_focused(false),
            Action::RestoreFloating => self.restore_focused_floating(),
        }
    }
}

impl wlr::SeatHandler for Compositor {
    fn key(&mut self, event: &wlr::KeyEvent<'_>) -> bool {
        // Track Super key state for Super+Left/Right mouse move/resize drags.
        let sym = event.keysym();
        if sym == XKB_KEY_SUPER_L || sym == XKB_KEY_SUPER_R {
            self.logo_held = event.pressed();
        } else {
            self.logo_held = event.modifiers().logo();
        }

        // While the display is asleep or shutting off, any key press wakes it
        // up and is consumed so it does not leak into a client application.
        match self.display_power {
            DisplayPower::Sleeping => {
                if event.pressed() {
                    self.wake_display();
                    return true;
                }
                return false;
            }
            DisplayPower::TurningOff { .. } => {
                if event.pressed() {
                    if !is_power_key(sym) {
                        self.wake_display();
                    }
                    return true;
                }
                return false;
            }
            DisplayPower::Waking { .. } => {
                if event.pressed() && is_power_key(sym) {
                    self.start_display_sleep();
                    return true;
                }
                // Consume key presses during the brief warm-up animation so the
                // user doesn't accidentally type before the screen is visible.
                return event.pressed();
            }
            DisplayPower::Awake => {}
        }

        if let Some(action) = resolve_keybinding(event) {
            self.dispatch_action(action);
            return true;
        }
        false
    }

    fn pointer_motion(&mut self, x: f64, y: f64, _time_msec: u32) {
        match self.grab {
            GrabMode::None => {}
            GrabMode::Move {
                id,
                grab_dx,
                grab_dy,
            } => {
                let nx = (x + grab_dx).round() as i32;
                let ny = (y + grab_dy).round() as i32;
                if let Some(win) = self.windows.get_mut(&id) {
                    win.x = nx;
                    win.y = ny;
                }
                self.runtime.set_toplevel_position(id, nx, ny);
            }
            GrabMode::Resize {
                id,
                edges,
                start_cursor: (sx, sy),
                start_box,
            } => {
                let dx = (x - sx).round() as i32;
                let dy = (y - sy).round() as i32;

                let mut left = start_box.x;
                let mut top = start_box.y;
                let mut right = start_box.x + start_box.width;
                let mut bottom = start_box.y + start_box.height;

                if edges.left {
                    left = (start_box.x + dx).min(right - MIN_WINDOW_WIDTH);
                } else if edges.right {
                    right = (start_box.x + start_box.width + dx).max(left + MIN_WINDOW_WIDTH);
                }

                if edges.top {
                    top = (start_box.y + dy).min(bottom - MIN_WINDOW_HEIGHT);
                } else if edges.bottom {
                    bottom = (start_box.y + start_box.height + dy).max(top + MIN_WINDOW_HEIGHT);
                }

                let nw = (right - left).max(MIN_WINDOW_WIDTH);
                let nh = (bottom - top).max(MIN_WINDOW_HEIGHT);

                if let Some(win) = self.windows.get_mut(&id) {
                    win.x = left;
                    win.y = top;
                    win.width = nw;
                    win.height = nh;
                }
                self.runtime.set_toplevel_position(id, left, top);
                self.runtime.set_toplevel_size(id, nw, nh);
                self.sync_window_borders(id);
            }
        }
    }

    fn pointer_button(&mut self, x: f64, y: f64, button: u32, pressed: bool, _time_msec: u32) {
        if pressed {
            self.pointer_buttons_down = self.pointer_buttons_down.saturating_add(1);
        } else {
            self.pointer_buttons_down = self.pointer_buttons_down.saturating_sub(1);
            if !matches!(self.grab, GrabMode::None) && self.pointer_buttons_down == 0 {
                self.end_grab();
            }
            return;
        }

        // Any mouse button press wakes a sleeping display without clicking through.
        if !self.display_power.is_awake() {
            if matches!(
                self.display_power,
                DisplayPower::Sleeping | DisplayPower::TurningOff { .. }
            ) {
                self.wake_display();
            }
            return;
        }

        // Check if clicking a layer surface that requests keyboard focus.
        if let Some(lid) = self.runtime.layer_surface_at(x, y) {
            if self.runtime.layer_surface_wants_keyboard_now(lid) {
                let _ = self.runtime.focus_layer_keyboard(lid);
            }
            return;
        }

        // Check if clicking a Wayland toplevel.
        if let Some((id, _sx, _sy)) = self.runtime.toplevel_at(x, y) {
            self.focus_toplevel(id);

            if self.logo_held {
                if button == BTN_LEFT {
                    self.begin_move(id);
                } else if button == BTN_RIGHT {
                    // Pick resize edges based on which quadrant of the window was clicked.
                    let edges = if let Some(win) = self.windows.get(&id) {
                        let mid_x = win.x as f64 + win.width as f64 / 2.0;
                        let mid_y = win.y as f64 + win.height as f64 / 2.0;
                        wlr::Edges {
                            left: x < mid_x,
                            right: x >= mid_x,
                            top: y < mid_y,
                            bottom: y >= mid_y,
                        }
                    } else {
                        wlr::Edges {
                            right: true,
                            bottom: true,
                            ..Default::default()
                        }
                    };
                    self.begin_resize(id, edges);
                }
            }
            return;
        }

        // Check if clicking an XWayland window.
        if let Some(xid) = self.runtime.xwayland_surface_at(x, y) {
            self.runtime.raise_xwayland_surface(xid);
            self.runtime.activate_xwayland_surface(xid, true);
            let _ = self.runtime.focus_xwayland_surface_keyboard(xid);
        }
    }

    fn request_set_shape(
        &mut self,
        _device: wlr::CursorShapeDevice,
        _serial: u32,
        shape: wlr::CursorShape,
    ) {
        if matches!(self.grab, GrabMode::None) {
            self.runtime.set_cursor_shape(shape);
        }
    }

    fn touch_down(&mut self, _id: wlr::TouchId) {
        if matches!(
            self.display_power,
            DisplayPower::Sleeping | DisplayPower::TurningOff { .. }
        ) {
            self.wake_display();
        }
    }

    fn request_activate(
        &mut self,
        target: Option<wlr::ToplevelId>,
        _token: wlr::ActivationToken,
    ) {
        if let Some(id) = target {
            self.focus_toplevel(id);
        }
    }
}
