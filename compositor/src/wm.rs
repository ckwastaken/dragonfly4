use crate::state::{
    BORDER_FOCUSED, BORDER_UNFOCUSED, BORDER_WIDTH, Compositor, GrabMode, LayerRecord,
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, WindowBorders, WindowRecord,
};

impl Compositor {
    /// Create compositor-drawn border rects inside a toplevel's scene tree.
    fn ensure_borders(&mut self, id: wlr::ToplevelId) {
        if self.config.prefer_csd {
            return;
        }
        let has_borders = self
            .windows
            .get(&id)
            .is_some_and(|w| w.borders.is_some());
        if has_borders {
            return;
        }
        let color = if self.focused == Some(id) {
            BORDER_FOCUSED
        } else {
            BORDER_UNFOCUSED
        };

        let top = self.runtime.add_rect_in_toplevel(id, 1, BORDER_WIDTH, color);
        let bottom = self.runtime.add_rect_in_toplevel(id, 1, BORDER_WIDTH, color);
        let left = self.runtime.add_rect_in_toplevel(id, BORDER_WIDTH, 1, color);
        let right = self.runtime.add_rect_in_toplevel(id, BORDER_WIDTH, 1, color);

        if let (Some(top), Some(bottom), Some(left), Some(right)) = (top, bottom, left, right) {
            for r in [top, bottom, left, right] {
                let _ = self.runtime.lower_rect_to_bottom(r);
            }
            if let Some(win) = self.windows.get_mut(&id) {
                win.borders = Some(WindowBorders {
                    top,
                    bottom,
                    left,
                    right,
                });
            }
            self.sync_window_borders(id);
        }
    }

    /// Resize, reposition, and recolor a toplevel's border rects.
    pub fn sync_window_borders(&self, id: wlr::ToplevelId) {
        let Some(win) = self.windows.get(&id) else {
            return;
        };
        let Some(b) = win.borders else {
            return;
        };

        let visible = win.mapped && !win.fullscreen && win.width > 0 && win.height > 0;
        let color = if self.focused == Some(id) {
            BORDER_FOCUSED
        } else {
            BORDER_UNFOCUSED
        };
        let bw = BORDER_WIDTH;
        let w = win.width.max(1);
        let h = win.height.max(1);

        for rect in [b.top, b.bottom, b.left, b.right] {
            if let Some(node) = self.runtime.rect_node(rect) {
                let _ = self.runtime.set_node_enabled(node, visible);
            }
            let _ = self.runtime.set_rect_color(rect, color);
        }

        if visible {
            let _ = self.runtime.set_rect_position(b.top, -bw, -bw);
            let _ = self.runtime.set_rect_size(b.top, w + 2 * bw, bw);

            let _ = self.runtime.set_rect_position(b.bottom, -bw, h);
            let _ = self.runtime.set_rect_size(b.bottom, w + 2 * bw, bw);

            let _ = self.runtime.set_rect_position(b.left, -bw, 0);
            let _ = self.runtime.set_rect_size(b.left, bw, h);

            let _ = self.runtime.set_rect_position(b.right, w, 0);
            let _ = self.runtime.set_rect_size(b.right, bw, h);
        }
    }

    /// Focus, raise, and activate `id`, deactivating the previously focused window.
    pub fn focus_toplevel(&mut self, id: wlr::ToplevelId) {
        if !self.windows.get(&id).is_some_and(|w| w.mapped) {
            return;
        }

        let prev = self.focused;
        if let Some(prev_id) = prev
            && prev_id != id
        {
            self.runtime.set_toplevel_activated(prev_id, false);
        }

        self.focused = Some(id);
        self.focus_order.retain(|&wid| wid != id);
        self.focus_order.push(id);

        self.runtime.raise_toplevel(id);
        self.runtime.set_toplevel_activated(id, true);
        let _ = self.runtime.focus_toplevel_keyboard(id);

        if let Some(prev_id) = prev
            && prev_id != id
        {
            self.sync_window_borders(prev_id);
        }
        self.sync_window_borders(id);
    }

    /// Cycle keyboard focus to the next mapped window (Alt+Tab / Super+Tab).
    pub fn cycle_focus(&mut self) {
        if self.focus_order.len() < 2 {
            return;
        }
        // Move the oldest (bottom) window to the front, giving clean Alt+Tab order.
        let next = self.focus_order[0];
        self.focus_toplevel(next);
    }

