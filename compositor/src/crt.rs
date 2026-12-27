use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::state::{Compositor, OutputKind};

/// Duration of the retro CRT turn-off animation.
pub const CRT_OFF_DURATION: Duration = Duration::from_millis(460);
/// Duration of the reverse CRT warm-up animation on wake.
pub const CRT_ON_DURATION: Duration = Duration::from_millis(300);

/// Display power / CRT animation state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayPower {
    /// Displays are on and operating normally.
    Awake,
    /// Playing the CRT turn-off collapse animation before sleeping.
    TurningOff { started_at: Instant },
    /// Displays are asleep (DRM outputs DPMS-off; nested outputs pitch black).
    Sleeping,
    /// Playing the CRT warm-up reveal animation after waking.
    Waking { started_at: Instant },
}

impl DisplayPower {
    pub fn is_awake(self) -> bool {
        matches!(self, DisplayPower::Awake)
    }
}

/// Per-output overlay scene nodes used to render the CRT shutter & phosphor beam.
#[derive(Debug, Clone, Copy)]
pub struct CrtOverlayNodes {
    pub container: wlr::NodeId,
    pub top_shutter: wlr::NodeId,
    pub bottom_shutter: wlr::NodeId,
    pub veil: wlr::NodeId,
    pub beam_halo: wlr::NodeId,
    pub beam_core: wlr::NodeId,
}

/// Computed rectangle + premultiplied RGBA color for one animation layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerRect {
    pub enabled: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub color: [f32; 4],
}

impl LayerRect {
    const HIDDEN: Self = Self {
        enabled: false,
        x: 0,
        y: 0,
        width: 1,
        height: 1,
        color: [0.0, 0.0, 0.0, 0.0],
    };

    fn visible(x: i32, y: i32, width: i32, height: i32, color: [f32; 4]) -> Self {
        if width <= 0 || height <= 0 || color[3] <= 0.001 {
            return Self::HIDDEN;
        }
        Self {
            enabled: true,
            x,
            y,
            width,
            height,
            color,
        }
    }
}

/// Complete visual frame for one output during the CRT animation or sleep state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrtFrame {
    pub top_shutter: LayerRect,
    pub bottom_shutter: LayerRect,
    pub veil: LayerRect,
    pub beam_halo: LayerRect,
    pub beam_core: LayerRect,
}

const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

#[inline]
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

#[inline]
fn ease_in_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

#[inline]
fn ease_in_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

#[inline]
fn ease_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

#[inline]
fn premul_white(alpha: f32) -> [f32; 4] {
    let a = alpha.clamp(0.0, 1.0);
    [a, a, a, a]
}

#[inline]
fn premul_phosphor_halo(alpha: f32) -> [f32; 4] {
    let a = alpha.clamp(0.0, 1.0);
    // Cool phosphor cyan-white outer glow, premultiplied.
    [0.72 * a, 0.90 * a, a, a]
}

/// Pure-black sleeping frame covering the output.
pub fn compute_sleep_frame(width: i32, height: i32) -> CrtFrame {
    CrtFrame {
        top_shutter: LayerRect::visible(0, 0, width, height, BLACK),
        bottom_shutter: LayerRect::HIDDEN,
        veil: LayerRect::HIDDEN,
        beam_halo: LayerRect::HIDDEN,
        beam_core: LayerRect::HIDDEN,
    }
}

