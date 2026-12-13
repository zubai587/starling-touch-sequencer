//! Entry point and shared application state for Starling Touch Sequencer.

pub mod config;
pub mod got_hook;
pub mod input_bridge;
pub mod models;
pub mod overlay_ui;
pub mod sequencer;
pub mod touch_hook;

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use config::OverlayConfig;
use got_hook::HookRegistry;
use input_bridge::UiInput;
use overlay_ui::{OverlayUiState, UiCommand};
use sequencer::Sequencer;
use touch_hook::{HudSnapshot, TouchEngine};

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