    /// Close the currently focused toplevel window.
    pub fn close_focused(&mut self) {
        if let Some(id) = self.focused {
            self.runtime.close_toplevel(id);
        }
    }

    /// Compute the output box containing a window's center (or active output).
    fn output_boxes_for_window(&self, id: wlr::ToplevelId) -> (wlr::Box2D, wlr::Box2D) {
        if let Some(win) = self.windows.get(&id) {
            let cx = (win.x + win.width / 2) as f64;
            let cy = (win.y + win.height / 2) as f64;
            for &oid in &self.output_order {
                if let Some(out) = self.outputs.get(&oid)
                    && out.layout_box.contains_point(cx, cy)
                {
                    return (out.layout_box, out.usable_box);
                }
            }
        }
        (self.active_output_box(), self.active_usable_box())
    }

    /// Apply maximize / unmaximize on `id`.
    pub fn set_window_maximized(&mut self, id: wlr::ToplevelId, maximize: bool) {
        let Some(was_max) = self.windows.get(&id).map(|w| w.maximized) else {
            return;
        };
        if was_max == maximize {
            self.runtime.set_toplevel_maximized(id, maximize);
            return;
        }

        let (_, usable) = self.output_boxes_for_window(id);
        let (nx, ny, nw, nh) = {
            let Some(win) = self.windows.get_mut(&id) else {
                return;
            };
            win.maximized = maximize;
            win.fullscreen = false;
            win.tiled = wlr::Edges::default();
            if maximize {
                if win.restore_box.is_none() {
                    win.restore_box = Some(wlr::Box2D::new(win.x, win.y, win.width, win.height));
                }
                let pad = if self.config.prefer_csd { 0 } else { BORDER_WIDTH };
                win.x = usable.x + pad;
                win.y = usable.y + pad;
                win.width = (usable.width - 2 * pad).max(MIN_WINDOW_WIDTH);
                win.height = (usable.height - 2 * pad).max(MIN_WINDOW_HEIGHT);
            } else if let Some(prev) = win.restore_box.take() {
                win.x = prev.x;
                win.y = prev.y;
                win.width = prev.width.max(MIN_WINDOW_WIDTH);
                win.height = prev.height.max(MIN_WINDOW_HEIGHT);
            }
            (win.x, win.y, win.width, win.height)
        };

        self.runtime.set_toplevel_fullscreen(id, false);
        self.runtime.set_toplevel_maximized(id, maximize);
        self.runtime.set_toplevel_tiled(id, wlr::Edges::default());
        self.runtime.set_toplevel_size(id, nw, nh);
        self.runtime.set_toplevel_position(id, nx, ny);
        self.sync_window_borders(id);
    }

    /// Apply fullscreen / unfullscreen on `id`.
    pub fn set_window_fullscreen(&mut self, id: wlr::ToplevelId, fullscreen: bool) {
        let Some(was_fs) = self.windows.get(&id).map(|w| w.fullscreen) else {
            return;
        };
        if was_fs == fullscreen {
            self.runtime.set_toplevel_fullscreen(id, fullscreen);
            return;
        }

        let (full, _) = self.output_boxes_for_window(id);
        let (nx, ny, nw, nh) = {
            let Some(win) = self.windows.get_mut(&id) else {
                return;
            };
            win.fullscreen = fullscreen;
            if fullscreen {
                if win.restore_box.is_none() {
                    win.restore_box = Some(wlr::Box2D::new(win.x, win.y, win.width, win.height));
                }
                win.x = full.x;
                win.y = full.y;
                win.width = full.width.max(MIN_WINDOW_WIDTH);
                win.height = full.height.max(MIN_WINDOW_HEIGHT);
            } else if let Some(prev) = win.restore_box.take() {
                win.maximized = false;
                win.tiled = wlr::Edges::default();
                win.x = prev.x;
                win.y = prev.y;
                win.width = prev.width.max(MIN_WINDOW_WIDTH);
                win.height = prev.height.max(MIN_WINDOW_HEIGHT);
            }
            (win.x, win.y, win.width, win.height)
        };

        self.runtime.set_toplevel_fullscreen(id, fullscreen);
        if !fullscreen {
            self.runtime.set_toplevel_maximized(id, false);
            self.runtime.set_toplevel_tiled(id, wlr::Edges::default());
        }
        self.runtime.set_toplevel_size(id, nw, nh);
        self.runtime.set_toplevel_position(id, nx, ny);
        self.runtime.raise_toplevel(id);
        self.sync_window_borders(id);
    }