/// Compute CRT turn-off frame for normalized progress `t` in `0.0..=1.0`.
///
/// - `0.00..0.52`: vertical collapse into a bright horizontal scanline
/// - `0.52..0.82`: horizontal collapse of the scanline into a glowing center dot
/// - `0.82..1.00`: exponential phosphor afterglow fade to pure black
pub fn compute_turn_off_frame(width: i32, height: i32, t: f64) -> CrtFrame {
    let w = width.max(1);
    let h = height.max(1);
    let t = t.clamp(0.0, 1.0);
    let cx = w / 2;
    let cy = h / 2;

    if t < 0.52 {
        let p = ease_in_out_cubic(t / 0.52);
        let slit_h = lerp(h as f64, 4.0, p).round().clamp(3.0, h as f64) as i32;
        let top_h = ((h - slit_h) / 2).max(0);
        let bot_y = top_h + slit_h;
        let bot_h = (h - bot_y).max(0);

        // Brighten the squishing image like a concentrating CRT electron beam.
        let flash_alpha = (p.powf(2.2) * 0.88) as f32;

        let halo = if p > 0.42 {
            let hp = ((p - 0.42) / 0.58).clamp(0.0, 1.0);
            let halo_h = lerp(22.0, 12.0, hp).round() as i32;
            LayerRect::visible(
                0,
                cy - halo_h / 2,
                w,
                halo_h,
                premul_phosphor_halo((hp * 0.45) as f32),
            )
        } else {
            LayerRect::HIDDEN
        };

        let core = if p > 0.62 {
            let cp = ((p - 0.62) / 0.38).clamp(0.0, 1.0);
            LayerRect::visible(0, cy - 2, w, 4, premul_white((cp * 0.95) as f32))
        } else {
            LayerRect::HIDDEN
        };

        CrtFrame {
            top_shutter: LayerRect::visible(0, 0, w, top_h, BLACK),
            bottom_shutter: LayerRect::visible(0, bot_y, w, bot_h, BLACK),
            veil: LayerRect::visible(0, top_h, w, slit_h, premul_white(flash_alpha)),
            beam_halo: halo,
            beam_core: core,
        }
    } else if t < 0.82 {
        let p = ease_in_cubic((t - 0.52) / 0.30);
        let beam_w = lerp(w as f64, 6.0, p).round().clamp(4.0, w as f64) as i32;
        let beam_h = lerp(4.0, 6.0, p).round() as i32;
        let halo_w = (beam_w + 18).min(w);
        let halo_h = lerp(12.0, 16.0, p).round() as i32;

        CrtFrame {
            top_shutter: LayerRect::visible(0, 0, w, h, BLACK),
            bottom_shutter: LayerRect::HIDDEN,
            veil: LayerRect::HIDDEN,
            beam_halo: LayerRect::visible(
                cx - halo_w / 2,
                cy - halo_h / 2,
                halo_w,
                halo_h,
                premul_phosphor_halo(0.48),
            ),
            beam_core: LayerRect::visible(
                cx - beam_w / 2,
                cy - beam_h / 2,
                beam_w,
                beam_h,
                premul_white(1.0),
            ),
        }
    } else {
        let p = ((t - 0.82) / 0.18).clamp(0.0, 1.0);
        let alpha = (1.0 - p).powf(1.8) as f32;
        let dot = lerp(6.0, 2.0, p).round().max(1.0) as i32;
        let halo = lerp(16.0, 4.0, p).round().max(1.0) as i32;

        CrtFrame {
            top_shutter: LayerRect::visible(0, 0, w, h, BLACK),
            bottom_shutter: LayerRect::HIDDEN,
            veil: LayerRect::HIDDEN,
            beam_halo: LayerRect::visible(
                cx - halo / 2,
                cy - halo / 2,
                halo,
                halo,
                premul_phosphor_halo(alpha * 0.55),
            ),
            beam_core: LayerRect::visible(
                cx - dot / 2,
                cy - dot / 2,
                dot,
                dot,
                premul_white(alpha),
            ),
        }
    }
}

/// Compute reverse CRT warm-up frame on wake for normalized progress `t` in `0.0..=1.0`.
///
/// - `0.00..0.35`: center phosphor dot ignites and expands horizontally into a scanline
/// - `0.35..1.00`: shutters open vertically as the flash fades to reveal the desktop
pub fn compute_turn_on_frame(width: i32, height: i32, t: f64) -> CrtFrame {
    let w = width.max(1);
    let h = height.max(1);
    let t = t.clamp(0.0, 1.0);
    let cx = w / 2;
    let cy = h / 2;

    if t < 0.35 {
        let p = ease_out_cubic(t / 0.35);
        let beam_w = lerp(6.0, w as f64, p).round().clamp(4.0, w as f64) as i32;
        let beam_h = lerp(6.0, 4.0, p).round() as i32;
        let halo_w = (beam_w + 18).min(w);
        let halo_h = lerp(14.0, 12.0, p).round() as i32;
        let intensity = (0.35 + 0.65 * p) as f32;

        CrtFrame {
            top_shutter: LayerRect::visible(0, 0, w, h, BLACK),
            bottom_shutter: LayerRect::HIDDEN,
            veil: LayerRect::HIDDEN,
            beam_halo: LayerRect::visible(
                cx - halo_w / 2,
                cy - halo_h / 2,
                halo_w,
                halo_h,
                premul_phosphor_halo(0.45 * intensity),
            ),
            beam_core: LayerRect::visible(
                cx - beam_w / 2,
                cy - beam_h / 2,
                beam_w,
                beam_h,
                premul_white(intensity),
            ),
        }
    } else {
        let p = ease_out_cubic((t - 0.35) / 0.65);
        let slit_h = lerp(4.0, h as f64, p).round().clamp(4.0, h as f64) as i32;
        let top_h = ((h - slit_h) / 2).max(0);
        let bot_y = top_h + slit_h;
        let bot_h = (h - bot_y).max(0);

        let flash_alpha = ((1.0 - p).powf(2.0) * 0.72) as f32;
        let core_alpha = ((1.0 - p * 3.0).clamp(0.0, 1.0)) as f32;

        CrtFrame {
            top_shutter: LayerRect::visible(0, 0, w, top_h, BLACK),
            bottom_shutter: LayerRect::visible(0, bot_y, w, bot_h, BLACK),
            veil: LayerRect::visible(0, top_h, w, slit_h, premul_white(flash_alpha)),
            beam_halo: LayerRect::HIDDEN,
            beam_core: LayerRect::visible(0, cy - 2, w, 4, premul_white(core_alpha)),
        }
    }
}

