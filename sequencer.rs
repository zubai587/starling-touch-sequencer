//! Multi-event sequence runner supporting one-shot, hold-repeat, and hold-down jobs.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::models::EventSlot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    Once,
    HoldRepeat { gap_ms: u32 },
    HoldDown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggerResult {
    pub button_id: u32,
    pub kind: JobKind,
    pub queued_slots: usize,
}

#[derive(Debug)]
struct ActiveJob {
    kind: JobKind,
    slots: Vec<EventSlot>,
}

#[derive(Default)]
pub struct Sequencer {
    active: Mutex<HashMap<u32, ActiveJob>>,
}

impl Sequencer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn trigger(&self, button_id: u32, slots: Vec<EventSlot>, kind: JobKind) -> TriggerResult {
        let queued_slots = slots.len();
        let mut guard = self.active.lock().unwrap_or_else(|e| e.into_inner());
        guard.insert(button_id, ActiveJob { kind, slots });
        TriggerResult {
            button_id,
            kind,
            queued_slots,
        }
    }

    pub fn release(&self, button_id: u32) {
        let mut guard = self.active.lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(&button_id);
    }

    pub fn active_count(&self) -> usize {
        let guard = self.active.lock().unwrap_or_else(|e| e.into_inner());
        guard.len()
    }
}