    /// Snap the focused window to the left or right half of the active output.
    pub fn snap_focused(&mut self, left: bool) {
        let Some(id) = self.focused else {
            return;
        };
        let (_, usable) = self.output_boxes_for_window(id);
        let pad = if self.config.prefer_csd { 0 } else { BORDER_WIDTH };
        let half_w = (usable.width / 2 - 2 * pad).max(MIN_WINDOW_WIDTH);
        let full_h = (usable.height - 2 * pad).max(MIN_WINDOW_HEIGHT);
        let nx = if left {
            usable.x + pad
        } else {
            usable.x + usable.width / 2 + pad
        };
        let ny = usable.y + pad;

        let tiled = wlr::Edges {
            top: true,
            bottom: true,
            left,
            right: !left,
        };

        if let Some(win) = self.windows.get_mut(&id) {
            if win.restore_box.is_none() {
                win.restore_box = Some(wlr::Box2D::new(win.x, win.y, win.width, win.height));
            }
            win.fullscreen = false;
            win.maximized = false;
            win.tiled = tiled;
            win.x = nx;
            win.y = ny;
            win.width = half_w;
            win.height = full_h;
        }

        self.runtime.set_toplevel_fullscreen(id, false);
        self.runtime.set_toplevel_maximized(id, false);
        self.runtime.set_toplevel_tiled(id, tiled);
        self.runtime.set_toplevel_size(id, half_w, full_h);
        self.runtime.set_toplevel_position(id, nx, ny);
        self.sync_window_borders(id);
    }

    /// Restore a maximized, fullscreen, or snapped window to floating geometry.
    pub fn restore_focused_floating(&mut self) {
        let Some(id) = self.focused else {
            return;
        };
        let (nx, ny, nw, nh) = {
            let Some(win) = self.windows.get_mut(&id) else {
                return;
            };
            win.fullscreen = false;
            win.maximized = false;
            win.tiled = wlr::Edges::default();
            if let Some(prev) = win.restore_box.take() {
                win.x = prev.x;
                win.y = prev.y;
                win.width = prev.width.max(MIN_WINDOW_WIDTH);
                win.height = prev.height.max(MIN_WINDOW_HEIGHT);
            }
            (win.x, win.y, win.width, win.height)
        };

        self.runtime.set_toplevel_fullscreen(id, false);
        self.runtime.set_toplevel_maximized(id, false);
        self.runtime.set_toplevel_tiled(id, wlr::Edges::default());
        self.runtime.set_toplevel_size(id, nw, nh);
        self.runtime.set_toplevel_position(id, nx, ny);
        self.sync_window_borders(id);
    }

    /// Begin an interactive window move for `id`.
    pub fn begin_move(&mut self, id: wlr::ToplevelId) {
        let Some((wx, wy, was_managed)) = self
            .windows
            .get(&id)
            .map(|w| (w.x, w.y, w.maximized || w.fullscreen || !w.tiled.is_empty()))
        else {
            return;
        };

        let (cx, cy) = self.runtime.cursor_position();
        if was_managed {
            self.focus_toplevel(id);
            self.restore_focused_floating();
            if let Some(win) = self.windows.get_mut(&id) {
                // Center horizontally under the pointer when dragging out of maximized state.
                win.x = (cx as i32) - win.width / 2;
                win.y = (cy as i32) - 16;
                self.runtime.set_toplevel_position(id, win.x, win.y);
                self.grab = GrabMode::Move {
                    id,
                    grab_dx: win.x as f64 - cx,
                    grab_dy: win.y as f64 - cy,
                };
                self.runtime.set_cursor_shape(wlr::CursorShape::Grabbing);
                return;
            }
        }

        self.grab = GrabMode::Move {
            id,
            grab_dx: wx as f64 - cx,
            grab_dy: wy as f64 - cy,
        };
        self.runtime.set_cursor_shape(wlr::CursorShape::Grabbing);
    }

