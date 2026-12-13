//! Shared data types and preset sequences for the touch overlay and sequencer.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    pub fn cx(&self) -> f32 {
        self.x + self.w * 0.5
    }

    pub fn cy(&self) -> f32 {
        self.y + self.h * 0.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerMode {
    Tap,
    Hold,
    Swipe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeDir {
    Any,
    Up,
    Down,
    Left,
    Right,
}

impl SwipeDir {
    pub fn matches(&self, dx: f32, dy: f32) -> bool {
        match self {
            SwipeDir::Any => dx.hypot(dy) > 0.0,
            SwipeDir::Up => dy < 0.0 && dy.abs() >= dx.abs(),
            SwipeDir::Down => dy > 0.0 && dy.abs() >= dx.abs(),
            SwipeDir::Left => dx < 0.0 && dx.abs() >= dy.abs(),
            SwipeDir::Right => dx > 0.0 && dx.abs() >= dy.abs(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldBehavior {
    Repeat,
    HoldDown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotAction {
    HotbarSlot(u8),
    PrimaryClick,
    SecondaryClick,
    KeyPress(i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventSlot {
    pub delay_ms: u32,
    pub action: SlotAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SequencePreset {
    pub id: u32,
    pub name: String,
    pub slots: Vec<EventSlot>,
}

pub fn preset_mace_swap(id: u32) -> SequencePreset {
    SequencePreset {
        id,
        name: "Mace Swap".to_string(),
        slots: vec![
            EventSlot { delay_ms: 0, action: SlotAction::HotbarSlot(2) },
            EventSlot { delay_ms: 10, action: SlotAction::PrimaryClick },
            EventSlot { delay_ms: 20, action: SlotAction::HotbarSlot(7) },
            EventSlot { delay_ms: 30, action: SlotAction::SecondaryClick },
        ],
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonLabel {
    pub id: u32,
    pub name: String,
}

impl ButtonLabel {
    pub fn new(id: u32, name: impl Into<String>) -> Self {
        let trimmed = name.into().trim().to_string();
        Self {
            id,
            name: if trimmed.is_empty() {
                format!("Button {}", id)
            } else {
                trimmed
            },
        }
    }

    pub fn set_name(&mut self, name: impl Into<String>) {
        let trimmed = name.into().trim().to_string();
        if !trimmed.is_empty() {
            self.name = trimmed;
        }
    }

    pub fn editor_title(&self) -> String {
        format!("Horizon Custom Button — {}", self.name)
    }
}
