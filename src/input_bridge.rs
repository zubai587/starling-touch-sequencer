//! Dynamic symbol lookup, overlay UI pointer state bridge, and editor layout/hit-testing.

use crate::models::Rect;
use crate::overlay_ui::UiCommand;

pub mod symbols {
    use std::ffi::CString;

    pub fn dlsym_default(name: &str) -> Option<usize> {
        let c_name = CString::new(name).ok()?;

        #[cfg(unix)]
        unsafe {
            let addr = libc::dlsym(libc::RTLD_DEFAULT, c_name.as_ptr());
            if addr.is_null() {
                None
            } else {
                Some(addr as usize)
            }
        }

        #[cfg(not(unix))]
        {
            let _ = c_name;
            None
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointerPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Default)]
pub struct UiInput {
    pub active: bool,
    pub last_pos: Option<PointerPoint>,
    pub down_pos: Option<PointerPoint>,
    pub up_pos: Option<PointerPoint>,
}

impl UiInput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_down(&mut self, x: f32, y: f32) {
        self.active = true;
        self.up_pos = None;
        let pt = PointerPoint { x, y };
        self.down_pos = Some(pt);
        self.last_pos = Some(pt);
    }

    pub fn on_move(&mut self, x: f32, y: f32) {
        if self.active {
            self.last_pos = Some(PointerPoint { x, y });
        }
    }

    pub fn on_up(&mut self, x: f32, y: f32) {
        self.active = false;
        let pt = PointerPoint { x, y };
        self.up_pos = Some(pt);
        self.last_pos = Some(pt);
    }

    pub fn take_tap(&mut self, max_move_px: f32) -> Option<PointerPoint> {
        let down = self.down_pos?;
        let up = self.up_pos?;
        let dx = up.x - down.x;
        let dy = up.y - down.y;
        self.down_pos = None;
        self.up_pos = None;
        if dx.hypot(dy) <= max_move_px {
            Some(up)
        } else {
            None
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EditorLayout {
    pub panel: Rect,
    pub close_btn: Rect,
    pub rename_btn: Rect,
    pub done_btn: Rect,
    pub tabs: [Rect; 3],
    pub slots: Vec<Rect>,
    pub add_slot_btn: Rect,
}

impl EditorLayout {
    pub fn compute(screen_w: f32, screen_h: f32, slot_count: usize) -> Self {
        let w = screen_w.max(1.0);
        let h = screen_h.max(1.0);

        let panel = Rect::new(w * 0.04, h * 0.04, w * 0.92, h * 0.92);
        let top_y = panel.y + panel.h * 0.04;
        let top_h = panel.h * 0.11;

        let close_btn = Rect::new(panel.x + panel.w * 0.02, top_y, panel.w * 0.06, top_h);
        let done_btn = Rect::new(panel.x + panel.w * 0.85, top_y, panel.w * 0.13, top_h);
        let rename_btn = Rect::new(panel.x + panel.w * 0.69, top_y, panel.w * 0.14, top_h);

        let tab_y = panel.y + panel.h * 0.19;
        let tab_h = panel.h * 0.10;
        let tab_gap = panel.w * 0.02;
        let tab_w = (panel.w - panel.w * 0.04 - tab_gap * 2.0) / 3.0;
        let tab_x0 = panel.x + panel.w * 0.02;

        let tabs = [
            Rect::new(tab_x0, tab_y, tab_w, tab_h),
            Rect::new(tab_x0 + (tab_w + tab_gap), tab_y, tab_w, tab_h),
            Rect::new(tab_x0 + (tab_w + tab_gap) * 2.0, tab_y, tab_w, tab_h),
        ];

        let visible_slots = slot_count.clamp(1, 4);
        let slot_y = panel.y + panel.h * 0.33;
        let slot_h = panel.h * 0.24;
        let slot_gap = panel.w * 0.018;
        let slot_w = (panel.w - panel.w * 0.04 - slot_gap * (visible_slots as f32 - 1.0))
            / (visible_slots as f32);

        let mut slots = Vec::with_capacity(visible_slots);
        for i in 0..visible_slots {
            let sx = tab_x0 + (slot_w + slot_gap) * (i as f32);
            slots.push(Rect::new(sx, slot_y, slot_w, slot_h));
        }

        let add_slot_btn = Rect::new(
            tab_x0,
            panel.y + panel.h * 0.62,
            panel.w - panel.w * 0.04,
            panel.h * 0.11,
        );

        Self {
            panel,
            close_btn,
            rename_btn,
            done_btn,
            tabs,
            slots,
            add_slot_btn,
        }
    }

    pub fn hit_command(&self, px: f32, py: f32) -> Option<UiCommand> {
        if self.close_btn.contains(px, py) || self.done_btn.contains(px, py) {
            return Some(UiCommand::CloseEditor);
        }
        if self.rename_btn.contains(px, py) {
            return Some(UiCommand::ToggleRename(true));
        }
        for (idx, tab_rect) in self.tabs.iter().enumerate() {
            if tab_rect.contains(px, py) {
                return Some(UiCommand::SelectTab(idx as u8));
            }
        }
        for (idx, slot_rect) in self.slots.iter().enumerate() {
            if slot_rect.contains(px, py) {
                return Some(UiCommand::SelectSlot(idx));
            }
        }
        None
    }
}