    /// Begin an interactive window resize for `id` along `edges`.
    pub fn begin_resize(&mut self, id: wlr::ToplevelId, mut edges: wlr::Edges) {
        if edges.is_empty() {
            edges.right = true;
            edges.bottom = true;
        }
        let Some(start_box) = self
            .windows
            .get(&id)
            .map(|w| wlr::Box2D::new(w.x, w.y, w.width, w.height))
        else {
            return;
        };

        let start_cursor = self.runtime.cursor_position();
        if let Some(win) = self.windows.get_mut(&id) {
            win.maximized = false;
            win.fullscreen = false;
            win.tiled = wlr::Edges::default();
            win.restore_box = None;
        }
        self.runtime.set_toplevel_maximized(id, false);
        self.runtime.set_toplevel_fullscreen(id, false);
        self.runtime.set_toplevel_tiled(id, wlr::Edges::default());
        self.runtime.set_toplevel_resizing(id, true);

        self.grab = GrabMode::Resize {
            id,
            edges,
            start_cursor,
            start_box,
        };
        self.runtime.set_cursor_shape(resize_cursor_shape(edges));
    }

    /// End any active interactive move/resize grab.
    pub fn end_grab(&mut self) {
        if let GrabMode::Resize { id, .. } = self.grab {
            self.runtime.set_toplevel_resizing(id, false);
        }
        self.grab = GrabMode::None;
        self.runtime.set_cursor_shape(wlr::CursorShape::Default);
    }

    /// Re-apply layout to maximized/fullscreen windows when an output changes size.
    pub fn reflow_managed_windows_for_output(&mut self, output_id: wlr::OutputId) {
        let Some(out) = self.outputs.get(&output_id) else {
            return;
        };
        let full = out.layout_box;
        let usable = out.usable_box;
        let pad = if self.config.prefer_csd { 0 } else { BORDER_WIDTH };

        let ids: Vec<wlr::ToplevelId> = self.windows.keys().copied().collect();
        for id in ids {
            let Some((is_fs, is_max)) = self
                .windows
                .get(&id)
                .map(|w| (w.fullscreen, w.maximized))
            else {
                continue;
            };
            if is_fs {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.x = full.x;
                    w.y = full.y;
                    w.width = full.width.max(MIN_WINDOW_WIDTH);
                    w.height = full.height.max(MIN_WINDOW_HEIGHT);
                    self.runtime.set_toplevel_size(id, w.width, w.height);
                    self.runtime.set_toplevel_position(id, w.x, w.y);
                }
                self.sync_window_borders(id);
            } else if is_max {
                if let Some(w) = self.windows.get_mut(&id) {
                    w.x = usable.x + pad;
                    w.y = usable.y + pad;
                    w.width = (usable.width - 2 * pad).max(MIN_WINDOW_WIDTH);
                    w.height = (usable.height - 2 * pad).max(MIN_WINDOW_HEIGHT);
                    self.runtime.set_toplevel_size(id, w.width, w.height);
                    self.runtime.set_toplevel_position(id, w.x, w.y);
                }
                self.sync_window_borders(id);
            }
        }
    }

    /// Arrange `wlr-layer-shell` surfaces on `output_id` and update its usable work area.
    pub fn arrange_layers_for_output(&mut self, output_id: wlr::OutputId) {
        let Some(full) = self.outputs.get(&output_id).map(|o| o.layout_box) else {
            return;
        };
        if full.empty() {
            return;
        }
        let mut usable = full;

        let layer_ids: Vec<wlr::LayerSurfaceId> = self
            .layers
            .values()
            .filter(|l| l.output == Some(output_id))
            .map(|l| l.id)
            .collect();

        for lid in layer_ids {
            let Some(rec) = self.layers.get_mut(&lid) else {
                continue;
            };
            let area = if rec.exclusive_zone < 0 { full } else { usable };
            let m = rec.margin;

            let avail_w = (area.width - m.left - m.right).max(1);
            let avail_h = (area.height - m.top - m.bottom).max(1);

            const MAX_DIM: u32 = i32::MAX as u32 / 2;
            let width = if rec.desired_size.0 == 0 && rec.anchor.left && rec.anchor.right {
                avail_w as u32
            } else if rec.desired_size.0 == 0 {
                avail_w.min(640) as u32
            } else {
                rec.desired_size.0.clamp(1, MAX_DIM)
            };

            let height = if rec.desired_size.1 == 0 && rec.anchor.top && rec.anchor.bottom {
                avail_h as u32
            } else if rec.desired_size.1 == 0 {
                avail_h.min(36) as u32
            } else {
                rec.desired_size.1.clamp(1, MAX_DIM)
            };

            let x = if rec.anchor.left {
                area.x + m.left
            } else if rec.anchor.right {
                area.x + area.width - m.right - width as i32
            } else {
                area.x + (area.width - width as i32) / 2
            };

            let y = if rec.anchor.top {
                area.y + m.top
            } else if rec.anchor.bottom {
                area.y + area.height - m.bottom - height as i32
            } else {
                area.y + (area.height - height as i32) / 2
            };

            rec.configured_size = (width, height);
            self.runtime.configure_layer_surface(lid, width, height);
            self.runtime.set_layer_surface_position(lid, x, y);

            // Reserve exclusive zone for docked bars/panels.
            if rec.exclusive_zone > 0 {
                let ez = rec.exclusive_zone;
                if rec.anchor.top && !rec.anchor.bottom {
                    usable.y += ez;
                    usable.height = (usable.height - ez).max(1);
                } else if rec.anchor.bottom && !rec.anchor.top {
                    usable.height = (usable.height - ez).max(1);
                } else if rec.anchor.left && !rec.anchor.right {
                    usable.x += ez;
                    usable.width = (usable.width - ez).max(1);
                } else if rec.anchor.right && !rec.anchor.left {
                    usable.width = (usable.width - ez).max(1);
                }
            }
        }

        if let Some(out) = self.outputs.get_mut(&output_id) {
            out.usable_box = usable;
        }
    }

    /// Unconstrain an `xdg_popup` within its root parent's output box.
    fn place_popup(&self, popup: &wlr::Popup<'_>) {
        let Some(root) = popup.parent().root(&self.runtime) else {
            return;
        };
        let (parent_x, parent_y, out_box) = match root {
            wlr::PopupParent::Toplevel(tid) => {
                let (px, py) = self
                    .windows
                    .get(&tid)
                    .map(|w| (w.x, w.y))
                    .unwrap_or((0, 0));
                let (full, _) = self.output_boxes_for_window(tid);
                (px, py, full)
            }
            wlr::PopupParent::Layer(lid) => {
                let out_box = self
                    .layers
                    .get(&lid)
                    .and_then(|l| l.output)
                    .and_then(|oid| self.outputs.get(&oid))
                    .map(|o| o.layout_box)
                    .unwrap_or_else(|| self.active_output_box());
                (out_box.x, out_box.y, out_box)
            }
            wlr::PopupParent::Popup(_) => return,
        };

        // Constraint box must be in the root parent surface's local coordinates.
        let constraint = wlr::Box2D::new(
            out_box.x - parent_x,
            out_box.y - parent_y,
            out_box.width,
            out_box.height,
        );
        self.runtime.configure_popup(popup.id(), &constraint);
    }
}