/// Manages per-output overlay nodes for the CRT sleep/wake animation.
#[derive(Default)]
pub struct CrtAnimator {
    overlays: HashMap<wlr::OutputId, CrtOverlayNodes>,
}

impl CrtAnimator {
    fn ensure_overlay(
        &mut self,
        runtime: &wlr::Runtime,
        output_id: wlr::OutputId,
        layout_box: wlr::Box2D,
    ) -> Option<CrtOverlayNodes> {
        if let Some(&nodes) = self.overlays.get(&output_id) {
            let _ = runtime.set_node_position(nodes.container, layout_box.x, layout_box.y);
            let _ = runtime.raise_node_to_top(nodes.container);
            return Some(nodes);
        }

        let overlay_band = runtime.band_node(wlr::Band::Overlay)?;
        let container = runtime.create_tree_under(overlay_band)?;
        let _ = runtime.set_node_position(container, layout_box.x, layout_box.y);
        let _ = runtime.raise_node_to_top(container);

        // Created in bottom-to-top stacking order within the container.
        let top_shutter = runtime.create_rect(container, 1, 1, BLACK)?;
        let bottom_shutter = runtime.create_rect(container, 1, 1, BLACK)?;
        let veil = runtime.create_rect(container, 1, 1, [0.0, 0.0, 0.0, 0.0])?;
        let beam_halo = runtime.create_rect(container, 1, 1, [0.0, 0.0, 0.0, 0.0])?;
        let beam_core = runtime.create_rect(container, 1, 1, [0.0, 0.0, 0.0, 0.0])?;

        let nodes = CrtOverlayNodes {
            container,
            top_shutter,
            bottom_shutter,
            veil,
            beam_halo,
            beam_core,
        };
        self.overlays.insert(output_id, nodes);
        Some(nodes)
    }

    pub fn remove_output(&mut self, runtime: &wlr::Runtime, output_id: wlr::OutputId) {
        if let Some(nodes) = self.overlays.remove(&output_id) {
            let _ = runtime.destroy_node(nodes.container);
        }
    }

    pub fn clear_all(&mut self, runtime: &wlr::Runtime) {
        for (_, nodes) in self.overlays.drain() {
            let _ = runtime.destroy_node(nodes.container);
        }
    }

    fn apply_layer(runtime: &wlr::Runtime, node: wlr::NodeId, layer: LayerRect) {
        let _ = runtime.set_node_enabled(node, layer.enabled);
        if layer.enabled {
            let _ = runtime.set_node_position(node, layer.x, layer.y);
            let _ = runtime.set_node_rect_size(node, layer.width, layer.height);
            let _ = runtime.set_node_rect_color(node, layer.color);
        }
    }

    pub fn apply_frame(
        &mut self,
        runtime: &wlr::Runtime,
        output_id: wlr::OutputId,
        layout_box: wlr::Box2D,
        frame: CrtFrame,
    ) {
        let Some(nodes) = self.ensure_overlay(runtime, output_id, layout_box) else {
            return;
        };
        Self::apply_layer(runtime, nodes.top_shutter, frame.top_shutter);
        Self::apply_layer(runtime, nodes.bottom_shutter, frame.bottom_shutter);
        Self::apply_layer(runtime, nodes.veil, frame.veil);
        Self::apply_layer(runtime, nodes.beam_halo, frame.beam_halo);
        Self::apply_layer(runtime, nodes.beam_core, frame.beam_core);
    }
}

