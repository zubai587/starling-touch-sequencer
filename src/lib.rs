//! Entry point and hooks for Starling Touch Sequencer (`sunrise_tweaks` structure).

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

use mod_api::*;

use config::OverlayConfig;
use got_hook::HookRegistry;
use input_bridge::{EditorLayout, UiInput};
use models::ButtonLabel;
use overlay_ui::{OverlayUiState, UiCommand};
use renderer::{
    build_editor_draw_commands, build_hud_draw_commands, DrawCommand, ThemePalette,
};
use sequencer::Sequencer;
use touch_hook::{HudSnapshot, TouchEngine};

const MOD_ID: &str = "starling_touch_sequencer";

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

#[derive(Default)]
struct State {
    enabled: bool,
    event_slots: u32,
    paused: bool,
}

#[derive(Default)]
struct Mod {
    state: Mutex<State>,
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

    pub fn build_editor_frame(
        &self,
        screen_w: f32,
        screen_h: f32,
        slot_count: usize,
    ) -> EditorFrameState {
        let layout = EditorLayout::compute(screen_w, screen_h, slot_count);

        if self.is_editor_open() {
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

    pub fn poll_pause_editor_trigger(&self) -> bool {
        if crate::got_hook::take_editor_open_request() {
            self.push_ui_command(UiCommand::OpenEditor);
            return true;
        }
        false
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

pub fn pause_button_rect_px(screen_w: f32, screen_h: f32) -> (f32, f32, f32, f32) {
    let r = crate::got_hook::PauseButtonRect::bottom_left();
    (
        r.x * screen_w,
        r.y * screen_h,
        r.w * screen_w,
        r.h * screen_h,
    )
}

fn render_overlay_commands(
    host: &dyn ClientHost,
    event: &mut RenderGuiPostEvent<'_>,
    commands: Vec<DrawCommand>,
) {
    for cmd in commands {
        match cmd {
            DrawCommand::FillRect { rect, color, radius } => {
                // Apne host/event ka filled-rect method yahan call karo
                let _ = (host, &mut *event, rect, color, radius);
            }
            DrawCommand::StrokeRect {
                rect,
                color,
                thickness,
                radius,
            } => {
                // Apne host/event ka border-rect method yahan call karo
                let _ = (rect, color, thickness, radius);
            }
            DrawCommand::Label {
                x,
                y,
                scale,
                color,
                text,
            } => {
                // Apne host/event ka text draw method yahan call karo
                let _ = (x, y, scale, color, text);
            }
        }
    }
}

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn register(
        &self,
        r: &mut dyn Registrar,
        ctx: &RegistrationContext,
    ) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.enabled = true;
        if state.event_slots == 0 {
            state.event_slots = 4;
        }
        let _ = MOD_ID;
        let _ = (r, ctx);
    }

    fn client_tick_pre(
        &self,
        host: &mut dyn ClientHost,
        event: &mut ClientTickPreEvent,
    ) {
        let is_paused = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if !state.enabled {
                return;
            }
            state.paused
        };

        crate::got_hook::set_game_paused(is_paused);

        if is_paused {
            return;
        }

        // Sequencer update yahan aayega
        let _ = (host, event);
    }

    fn render_gui_post(
        &self,
        host: &dyn ClientHost,
        event: &mut RenderGuiPostEvent<'_>,
    ) {
        let enabled = {
            let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            state.enabled
        };
        if !enabled {
            return;
        }

        let screen_w = 2400.0_f32;
        let screen_h = 1080.0_f32;
        let slot_delays: &[u32] = &[];

        let commands = app().build_draw_commands(screen_w, screen_h, slot_delays);
        render_overlay_commands(host, event, commands);
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn JNI_OnLoad(
    vm: *mut std::ffi::c_void,
    _reserved: *mut std::ffi::c_void,
) -> i32 {
    let _ = vm;
    let _ = app().install_default_hooks();
    0x0001_0006
}