fn resize_cursor_shape(edges: wlr::Edges) -> wlr::CursorShape {
    match (edges.top, edges.bottom, edges.left, edges.right) {
        (true, false, true, false) => wlr::CursorShape::NwResize,
        (true, false, false, true) => wlr::CursorShape::NeResize,
        (false, true, true, false) => wlr::CursorShape::SwResize,
        (false, true, false, true) => wlr::CursorShape::SeResize,
        (true, false, false, false) => wlr::CursorShape::NResize,
        (false, true, false, false) => wlr::CursorShape::SResize,
        (false, false, true, false) => wlr::CursorShape::WResize,
        (false, false, false, true) => wlr::CursorShape::EResize,
        _ => wlr::CursorShape::AllResize,
    }
}

impl wlr::ToplevelHandler for Compositor {
    fn new_toplevel(&mut self, toplevel: &wlr::Toplevel<'_>) {
        let id = toplevel.id();
        let usable = self.active_usable_box();
        let default_w = (usable.width * 2 / 3).clamp(MIN_WINDOW_WIDTH, 1100);
        let default_h = (usable.height * 3 / 4).clamp(MIN_WINDOW_HEIGHT, 760);

        let step = (self.cascade_step % 8) * 32;
        self.cascade_step = self.cascade_step.wrapping_add(1);

        let x = usable.x + 36 + step;
        let y = usable.y + 36 + step;

        let title = toplevel.title().unwrap_or_default();
        let app_id = toplevel.app_id().unwrap_or_default();

        self.windows.insert(
            id,
            WindowRecord {
                title: title.clone(),
                app_id: app_id.clone(),
                x,
                y,
                width: default_w,
                height: default_h,
                restore_box: None,
                maximized: false,
                fullscreen: false,
                tiled: wlr::Edges::default(),
                mapped: false,
                borders: None,
            },
        );

        eprintln!("[wm] new toplevel {id:?} app_id='{app_id}' title='{title}'");
    }

