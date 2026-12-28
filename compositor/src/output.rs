use std::ffi::CString;
use crate::state::{Compositor, DESKTOP_BG, OutputBackdrop, OutputKind, OutputRecord};

impl Compositor {
    /// Detect which backend produced this output.
    fn classify_output(output: &wlr::Output<'_>) -> OutputKind {
        if output.is_drm() {
            OutputKind::Drm
        } else if output.is_wl() {
            OutputKind::Wayland
        } else if output.is_headless() {
            OutputKind::Headless
        } else {
            OutputKind::Other
        }
    }

    /// Ensure the background wallpaper for `id` matches its layout box.
    ///
    /// Uses the tiled PNG image (`resources/tiledbackground.png` or `--background`)
    /// when loaded, falling back to a solid slate rectangle otherwise.
    pub fn sync_output_backdrop(&mut self, id: wlr::OutputId) {
        let Some(b) = self.outputs.get(&id).map(|r| r.layout_box) else {
            return;
        };
        if b.empty() {
            return;
        }

        if let Some(ref tile) = self.wallpaper_tile {
            // Fast path: output moved without changing dimensions.
            if let Some(OutputBackdrop::TiledBuffer { id: buf_id, size }) =
                self.outputs.get(&id).map(|r| &r.backdrop)
                && *size == (b.width, b.height)
            {
                let _ = self.runtime.set_buffer_position(*buf_id, b.x, b.y);
                return;
            }

            let pixels = tile.tile_for_rect(b.x, b.y, b.width, b.height);
            if let Some(buf_id) =
                self.runtime
                    .add_buffer_in_band(wlr::Band::Background, b.width, b.height, &pixels)
            {
                let _ = self.runtime.set_buffer_position(buf_id, b.x, b.y);
                if let Some(node) = self.runtime.buffer_node(buf_id) {
                    let _ = self.runtime.lower_node_to_bottom(node);
                }

                let old = self.outputs.get_mut(&id).map(|rec| {
                    std::mem::replace(
                        &mut rec.backdrop,
                        OutputBackdrop::TiledBuffer {
                            id: buf_id,
                            size: (b.width, b.height),
                        },
                    )
                });
                if let Some(old) = old {
                    self.destroy_backdrop(old);
                }
                return;
            }
        }

        let Some(rec) = self.outputs.get_mut(&id) else {
            return;
        };
        match rec.backdrop {
            OutputBackdrop::Solid(node) => {
                let _ = self.runtime.set_node_position(node, b.x, b.y);
                let _ = self.runtime.set_node_rect_size(node, b.width, b.height);
            }
            _ => {
                if let Some(bg_band) = self.runtime.band_node(wlr::Band::Background)
                    && let Some(node) =
                        self.runtime
                            .create_rect(bg_band, b.width, b.height, DESKTOP_BG)
                {
                    let _ = self.runtime.set_node_position(node, b.x, b.y);
                    let _ = self.runtime.lower_node_to_bottom(node);
                    let old = std::mem::replace(&mut rec.backdrop, OutputBackdrop::Solid(node));
                    self.destroy_backdrop(old);
                }
            }
        }
    }

    fn destroy_backdrop(&self, backdrop: OutputBackdrop) {
        match backdrop {
            OutputBackdrop::None => {}
            OutputBackdrop::Solid(node) => {
                let _ = self.runtime.destroy_node(node);
            }
            OutputBackdrop::TiledBuffer { id, .. } => {
                let _ = self.runtime.remove_buffer(id);
            }
        }
    }

