//! Overlay UI commands and menu/drawer/editor state tracking.

use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub enum UiCommand {
    OpenEditor,
    CloseEditor,
    MoveMenu { x: f32, y: f32, commit: bool },
    ToggleDrawer(u8),
}

#[derive(Debug, Default)]
pub struct OverlayUiState {
    pub editor_open: bool,
    pub menu_pos: Option<(f32, f32)>,
    pub open_drawers: HashSet<u8>,
    pub pending_commands: Vec<UiCommand>,
}

impl OverlayUiState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_command(&mut self, cmd: UiCommand) {
        match &cmd {
            UiCommand::OpenEditor => self.editor_open = true,
            UiCommand::CloseEditor => self.editor_open = false,
            UiCommand::MoveMenu { x, y, commit } => {
                if *commit {
                    self.menu_pos = Some((*x, *y));
                }
            }
            UiCommand::ToggleDrawer(id) => {
                if !self.open_drawers.remove(id) {
                    self.open_drawers.insert(*id);
                }
            }
        }
        self.pending_commands.push(cmd);
    }
}
