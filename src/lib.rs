//! Entry point and shared application state for Starling Touch Sequencer.

pub mod config;
pub mod got_hook;
pub mod input_bridge;
pub mod models;
pub mod overlay_ui;
pub mod renderer;
pub mod sequencer;
pub mod touch_hook;

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use config::OverlayConfig;
use got_hook::HookRegistry;
use input_bridge::{EditorLayout, UiInput};
use models::ButtonLabel;
use overlay_ui::{OverlayUiState, UiCommand};
use renderer::{
    build_editor_draw_commands, build_hud_draw_commands, ColorRgba, DrawCommand, ThemePalette,
};
use sequencer::Sequencer;
use touch_hook::{HudSnapshot, TouchEngine};

#[derive(Clone, Debug, PartialEq)]
pub struct EditorFrameState {
    pub open: bool,
    pub title: String,
    pub button_name: String,
    pub renaming: bool,
    pub active_tab: u8,
    pub selected_slot: usize,
    pub layout: EditorLayout,
}

pub struct App {
    pub config: Mutex<OverlayConfig>,
    pub touch: Mutex<TouchEngine>,
    pub pressed: Mutex<HashSet<u32>>,
    pub sequencer: Sequencer,
    pub ui_state: Mutex<OverlayUiState>,
    pub ui_input: Mutex<UiInput>,
    pub hooks: Mutex<HookRegistry>,
}

impl App {
    pub fn new() -> Self {
        Self {
            config: Mutex::new(OverlayConfig::default()),
            touch: Mutex::new(TouchEngine::new()),
            pressed: Mutex::new(HashSet::new()),
            sequencer: Sequencer::new(),
            ui_state: Mutex::new(OverlayUiState::new()),
            ui_input: Mutex::new(UiInput::new()),
            hooks: Mutex::new(HookRegistry::new()),
        }
    }

    pub fn hud_snapshot(&self) -> HudSnapshot {
        let cfg = self.config.lock().unwrap_or_else(|e| e.into_inner());
        let mut snap = cfg.to_hud_snapshot();
        let ui = self.ui_state.lock().unwrap_or_else(|e| e.into_inner());
        snap.editor_open = ui.editor_open;
        if let Some((mx, my)) = ui.menu_pos {
            if let Some(m) = snap.menu.as_mut() {
                m.x = mx - m.w * 0.5;
                m.y = my - m.h * 0.5;
            }
        }
        snap
    }

    pub fn is_editor_open(&self) -> bool {
        let ui = self.ui_state.lock().unwrap_or_else(|e| e.into_inner());
        ui.editor_open
    }

    pub fn push_ui_command(&self, cmd: UiCommand) {
        let mut ui = self.ui_state.lock().unwrap_or_else(|e| e.into_inner());
        ui.push_command(cmd);
    }