    /// Enable a DRM/KMS output using its preferred mode (falling back to listed
    /// modes), then apply any CLI-requested resolution, scale, or transform.
    pub fn enable_drm_output(&self, output: &wlr::Output<'_>) -> Result<(), String> {
        let name = output.name().unwrap_or_else(|| format!("{:?}", output.id()));
        if let Err(err) = output.enable_with_preferred_mode() {
            eprintln!("[output] DRM {name}: preferred mode failed ({err}); trying listed modes");
            let mut enabled = false;
            for mode in output.modes() {
                let mut state = output.state();
                state.set_enabled(true);
                state.set_custom_mode(mode.width, mode.height, mode.refresh_mhz);
                if state.commit().is_ok() {
                    enabled = true;
                    break;
                }
            }
            if !enabled {
                return Err(format!("failed to enable {name} (DRM/KMS) with any mode"));
            }
        }

        let modes = output.modes();
        if let Some((req_w, req_h)) = self.config.requested_size() {
            let chosen_refresh = modes
                .iter()
                .filter(|m| m.width == req_w && m.height == req_h)
                .map(|m| m.refresh_mhz)
                .max()
                .unwrap_or(self.config.refresh_mhz);
            if let Err(err) = output.set_mode(req_w, req_h, chosen_refresh) {
                eprintln!(
                    "[output] DRM {name}: requested mode {req_w}x{req_h} rejected ({err}); keeping preferred mode"
                );
            }
        }
        if let Some(scale) = self.config.scale
            && let Err(err) = output.set_scale(scale)
        {
            eprintln!("[output] {name}: failed to set scale {scale}: {err}");
        }
        if let Some(transform) = self.config.transform
            && let Err(err) = output.set_transform(transform)
        {
            eprintln!("[output] {name}: failed to set transform {transform:?}: {err}");
        }
        Ok(())
    }

    /// Recompute layout boxes, backdrops, layer-shell exclusive zones, and
    /// maximized/fullscreen windows across all known outputs.
    pub fn refresh_output_geometry(&mut self, output_id: wlr::OutputId) {
        if let Some(raw_box) = self.runtime.output_layout_box(output_id) {
            let layout_box = wlr::Box2D::from(raw_box);
            if let Some(rec) = self.outputs.get_mut(&output_id) {
                rec.layout_box = layout_box;
                rec.usable_box = layout_box;
            }
            self.sync_output_backdrop(output_id);
            self.arrange_layers_for_output(output_id);
            self.reflow_managed_windows_for_output(output_id);
        }
    }
}

impl wlr::OutputHandler for Compositor {
    fn new_output(&mut self, output: &wlr::Output<'_>) {
        let id = output.id();
        let name = output.name().unwrap_or_else(|| format!("output-{id:?}"));
        let kind = Self::classify_output(output);

        // Step 1: Initialize the output's renderer/allocator and attach it to
        // the output layout & scene graph BEFORE committing any mode state.
        //
        // Per `wlr/types/wlr_output.h`, `wlr_output_init_render` MUST be called
        // prior to `wlr_output_commit_state`: on DRM/KMS bare-metal outputs,
        // enabling a connector requires wlroots to allocate an initial modeset
        // framebuffer ("Attaching empty buffer to output for modeset"), which
        // fails if `output->allocator` / `output->renderer` are still NULL —
        // leaving the TTY frozen on the console screen.
        if let Err(err) = self.runtime.init_output(output) {
            eprintln!("[output] init_output failed for {name}: {err}");
            return;
        }

        // Step 2: Enable the output with the appropriate mode for its backend.
        //
        // - DRM/KMS outputs advertise fixed monitor modes; prefer the native
        //   preferred mode via `enable_with_preferred_mode()`, falling back to
        //   listed modes if rejected, and only overriding if `--width`/`--height`
        //   were explicitly requested.
        // - Wayland nested and headless outputs have no fixed mode list; stage
        //   enabled + custom size (default 1280x720) in a single atomic commit.
        match kind {
            OutputKind::Drm => {
                if let Err(err) = self.enable_drm_output(output) {
                    eprintln!("[output] {err}");
                    return;
                }
            }
            OutputKind::Wayland | OutputKind::Headless | OutputKind::Other => {
                let (w, h) = self.config.requested_size().unwrap_or((720, 1280));
                let mut state = output.state();
                state.set_enabled(true);
                state.set_custom_mode(w, h, self.config.refresh_mhz);
                if let Some(scale) = self.config.scale {
                    state.set_scale(scale);
                }
                if let Some(transform) = self.config.transform {
                    state.set_transform(transform);
                }
                if let Err(err) = state.commit() {
                    eprintln!(
                        "[output] {} {name}: atomic commit {w}x{h} failed ({err}); falling back to enable_with_preferred_mode",
                        kind.label()
                    );
                    if let Err(err2) = output.enable_with_preferred_mode() {
                        eprintln!("[output] failed to enable {name}: {err2}");
                        return;
                    }
                }
            }
        }

        let layout_box = self
            .runtime
            .output_layout_box(id)
            .map(wlr::Box2D::from)
            .unwrap_or_else(|| {
                let (w, h) = output.effective_resolution();
                wlr::Box2D::new(0, 0, w, h)
            });

        self.outputs.insert(
            id,
            OutputRecord {
                name: name.clone(),
                kind,
                layout_box,
                usable_box: layout_box,
                backdrop: OutputBackdrop::None,
            },
        );
        if !self.output_order.contains(&id) {
            self.output_order.push(id);
        }

        self.sync_output_backdrop(id);
        self.arrange_layers_for_output(id);
        self.runtime.update_output_manager_state();
        self.runtime.set_cursor_shape(wlr::CursorShape::Default);

        // Step 3: Kick off rendering for the newly enabled output.
        //
        // - On a nested Wayland backend (`wlr_wl_output`), the earlier mode
        //   commit had no buffer attached yet, so the host compositor (e.g.
        //   KWin/GNOME) keeps the xdg_toplevel unmapped and withholds
        //   `wl_surface.frame` callbacks until a real buffer is committed.
        //   Committing immediately renders the wallpaper and maps the window.
        // - On DRM/KMS, the modeset commit just ran (and may have a pageflip
        //   in flight), so scheduling a frame lets the DRM backend deliver
        //   `OutputHandler::frame` as soon as the CRTC is ready to scan out.
        match kind {
            OutputKind::Wayland => {
                if let Err(err) = self.runtime.commit_output(output) {
                    eprintln!(
                        "[output] initial frame commit for {name} deferred ({err}); scheduling frame"
                    );
                    output.schedule_frame();
                }
            }
            _ => {
                output.schedule_frame();
            }
        }

        let (ew, eh) = output.effective_resolution();
        eprintln!(
            "[output] enabled {name} ({}) at {}x{} layout=({}, {}, {}x{})",
            kind.label(),
            ew,
            eh,
            layout_box.x,
            layout_box.y,
            layout_box.width,
            layout_box.height
        );
    }

