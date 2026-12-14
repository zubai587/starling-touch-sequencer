//! Sunrise SDK hooks and overlay rendering for Starling Touch Sequencer.

use std::sync::Mutex;

use mod_api::*;

use crate::renderer::DrawCommand;
use crate::{app, rgba_u32};

const MOD_ID: &str = "starling_touch_sequencer";

#[derive(Default)]
struct Mod {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    enabled: bool,
    event_slots: u32,
    paused: bool,
}

fn render_overlay_commands(
    _host: &dyn ClientHost,
    event: &mut RenderGuiPostEvent<'_>,
    commands: Vec<DrawCommand>,
) {
    for cmd in commands {
        match cmd {
            DrawCommand::FillRect {
                rect,
                color,
                radius: _,
            } => {
                let rgba = rgba_u32(color);
                event.draw.fill([rect.x, rect.y, rect.w, rect.h], rgba);
            }
            DrawCommand::StrokeRect {
                rect,
                color,
                thickness,
                radius: _,
            } => {
                let rgba = rgba_u32(color);
                let t = thickness.max(1.0);
                event.draw.fill([rect.x, rect.y, rect.w, t], rgba);
                event.draw.fill([rect.x, rect.y + rect.h - t, rect.w, t], rgba);
                event
                    .draw
                    .fill([rect.x, rect.y + t, t, (rect.h - 2.0 * t).max(0.0)], rgba);
                event.draw.fill(
                    [rect.x + rect.w - t, rect.y + t, t, (rect.h - 2.0 * t).max(0.0)],
                    rgba,
                );
            }
            DrawCommand::Label {
                x,
                y,
                scale: _,
                color,
                text,
            } => {
                let rgba = rgba_u32(color);
                event.draw.text(&text, [x, y], rgba, true);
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

        if !enabled || host.hud_mode() != HudMode::AllVisible {
            return;
        }

        let screen_w = 2400.0_f32;
        let screen_h = 1080.0_f32;
        let slot_delays: &[u32] = &[];

        let commands = app().build_draw_commands(screen_w, screen_h, slot_delays);
        render_overlay_commands(host, event, commands);
    }
}
