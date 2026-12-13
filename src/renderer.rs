//! Draw command builder for the overlay HUD and Editor UI.

use crate::input_bridge::EditorLayout;
use crate::models::Rect;
use crate::overlay_ui::OverlayUiState;
use crate::touch_hook::HudSnapshot;
use crate::EditorFrameState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorRgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ColorRgba {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DrawCommand {
    FillRect {
        rect: Rect,
        color: ColorRgba,
        radius: f32,
    },
    StrokeRect {
        rect: Rect,
        color: ColorRgba,
        thickness: f32,
        radius: f32,
    },
    Label {
        x: f32,
        y: f32,
        scale: f32,
        color: ColorRgba,
        text: String,
    },
}

pub struct ThemePalette {
    pub backdrop: ColorRgba,
    pub panel_bg: ColorRgba,
    pub panel_border: ColorRgba,
    pub accent: ColorRgba,
    pub accent_soft: ColorRgba,
    pub card_bg: ColorRgba,
    pub card_selected_border: ColorRgba,
    pub danger_bg: ColorRgba,
    pub text_primary: ColorRgba,
    pub text_muted: ColorRgba,
}

impl Default for ThemePalette {
    fn default() -> Self {
        Self {
            backdrop: ColorRgba::rgba(0, 0, 0, 150),
            panel_bg: ColorRgba::rgba(7, 22, 15, 245),
            panel_border: ColorRgba::rgba(24, 195, 118, 220),
            accent: ColorRgba::rgba(28, 236, 138, 255),
            accent_soft: ColorRgba::rgba(16, 78, 50, 230),
            card_bg: ColorRgba::rgba(14, 46, 31, 235),
            card_selected_border: ColorRgba::rgba(72, 255, 168, 255),
            danger_bg: ColorRgba::rgba(110, 32, 32, 235),
            text_primary: ColorRgba::rgba(235, 250, 242, 255),
            text_muted: ColorRgba::rgba(142, 182, 162, 255),
        }
    }
}

pub fn build_hud_draw_commands(
    snap: &HudSnapshot,
    palette: &ThemePalette,
    screen_w: f32,
    screen_h: f32,
) -> Vec<DrawCommand> {
    let mut out = Vec::new();

    if crate::got_hook::is_game_paused() && !snap.editor_open {
        let (x, y, w, h) = crate::pause_button_rect_px(screen_w, screen_h);
        let pause_rect = Rect::new(x, y, w, h);

        out.push(DrawCommand::FillRect {
            rect: pause_rect,
            color: palette.accent_soft,
            radius: 12.0,
        });
        out.push(DrawCommand::StrokeRect {
            rect: pause_rect,
            color: palette.accent,
            thickness: 2.0,
            radius: 12.0,
        });
        out.push(DrawCommand::Label {
            x: pause_rect.x + 12.0,
            y: pause_rect.cy(),
            scale: 1.0,
            color: palette.text_primary,
            text: "SEQ UI".to_string(),
        });
    }

    if let Some(menu) = snap.menu {
        out.push(DrawCommand::FillRect {
            rect: menu,
            color: palette.card_bg,
            radius: 10.0,
        });
        out.push(DrawCommand::StrokeRect {
            rect: menu,
            color: palette.accent,
            thickness: 2.0,
            radius: 10.0,
        });
        out.push(DrawCommand::Label {
            x: menu.x + 12.0,
            y: menu.cy(),
            scale: 1.0,
            color: palette.text_primary,
            text: "MENU".to_string(),
        });
    }

    for btn in &snap.buttons {
        out.push(DrawCommand::FillRect {
            rect: btn.rect,
            color: palette.card_bg,
            radius: 12.0,
        });
        out.push(DrawCommand::StrokeRect {
            rect: btn.rect,
            color: palette.panel_border,
            thickness: 2.0,
            radius: 12.0,
        });
        out.push(DrawCommand::Label {
            x: btn.rect.x + 10.0,
            y: btn.rect.cy(),
            scale: 1.0,
            color: palette.text_primary,
            text: format!("B{}", btn.id),
        });
    }

    out
}

pub fn build_editor_draw_commands(
    frame: &EditorFrameState,
    ui: &OverlayUiState,
    slot_delays_ms: &[u32],
    palette: &ThemePalette,
) -> Vec<DrawCommand> {
    let mut out = Vec::new();
    if !frame.open {
        return out;
    }

    let layout: &EditorLayout = &frame.layout;

    // Dimmed backdrop behind editor
    out.push(DrawCommand::FillRect {
        rect: Rect::new(
            0.0,
            0.0,
            layout.panel.x + layout.panel.w + layout.panel.x,
            layout.panel.y + layout.panel.h + layout.panel.y,
        ),
        color: palette.backdrop,
        radius: 0.0,
    });

    // Main editor panel
    out.push(DrawCommand::FillRect {
        rect: layout.panel,
        color: palette.panel_bg,
        radius: 18.0,
    });
    out.push(DrawCommand::StrokeRect {
        rect: layout.panel,
        color: palette.panel_border,
        thickness: 2.0,
        radius: 18.0,
    });

    // Top bar: Close (X), Title + Button Name, Rename, Done
    out.push(DrawCommand::FillRect {
        rect: layout.close_btn,
        color: palette.card_bg,
        radius: 10.0,
    });
    out.push(DrawCommand::Label {
        x: layout.close_btn.cx() - 6.0,
        y: layout.close_btn.cy(),
        scale: 1.1,
        color: palette.text_primary,
        text: "X".to_string(),
    });

    let title_text = if frame.renaming {
        format!("{} [Editing Name]", frame.title)
    } else {
        frame.title.clone()
    };
    out.push(DrawCommand::Label {
        x: layout.close_btn.x + layout.close_btn.w + 16.0,
        y: layout.close_btn.cy(),
        scale: 1.15,
        color: palette.text_primary,
        text: title_text,
    });

    out.push(DrawCommand::FillRect {
        rect: layout.rename_btn,
        color: if frame.renaming {
            palette.accent_soft
        } else {
            palette.card_bg
        },
        radius: 10.0,
    });
    out.push(DrawCommand::StrokeRect {
        rect: layout.rename_btn,
        color: palette.accent,
        thickness: 1.5,
        radius: 10.0,
    });
    out.push(DrawCommand::Label {
        x: layout.rename_btn.x + 12.0,
        y: layout.rename_btn.cy(),
        scale: 0.95,
        color: palette.text_primary,
        text: if frame.renaming {
            "Saving..."
        } else {
            "Rename"
        }
        .to_string(),
    });

    out.push(DrawCommand::FillRect {
        rect: layout.done_btn,
        color: palette.accent,
        radius: 10.0,
    });
    out.push(DrawCommand::Label {
        x: layout.done_btn.x + 14.0,
        y: layout.done_btn.cy(),
        scale: 1.0,
        color: ColorRgba::rgba(5, 20, 12, 255),
        text: "Done".to_string(),
    });

    // Tabs: 1. Style & Colors, 2. Shape & Stroke, 3. Events & Behavior
    let tab_titles = [
        "1. Style & Colors",
        "2. Shape & Stroke",
        "3. Events & Behavior",
    ];
    for (i, tab_rect) in layout.tabs.iter().enumerate() {
        let selected = ui.active_tab == i as u8;
        out.push(DrawCommand::FillRect {
            rect: *tab_rect,
            color: if selected {
                palette.accent
            } else {
                palette.card_bg
            },
            radius: 12.0,
        });
        out.push(DrawCommand::Label {
            x: tab_rect.x + 14.0,
            y: tab_rect.cy(),
            scale: 0.95,
            color: if selected {
                ColorRgba::rgba(5, 20, 12, 255)
            } else {
                palette.text_primary
            },
            text: tab_titles[i].to_string(),
        });
    }

    // Event Slots (#1 .. #4)
    for (idx, slot_rect) in layout.slots.iter().enumerate() {
        let is_selected = ui.selected_slot == idx;
        out.push(DrawCommand::FillRect {
            rect: *slot_rect,
            color: palette.card_bg,
            radius: 14.0,
        });
        out.push(DrawCommand::StrokeRect {
            rect: *slot_rect,
            color: if is_selected {
                palette.card_selected_border
            } else {
                palette.panel_border
            },
            thickness: if is_selected { 3.0 } else { 1.5 },
            radius: 14.0,
        });

        let delay = slot_delays_ms.get(idx).copied().unwrap_or(0);
        out.push(DrawCommand::Label {
            x: slot_rect.x + 14.0,
            y: slot_rect.y + 24.0,
            scale: 0.9,
            color: palette.text_primary,
            text: format!("EVENT SLOT #{}", idx + 1),
        });
        out.push(DrawCommand::Label {
            x: slot_rect.x + 14.0,
            y: slot_rect.y + 52.0,
            scale: 0.85,
            color: palette.text_muted,
            text: format!("Delay: {}ms", delay),
        });
    }

    // Add Event Slot bar
    out.push(DrawCommand::FillRect {
        rect: layout.add_slot_btn,
        color: palette.accent_soft,
        radius: 14.0,
    });
    out.push(DrawCommand::StrokeRect {
        rect: layout.add_slot_btn,
        color: palette.accent,
        thickness: 2.0,
        radius: 14.0,
    });
    out.push(DrawCommand::Label {
        x: layout.add_slot_btn.cx() - 95.0,
        y: layout.add_slot_btn.cy(),
        scale: 1.0,
        color: palette.text_primary,
        text: format!("+ Add Event Slot ({} / 24)", layout.slots.len()),
    });

    out
}