    fn initial_commit(&mut self, toplevel: &wlr::Toplevel<'_>) {
        let id = toplevel.id();
        let usable = self.active_usable_box();
        let req = toplevel.requested();

        self.runtime.set_toplevel_wm_capabilities(
            id,
            wlr::WmCapabilities::MAXIMIZE | wlr::WmCapabilities::FULLSCREEN,
        );
        self.runtime
            .set_toplevel_bounds(id, usable.width, usable.height);

        if req.fullscreen {
            self.set_window_fullscreen(id, true);
        } else if req.maximized {
            self.set_window_maximized(id, true);
        } else if let Some(win) = self.windows.get(&id) {
            self.runtime.set_toplevel_size(id, win.width, win.height);
        }

        self.runtime.set_toplevel_activated(id, true);
    }

    fn mapped(&mut self, toplevel: &wlr::Toplevel<'_>) {
        let id = toplevel.id();
        let geom = toplevel.window_geometry();
        let cur = toplevel.current_size();
        let actual_w = if geom.width > 0 { geom.width } else { cur.0 };
        let actual_h = if geom.height > 0 { geom.height } else { cur.1 };

        let pos = if let Some(win) = self.windows.get_mut(&id) {
            win.mapped = true;
            if actual_w > 0 && actual_h > 0 {
                win.width = actual_w;
                win.height = actual_h;
            }
            if let Some(t) = toplevel.title() {
                win.title = t;
            }
            if let Some(a) = toplevel.app_id() {
                win.app_id = a;
            }
            Some((win.x, win.y))
        } else {
            None
        };

        if let Some((x, y)) = pos {
            self.runtime.set_toplevel_position(id, x, y);
        }
        self.ensure_borders(id);
        self.focus_toplevel(id);
        eprintln!("[wm] mapped {id:?} title={:?}", toplevel.title());
    }

    fn surface_committed(&mut self, surface: &wlr::Surface<'_>) {
        let Some(tl) = wlr::Toplevel::from_surface(surface) else {
            return;
        };
        let id = tl.id();
        let geom = tl.window_geometry();
        let (cw, ch) = if geom.width > 0 && geom.height > 0 {
            (geom.width, geom.height)
        } else {
            tl.current_size()
        };
        if cw <= 0 || ch <= 0 {
            return;
        }
        let changed = if let Some(win) = self.windows.get_mut(&id) {
            if win.width != cw || win.height != ch {
                win.width = cw;
                win.height = ch;
                true
            } else {
                false
            }
        } else {
            false
        };
        if changed {
            self.sync_window_borders(id);
        }
    }

    fn title_changed(&mut self, toplevel: &wlr::Toplevel<'_>) {
        if let Some(win) = self.windows.get_mut(&toplevel.id()) {
            win.title = toplevel.title().unwrap_or_default();
        }
    }

    fn unmapped(&mut self, id: wlr::ToplevelId) {
        if let Some(win) = self.windows.get_mut(&id) {
            win.mapped = false;
        }
        self.sync_window_borders(id);
        self.focus_order.retain(|&wid| wid != id);

        match self.grab {
            GrabMode::Move { id: gid, .. } | GrabMode::Resize { id: gid, .. } if gid == id => {
                self.end_grab();
            }
            _ => {}
        }

        if self.focused == Some(id) {
            self.focused = None;
            if let Some(&next) = self.focus_order.last() {
                self.focus_toplevel(next);
            } else {
                self.runtime.clear_keyboard_focus();
            }
        }
    }

    fn toplevel_destroyed(&mut self, id: wlr::ToplevelId) {
        self.unmapped(id);
        self.windows.remove(&id);
        eprintln!("[wm] destroyed {id:?}");
    }

    fn request_maximize(&mut self, toplevel: &wlr::Toplevel<'_>, maximize: bool) {
        self.set_window_maximized(toplevel.id(), maximize);
    }

    fn request_fullscreen(&mut self, toplevel: &wlr::Toplevel<'_>, fullscreen: bool) {
        self.set_window_fullscreen(toplevel.id(), fullscreen);
    }

    fn request_move(&mut self, id: wlr::ToplevelId) {
        if self.pointer_buttons_down > 0 {
            self.focus_toplevel(id);
            self.begin_move(id);
        }
    }