impl Compositor {
    /// Start the CRT turn-off animation and put all displays to sleep.
    pub fn start_display_sleep(&mut self) {
        if matches!(
            self.display_power,
            DisplayPower::TurningOff { .. } | DisplayPower::Sleeping
        ) {
            return;
        }

        eprintln!("[power] putting display(s) to sleep (CRT turn-off animation)");
        self.end_grab();
        self.runtime.clear_keyboard_focus();

        let now = Instant::now();
        self.display_power = DisplayPower::TurningOff { started_at: now };

        let outputs: Vec<(wlr::OutputId, wlr::Box2D)> = self
            .output_order
            .iter()
            .filter_map(|&oid| self.outputs.get(&oid).map(|o| (oid, o.layout_box)))
            .collect();

        for (oid, b) in outputs {
            let frame = compute_turn_off_frame(b.width, b.height, 0.0);
            self.crt.apply_frame(&self.runtime, oid, b, frame);
            let _ = self.runtime.schedule_frame(oid);
        }
    }

    /// Wake all sleeping displays and play the reverse CRT warm-up animation.
    pub fn wake_display(&mut self) {
        if matches!(
            self.display_power,
            DisplayPower::Awake | DisplayPower::Waking { .. }
        ) {
            return;
        }

        let was_sleeping = matches!(self.display_power, DisplayPower::Sleeping);
        eprintln!("[power] waking display(s) (CRT turn-on animation)");

        let now = Instant::now();
        self.display_power = DisplayPower::Waking { started_at: now };

        let outputs: Vec<(wlr::OutputId, OutputKind, wlr::Box2D)> = self
            .output_order
            .iter()
            .filter_map(|&oid| {
                self.outputs
                    .get(&oid)
                    .map(|o| (oid, o.kind, o.layout_box))
            })
            .collect();

        for (oid, kind, b) in outputs {
            let frame = compute_turn_on_frame(b.width, b.height, 0.0);
            self.crt.apply_frame(&self.runtime, oid, b, frame);

            if was_sleeping && kind == OutputKind::Drm {
                if let Some(output) = self.runtime.output(oid) {
                    let _ = self.enable_drm_output(&output);
                    output.schedule_frame();
                }
            } else {
                let _ = self.runtime.schedule_frame(oid);
            }
        }
        self.runtime.update_output_manager_state();
    }

    /// Called before `commit_output` on each output's `frame` callback to advance
    /// the CRT animation in lockstep with vsync.
    ///
    /// Returns `true` if another frame should be scheduled after committing, and
    /// `true` via the second tuple element if `TurningOff` just completed and DRM
    /// outputs should now be DPMS-disabled.
    pub fn advance_crt_before_commit(&mut self, output_id: wlr::OutputId) -> (bool, bool) {
        let Some(layout_box) = self.outputs.get(&output_id).map(|o| o.layout_box) else {
            return (false, false);
        };

        match self.display_power {
            DisplayPower::Awake => (false, false),
            DisplayPower::Sleeping => {
                let frame = compute_sleep_frame(layout_box.width, layout_box.height);
                self.crt
                    .apply_frame(&self.runtime, output_id, layout_box, frame);
                (false, false)
            }
            DisplayPower::TurningOff { started_at } => {
                let elapsed = Instant::now().saturating_duration_since(started_at);
                let t = (elapsed.as_secs_f64() / CRT_OFF_DURATION.as_secs_f64()).clamp(0.0, 1.0);
                if t >= 1.0 {
                    let frame = compute_sleep_frame(layout_box.width, layout_box.height);
                    self.crt
                        .apply_frame(&self.runtime, output_id, layout_box, frame);
                    (false, true)
                } else {
                    let frame = compute_turn_off_frame(layout_box.width, layout_box.height, t);
                    self.crt
                        .apply_frame(&self.runtime, output_id, layout_box, frame);
                    (true, false)
                }
            }
            DisplayPower::Waking { started_at } => {
                let elapsed = Instant::now().saturating_duration_since(started_at);
                let t = (elapsed.as_secs_f64() / CRT_ON_DURATION.as_secs_f64()).clamp(0.0, 1.0);
                if t >= 1.0 {
                    self.finish_wake();
                    (false, false)
                } else {
                    let frame = compute_turn_on_frame(layout_box.width, layout_box.height, t);
                    self.crt
                        .apply_frame(&self.runtime, output_id, layout_box, frame);
                    (true, false)
                }
            }
        }
    }