    pub fn drain_ui_commands(&self) -> Vec<UiCommand> {
        let mut ui = self.ui_state.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut ui.pending_commands)
    }

    pub fn set_button_name(&self, name: impl Into<String>) {
        self.push_ui_command(UiCommand::SetButtonName(name.into()));
    }

    /// Har frame par call karo: touch tap ko hit-test kar ke editor frame state banata hai.
    pub fn build_editor_frame(
        &self,
        screen_w: f32,
        screen_h: f32,
        slot_count: usize,
    ) -> EditorFrameState {
        let layout = EditorLayout::compute(screen_w, screen_h, slot_count);

        let is_open = self.is_editor_open();
        if is_open {
            let tap_opt = {
                let mut inp = self.ui_input.lock().unwrap_or_else(|e| e.into_inner());
                inp.take_tap(16.0)
            };
            if let Some(pt) = tap_opt {
                if let Some(cmd) = layout.hit_command(pt.x, pt.y) {
                    self.push_ui_command(cmd);
                }
            }
        }

        let ui = self.ui_state.lock().unwrap_or_else(|e| e.into_inner());
        let label = ButtonLabel::new(0, ui.button_name.clone());

        EditorFrameState {
            open: ui.editor_open,
            title: label.editor_title(),
            button_name: label.name,
            renaming: ui.renaming,
            active_tab: ui.active_tab,
            selected_slot: ui.selected_slot,
            layout,
        }
    }

    pub fn build_draw_commands(
        &self,
        screen_w: f32,
        screen_h: f32,
        slot_delays_ms: &[u32],
    ) -> Vec<DrawCommand> {
        let _ = self.poll_pause_editor_trigger();
        let frame = self.build_editor_frame(screen_w, screen_h, slot_delays_ms.len());
        let snap = self.hud_snapshot();
        let ui = self.ui_state.lock().unwrap_or_else(|e| e.into_inner());
        let palette = ThemePalette::default();

        let mut cmds = build_hud_draw_commands(&snap, &palette, screen_w, screen_h);
        cmds.extend(build_editor_draw_commands(
            &frame,
            &ui,
            slot_delays_ms,
            &palette,
        ));
        cmds
    }

    pub fn install_default_hooks(&self) -> usize {
        let symbol = {
            let cfg = self.config.lock().unwrap_or_else(|e| e.into_inner());
            cfg.host.touch_hook_symbol.clone()
        };

        #[cfg(target_os = "android")]
        let requests = touch_hook::native::hook_requests(&symbol);

        #[cfg(not(target_os = "android"))]
        let requests = {
            let _ = symbol;
            Vec::new()
        };

        let mut hooks = self.hooks.lock().unwrap_or_else(|e| e.into_inner());
        hooks.install(requests)
    }

    /// Har frame par call karo: agar bottom-left pause button tap hua ho to editor kholta hai.
    pub fn poll_pause_editor_trigger(&self) -> bool {
        if crate::got_hook::take_editor_open_request() {
            self.push_ui_command(UiCommand::OpenEditor);
            return true;
        }
        false
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

static GLOBAL_APP: OnceLock<App> = OnceLock::new();

pub fn app() -> &'static App {
    GLOBAL_APP.get_or_init(App::new)
}

/// Jab game paused ho aur editor band ho, to bottom-left kone ka button rectangle (`x, y, w, h` pixels mein).
pub fn pause_button_rect_px(screen_w: f32, screen_h: f32) -> (f32, f32, f32, f32) {
    let r = crate::got_hook::PauseButtonRect::bottom_left();
    (
        r.x * screen_w,
        r.y * screen_h,
        r.w * screen_w,
        r.h * screen_h,
    )
}

pub fn rgba_u32(c: ColorRgba) -> u32 {
    ((c.r as u32) << 24) | ((c.g as u32) << 16) | ((c.b as u32) << 8) | (c.a as u32)
}

/// `build_draw_commands` se banne wale commands ko host/screen draw API se render karo.
pub fn render_overlay_commands(commands: Vec<DrawCommand>) {
    for cmd in commands {
        match cmd {
            DrawCommand::FillRect { rect, color, radius } => {
                let _rgba = rgba_u32(color);
                // Apne host/event ka filled-rect method yahan call karo:
                // rect.x, rect.y, rect.w, rect.h, radius, color.r, color.g, color.b, color.a
                let _ = (rect.x, rect.y, rect.w, rect.h, radius, color);
            }
            DrawCommand::StrokeRect {
                rect,
                color,
                thickness,
                radius,
            } => {
                let _rgba = rgba_u32(color);
                // Apne host/event ka outline/border-rect method yahan call karo:
                // rect.x, rect.y, rect.w, rect.h, thickness, radius, color.r, color.g, color.b, color.a
                let _ = (rect.x, rect.y, rect.w, rect.h, thickness, radius, color);
            }
            DrawCommand::Label {
                x,
                y,
                scale,
                color,
                text,
            } => {
                let _rgba = rgba_u32(color);
                // Apne host/event ka text/label draw method yahan call karo:
                // x, y, scale, text.as_str(), color.r, color.g, color.b, color.a
                let _ = (x, y, scale, color, text);
            }
        }
    }
}

/// `client_tick_pre` hook ke andar call karne ke liye helper.
pub fn on_client_tick_pre(paused: bool) {
    crate::got_hook::set_game_paused(paused);
}

/// `render_gui_post` hook ke andar call karne ke liye helper.
pub fn on_render_gui_post(screen_w: f32, screen_h: f32, slot_delays_ms: &[u32]) {
    let commands = app().build_draw_commands(screen_w, screen_h, slot_delays_ms);
    render_overlay_commands(commands);
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn JNI_OnLoad(
    vm: *mut std::ffi::c_void,
    _reserved: *mut std::ffi::c_void,
) -> i32 {
    let _ = vm;
    let instance = app();
    let _ = instance.install_default_hooks();
    0x0001_0006 // JNI_VERSION_1_6
}