    fn request_resize(&mut self, id: wlr::ToplevelId, edges: wlr::Edges) {
        if self.pointer_buttons_down > 0 {
            self.focus_toplevel(id);
            self.begin_resize(id, edges);
        }
    }

    fn request_decoration_mode(
        &mut self,
        id: wlr::ToplevelId,
        preference: Option<wlr::DecorationMode>,
    ) {
        let mode = if self.config.prefer_csd {
            preference.unwrap_or(wlr::DecorationMode::ClientSide)
        } else {
            wlr::DecorationMode::ServerSide
        };
        self.runtime.set_decoration_mode(id, mode);
    }

    fn new_popup(&mut self, popup: &wlr::Popup<'_>) {
        self.place_popup(popup);
    }

    fn popup_initial_commit(&mut self, popup: &wlr::Popup<'_>) {
        self.place_popup(popup);
    }

    fn popup_reposition(&mut self, popup: &wlr::Popup<'_>) {
        self.place_popup(popup);
    }

    fn new_layer_surface(&mut self, surface: &wlr::LayerSurface<'_>) {
        let id = surface.id();
        let output = surface.output_id().or_else(|| self.active_output_id());
        if surface.output_id().is_none()
            && let Some(oid) = output
        {
            self.runtime.set_layer_surface_output(id, oid);
        }

        self.layers.insert(
            id,
            LayerRecord {
                id,
                output,
                layer: surface.layer(),
                anchor: surface.anchor(),
                exclusive_zone: surface.exclusive_zone(),
                margin: surface.margin(),
                desired_size: surface.desired_size(),
                configured_size: (0, 0),
                wants_keyboard: false,
                mapped: false,
            },
        );

        if let Some(oid) = output {
            self.arrange_layers_for_output(oid);
        }
    }

    fn layer_surface_commit(&mut self, surface: &wlr::LayerSurface<'_>) {
        let id = surface.id();
        let output = if let Some(rec) = self.layers.get_mut(&id) {
            rec.layer = surface.layer();
            rec.anchor = surface.anchor();
            rec.exclusive_zone = surface.exclusive_zone();
            rec.margin = surface.margin();
            rec.desired_size = surface.desired_size();
            rec.wants_keyboard = surface.keyboard_interactive();
            rec.output
        } else {
            None
        };
        if let Some(oid) = output {
            self.arrange_layers_for_output(oid);
            self.reflow_managed_windows_for_output(oid);
        }
    }

    fn layer_surface_mapped(&mut self, id: wlr::LayerSurfaceId) {
        let wants_kb = if let Some(rec) = self.layers.get_mut(&id) {
            rec.mapped = true;
            rec.wants_keyboard
        } else {
            false
        };
        if wants_kb {
            let _ = self.runtime.focus_layer_keyboard(id);
        }
    }

    fn layer_surface_unmapped(&mut self, id: wlr::LayerSurfaceId) {
        let output = if let Some(rec) = self.layers.get_mut(&id) {
            rec.mapped = false;
            rec.output
        } else {
            None
        };
        if let Some(oid) = output {
            self.arrange_layers_for_output(oid);
            self.reflow_managed_windows_for_output(oid);
        }
        if let Some(focused) = self.focused {
            let _ = self.runtime.focus_toplevel_keyboard(focused);
        }
    }

    fn layer_surface_destroyed(&mut self, id: wlr::LayerSurfaceId) {
        let output = self.layers.remove(&id).and_then(|l| l.output);
        if let Some(oid) = output {
            self.arrange_layers_for_output(oid);
            self.reflow_managed_windows_for_output(oid);
        }
    }

    fn xwayland_ready(&mut self, display_name: Option<&str>) {
        if let Some(name) = display_name {
            self.xwayland_display = Some(name.to_string());
            eprintln!("[xwayland] ready on DISPLAY={name}");
        }
    }

    fn xwayland_surface_mapped(&mut self, surface: &wlr::XwaylandSurface<'_>) {
        let id = surface.id();
        self.runtime.raise_xwayland_surface(id);
        self.runtime.activate_xwayland_surface(id, true);
        let _ = self.runtime.focus_xwayland_surface_keyboard(id);
    }

    fn xwayland_request_configure(&mut self, id: wlr::XwaylandSurfaceId, geometry: wlr::Box2D) {
        self.runtime.configure_xwayland_surface(id, geometry);
    }
}