    /// Finalize transition into `Sleeping`: put DRM displays into DPMS-off while
    /// keeping nested Wayland outputs black and able to receive wake input.
    pub fn finish_sleep(&mut self) {
        if !matches!(self.display_power, DisplayPower::TurningOff { .. }) {
            return;
        }
        self.display_power = DisplayPower::Sleeping;

        let outputs: Vec<(wlr::OutputId, OutputKind, wlr::Box2D)> = self
            .output_order
            .iter()
            .filter_map(|&oid| {
                self.outputs
                    .get(&oid)
                    .map(|o| (oid, o.kind, o.layout_box))
            })
            .collect();

        for (oid, kind, b) in outputs {
            let frame = compute_sleep_frame(b.width, b.height);
            self.crt.apply_frame(&self.runtime, oid, b, frame);

            if kind == OutputKind::Drm
                && let Some(output) = self.runtime.output(oid)
                && let Err(err) = output.disable()
            {
                eprintln!("[power] failed to disable DRM output {oid:?}: {err}");
            }
        }
        self.runtime.update_output_manager_state();
        eprintln!("[power] display(s) asleep — press any key or mouse button to wake");
    }

    /// Finalize transition back into `Awake`, removing overlay rects and restoring focus.
    fn finish_wake(&mut self) {
        self.display_power = DisplayPower::Awake;
        self.crt.clear_all(&self.runtime);
        self.runtime.set_cursor_shape(wlr::CursorShape::Default);
        for &oid in &self.output_order {
            let _ = self.runtime.schedule_frame(oid);
        }
        if let Some(id) = self.focused {
            let _ = self.runtime.focus_toplevel_keyboard(id);
        }
        eprintln!("[power] display(s) awake");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_off_animation_progresses_through_all_three_phases() {
        // Phase 1: shutters partially closed, slit open in middle.
        let f1 = compute_turn_off_frame(1280, 720, 0.25);
        assert!(f1.top_shutter.enabled);
        assert!(f1.bottom_shutter.enabled);
        assert!(f1.top_shutter.height > 0 && f1.top_shutter.height < 360);
        assert_eq!(
            f1.top_shutter.height + f1.veil.height + f1.bottom_shutter.height,
            720
        );

        // Phase 2: full black screen with shrinking horizontal white beam.
        let f2 = compute_turn_off_frame(1280, 720, 0.65);
        assert_eq!(f2.top_shutter.height, 720);
        assert!(!f2.bottom_shutter.enabled);
        assert!(f2.beam_core.enabled);
        assert!(f2.beam_core.width < 1280 && f2.beam_core.width >= 6);

        // Phase 3: center phosphor dot fading out.
        let f3 = compute_turn_off_frame(1280, 720, 0.90);
        assert_eq!(f3.top_shutter.height, 720);
        assert!(f3.beam_core.enabled);
        assert!(f3.beam_core.width <= 6);
        assert!(f3.beam_core.color[3] < 1.0 && f3.beam_core.color[3] > 0.0);

        // End: completely faded out.
        let f_end = compute_turn_off_frame(1280, 720, 1.0);
        assert!(!f_end.beam_core.enabled);
        assert!(!f_end.beam_halo.enabled);
    }

    #[test]
    fn turn_on_animation_expands_from_center_to_full_desktop() {
        let f_start = compute_turn_on_frame(1280, 720, 0.05);
        assert_eq!(f_start.top_shutter.height, 720);
        assert!(f_start.beam_core.enabled);

        let f_mid = compute_turn_on_frame(1280, 720, 0.65);
        assert!(f_mid.top_shutter.enabled);
        assert!(f_mid.bottom_shutter.enabled);
        assert!(f_mid.veil.height > 4 && f_mid.veil.height < 720);

        let f_end = compute_turn_on_frame(1280, 720, 1.0);
        assert!(!f_end.top_shutter.enabled);
        assert!(!f_end.bottom_shutter.enabled);
        assert!(!f_end.veil.enabled);
    }
}
