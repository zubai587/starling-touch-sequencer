//! Overlay and hook configuration defaults.

use crate::models::{preset_mace_swap, HitButton};
use crate::touch_hook::{HitDrawer, HudSnapshot};

#[derive(Clone, Debug)]
pub struct HostConfig {
    pub touch_hook_symbol: String,
    pub swipe_threshold_px: f32,
    pub slop_px: f32,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            touch_hook_symbol: "AInputQueue_getEvent".to_string(),
            swipe_threshold_px: 36.0,
            slop_px: 12.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct OverlayConfig {
    pub host: HostConfig,
    pub screen_w: f32,
    pub screen_h: f32,
    pub editor_open: bool,
    pub buttons: Vec<HitButton>,
    pub drawers: Vec<HitDrawer>,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            host: HostConfig::default(),
            screen_w: 2400.0,
            screen_h: 1080.0,
            editor_open: false,
            buttons: vec![],
            drawers: vec![],
        }
    }
}

impl OverlayConfig {
    pub fn to_hud_snapshot(&self) -> HudSnapshot {
        HudSnapshot {
            w: self.screen_w,
            h: self.screen_h,
            editor_open: self.editor_open,
            buttons: self.buttons.clone(),
            menu: Some(crate::models::Rect::new(24.0, 24.0, 96.0, 64.0)),
            drawers: self.drawers.clone(),
            swipe_threshold_px: self.host.swipe_threshold_px,
            slop_px: self.host.slop_px,
        }
    }

    pub fn with_sample_button(mut self, id: u32, rect: crate::models::Rect) -> Self {
        let mut b = HitButton {
            id,
            rect,
            mode: crate::models::TriggerMode::Tap,
            pass_thru: false,
            swipe_enabled: false,
            swipe_dir: crate::models::SwipeDir::Any,
            hold: crate::models::HoldBehavior::Repeat,
            repeat_gap_ms: 50,
            slots: preset_mace_swap(id).slots,
        };
        if b.slots.is_empty() {
            b.slots = preset_mace_swap(id).slots;
        }
        self.buttons.push(b);
        self
    }
}
