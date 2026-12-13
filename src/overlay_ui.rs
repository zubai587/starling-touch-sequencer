//! Overlay UI commands and menu/drawer/editor state tracking.

use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub enum UiCommand {
    OpenEditor,
    CloseEditor,
    MoveMenu { x: f32, y: f32, commit: bool },
    ToggleDrawer(u8),
    SelectTab(u8),
    SelectSlot(usize),
    SetButtonName(String),
    ToggleRename(bool),
}

#[derive(Debug)]
pub struct OverlayUiState {
    pub editor_open: bool,
    pub active_tab: u8, // 0 = Style & Colors, 1 = Shape & Stroke, 2 = Events & Behavior
    pub selected_slot: usize,
    pub button_name: String,
    pub renaming: bool,
    pub menu_pos: Option<(f32, f32)>,
    pub open_drawers: HashSet<u8>,
    pub pending_commands: Vec<UiCommand>,
}

impl Default for OverlayUiState {
    fn default() -> Self {
        Self {
            editor_open: false,
            active_tab: 2,
            selected_slot: 0,
            button_name: "Z".to_string(),
            renaming: false,
            menu_pos: None,
            open_drawers: HashSet::new(),
            pending_commands: Vec::new(),
        }
    }
}

impl OverlayUiState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_command(&mut self, cmd: UiCommand) {
        match &cmd {
            UiCommand::OpenEditor => self.editor_open = true,
            UiCommand::CloseEditor => {
                self.editor_open = false;
                self.renaming = false;
            }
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
            UiCommand::SelectTab(tab) => {
                self.active_tab = *tab;
            }
            UiCommand::SelectSlot(slot) => {
                self.selected_slot = *slot;
            }
            UiCommand::SetButtonName(name) => {
                let trimmed = name.trim();
                if !trimmed.is_empty() {
                    self.button_name = trimmed.to_string();
                }
                self.renaming = false;
            }
            UiCommand::ToggleRename(active) => {
                self.renaming = *active;
            }
        }
        self.pending_commands.push(cmd);
    }
}