    fn frame(&mut self, output: &wlr::Output<'_>) {
        let (keep_animating, enter_sleep) = self.advance_crt_before_commit(output.id());
        let _ = self.runtime.commit_output(output);
        if enter_sleep {
            self.finish_sleep();
        } else if keep_animating {
            output.schedule_frame();
        }
    }

    fn output_committed(
        &mut self,
        output: &wlr::Output<'_>,
        fields: wlr::CommittedFields,
        _when: std::time::Duration,
    ) {
        if fields.contains(wlr::CommittedFields::MODE)
            || fields.contains(wlr::CommittedFields::SCALE)
            || fields.contains(wlr::CommittedFields::TRANSFORM)
            || fields.contains(wlr::CommittedFields::ENABLED)
        {
            self.refresh_output_geometry(output.id());
        }
    }

    fn output_configuration_applied(&mut self, heads: Vec<wlr::AppliedHead>) {
        let ids: Vec<wlr::OutputId> = self.output_order.clone();
        for id in ids {
            self.refresh_output_geometry(id);
        }
        // Required by `wlr` after `output_configuration_applied` so bound
        // `wlr-output-management` clients observe the updated layout & serial.
        self.runtime.update_output_manager_state();
        eprintln!(
            "[output] applied wlr-output-management configuration ({} head(s))",
            heads.len()
        );
    }

    fn output_power_mode_requested(&mut self, output_id: wlr::OutputId, mode: wlr::PowerMode) {
        let Some(output) = self.runtime.output(output_id) else {
            return;
        };
        match mode {
            wlr::PowerMode::On => {
                let _ = output.enable_with_preferred_mode();
                output.schedule_frame();
            }
            wlr::PowerMode::Off => {
                let _ = output.disable();
            }
            _ => {}
        }
        self.runtime.update_output_manager_state();
    }

    fn destroyed(&mut self, id: wlr::OutputId) {
        self.crt.remove_output(&self.runtime, id);
        if let Some(rec) = self.outputs.remove(&id) {
            self.destroy_backdrop(rec.backdrop);
            eprintln!("[output] removed {} ({})", rec.name, rec.kind.label());
        }
        self.output_order.retain(|&oid| oid != id);
        self.runtime.update_output_manager_state();

        // In Wayland nested desktop mode, closing the last host output window
        // exits the nested compositor cleanly.
        if self.resolved_backend == crate::config::ResolvedBackend::Wayland
            && self.outputs.is_empty()
        {
            eprintln!("[compositor] nested Wayland window closed; exiting");
            self.quit = true;
        }
    }
}
