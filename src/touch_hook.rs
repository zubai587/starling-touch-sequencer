//! Touch interception.
//!
//! [`TouchEngine`] is a pure state machine: it receives decoded touch frames plus a
//! [`HudSnapshot`] (button hit boxes published by the renderer) and returns an [`Outcome`] saying
//! whether the game should still see the event and which [`Command`]s to run. The Android glue
//! at the bottom decodes `AInputEvent`s and applies the outcome.
//!
//! Rules
//! * Tap buttons fire on finger **down** (lowest latency); Hold buttons start on down and stop on up.
//! * `Swipe` mode fires when a finger *crosses into* the button from outside, or travels
//!   `swipe_threshold_px` after starting on it. `Swipe: ON` on a Tap button makes a directional
//!   swipe that starts on the button the trigger (a plain press then does nothing).
//! * `Pass-Thru: OFF` consumes every event of a pointer that started on the button. Mixed
//!   multi-touch `MOVE` events (button finger + camera finger) are always passed to the game.
//! * While the editor is open every touch is consumed and forwarded to the UI.
//!
//! ==========================  STARLING / SUNRISE HOOK POINT  ==========================
//! The Android glue hooks `AInputQueue_getEvent` (NativeActivity style input). If Starling uses
//! GameActivity or its own input path, change `host.touch_hook_symbol` in config.json or adapt
//! `native::hook_get_event` below; the engine itself is input-source agnostic.
//! =======================================================================================

use std::collections::{HashMap, HashSet};

use crate::models::*;
use crate::sequencer::JobKind;

// ---------------------------------------------------------------------------------------
// Snapshot published by the renderer
// ---------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct HitButton {
    pub id: u32,
    pub rect: Rect,
    pub mode: TriggerMode,
    pub pass_thru: bool,
    pub swipe_enabled: bool,
    pub swipe_dir: SwipeDir,
    pub hold: HoldBehavior,
    pub repeat_gap_ms: u32,
    pub slots: Vec<EventSlot>,
}

#[derive(Clone, Debug)]
pub struct HitDrawer {
    pub id: u8,
    pub rect: Rect,
}

#[derive(Clone, Debug, Default)]
pub struct HudSnapshot {
    pub w: f32,
    pub h: f32,
    pub editor_open: bool,
    /// Draw order; the last entry is on top and is hit-tested first.
    pub buttons: Vec<HitButton>,
    pub menu: Option<Rect>,
    pub drawers: Vec<HitDrawer>,
    pub swipe_threshold_px: f32,
    pub slop_px: f32,
}

// ---------------------------------------------------------------------------------------
// Input / output types
// ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchPointer {
    pub id: i32,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchAction {
    /// First or additional pointer went down (pointer id).
    Down(i32),
    /// A pointer went up (pointer id).
    Up(i32),
    Move,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TouchFrame {
    pub action: TouchAction,
    /// Every pointer currently in the gesture (for `Up`, includes the lifting pointer).
    pub pointers: Vec<TouchPointer>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Trigger { button_id: u32, slots: Vec<EventSlot>, kind: JobKind },
    Release { button_id: u32 },
    OpenEditor,
    /// New centre of the menu button in pixels.
    MoveMenu { x: f32, y: f32, commit: bool },
    ToggleDrawer(u8),
    UiDown(f32, f32),
    UiMove(f32, f32),
    UiUp(f32, f32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// `true` = the game must NOT see this event.
    pub consume: bool,
    pub commands: Vec<Command>,
}

// ---------------------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum Owner {
    Button { id: u32, start: (f32, f32), consume: bool, swipe_fired: bool, hold_job: bool },
    Menu { grab: (f32, f32), start: (f32, f32), moved: bool },
    Drawer { id: u8, start: (f32, f32), moved: bool },
}

impl Owner {
    fn consumes(&self) -> bool {
        match self {
            Owner::Button { consume, .. } => *consume,
            _ => true,
        }
    }
}

#[derive(Default)]
pub struct TouchEngine {
    owners: HashMap<i32, Owner>,
    /// Unowned pointers: swipe-mode buttons the pointer is currently inside.
    free: HashMap<i32, HashSet<u32>>,
    ui_pointer: Option<i32>,
    was_editor: bool,
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

impl TouchEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ids of buttons with a finger on them (drives the pressed highlight).
    pub fn pressed_ids(&self) -> HashSet<u32> {
        self.owners
            .values()
            .filter_map(|o| match o {
                Owner::Button { id, .. } => Some(*id),
                _ => None,
            })
            .collect()
    }

    fn release_everything(&mut self, out: &mut Outcome) {
        for (_, o) in self.owners.drain() {
            if let Owner::Button { id, hold_job: true, .. } = o {
                out.commands.push(Command::Release { button_id: id });
            }
        }
        self.free.clear();
    }

    pub fn process(&mut self, f: &TouchFrame, s: &HudSnapshot) -> Outcome {
        let mut out = Outcome::default();

        if s.editor_open {
            if !self.was_editor {
                self.release_everything(&mut out);
                self.was_editor = true;
            }
            self.process_editor(f, &mut out);
            out.consume = true;
            return out;
        }
        if self.was_editor {
            self.was_editor = false;
            self.ui_pointer = None;
        }

        match f.action {
            TouchAction::Down(pid) => {
                if let Some(p) = f.pointers.iter().find(|p| p.id == pid) {
                    out.consume = self.begin(*p, s, &mut out);
                }
            }
            TouchAction::Move => {
                for p in &f.pointers {
                    self.update(*p, s, &mut out);
                }
                out.consume = !f.pointers.is_empty()
                    && f.pointers.iter().all(|p| self.owners.get(&p.id).map_or(false, |o| o.consumes()));
            }
            TouchAction::Up(pid) => {
                let pointer = f.pointers.iter().find(|p| p.id == pid).copied();
                out.consume = self.finish(pid, pointer, &mut out);
            }
            TouchAction::Cancel => {
                self.release_everything(&mut out);
                out.consume = false;
            }
        }
        out
    }

    fn process_editor(&mut self, f: &TouchFrame, out: &mut Outcome) {
        match f.action {
            TouchAction::Down(pid) => {
                if self.ui_pointer.is_none() {
                    if let Some(p) = f.pointers.iter().find(|p| p.id == pid) {
                        self.ui_pointer = Some(pid);
                        out.commands.push(Command::UiDown(p.x, p.y));
                    }
                }
            }
            TouchAction::Move => {
                if let Some(id) = self.ui_pointer {
                    if let Some(p) = f.pointers.iter().find(|p| p.id == id) {
                        out.commands.push(Command::UiMove(p.x, p.y));
                    }
                }
            }
            TouchAction::Up(pid) => {
                if self.ui_pointer == Some(pid) {
                    let (x, y) = f.pointers.iter().find(|p| p.id == pid).map_or((0.0, 0.0), |p| (p.x, p.y));
                    out.commands.push(Command::UiUp(x, y));
                    self.ui_pointer = None;
                }
            }
            TouchAction::Cancel => {
                if self.ui_pointer.take().is_some() {
                    out.commands.push(Command::UiUp(-1.0, -1.0));
                }
            }
        }
    }

    /// Returns whether the event must be consumed.
    fn begin(&mut self, p: TouchPointer, s: &HudSnapshot, out: &mut Outcome) -> bool {
        let pos = (p.x, p.y);

        if let Some(m) = s.menu {
            if m.contains(p.x, p.y) {
                self.owners.insert(p.id, Owner::Menu { grab: (m.cx() - p.x, m.cy() - p.y), start: pos, moved: false });
                return true;
            }
        }
        if let Some(d) = s.drawers.iter().rev().find(|d| d.rect.contains(p.x, p.y)) {
            self.owners.insert(p.id, Owner::Drawer { id: d.id, start: pos, moved: false });
            return true;
        }
        if let Some(b) = s.buttons.iter().rev().find(|b| b.rect.contains(p.x, p.y)) {
            let mut hold_job = false;
            match b.mode {
                TriggerMode::Tap => {
                    if !b.swipe_enabled {
                        out.commands.push(Command::Trigger {
                            button_id: b.id,
                            slots: b.slots.clone(),
                            kind: JobKind::Once,
                        });
                    }
                }
                TriggerMode::Hold => {
                    let kind = match b.hold {
                        HoldBehavior::Repeat => JobKind::HoldRepeat { gap_ms: b.repeat_gap_ms },
                        HoldBehavior::HoldDown => JobKind::HoldDown,
                    };
                    out.commands.push(Command::Trigger { button_id: b.id, slots: b.slots.clone(), kind });
                    hold_job = true;
                }
                TriggerMode::Swipe => {}
            }
            self.owners.insert(
                p.id,
                Owner::Button { id: b.id, start: pos, consume: !b.pass_thru, swipe_fired: false, hold_job },
            );
            return !b.pass_thru;
        }

        // Not on anything of ours: remember which swipe-mode buttons it starts inside.
        let inside: HashSet<u32> = s
            .buttons
            .iter()
            .filter(|b| b.mode == TriggerMode::Swipe && b.rect.contains(p.x, p.y))
            .map(|b| b.id)
            .collect();
        self.free.insert(p.id, inside);
        false
    }

    fn update(&mut self, p: TouchPointer, s: &HudSnapshot, out: &mut Outcome) {
        let pos = (p.x, p.y);
        match self.owners.get_mut(&p.id) {
            Some(Owner::Button { id, start, swipe_fired, .. }) => {
                if *swipe_fired {
                    return;
                }
                if let Some(b) = s.buttons.iter().find(|b| b.id == *id) {
                    let wants_swipe = b.mode == TriggerMode::Swipe || (b.mode == TriggerMode::Tap && b.swipe_enabled);
                    if wants_swipe
                        && dist(*start, pos) >= s.swipe_threshold_px
                        && b.swipe_dir.matches(pos.0 - start.0, pos.1 - start.1)
                    {
                        *swipe_fired = true;
                        out.commands.push(Command::Trigger { button_id: b.id, slots: b.slots.clone(), kind: JobKind::Once });
                    }
                }
            }
            Some(Owner::Menu { grab, start, moved }) => {
                if *moved || dist(*start, pos) > s.slop_px {
                    *moved = true;
                    out.commands.push(Command::MoveMenu { x: p.x + grab.0, y: p.y + grab.1, commit: false });
                }
            }
            Some(Owner::Drawer { start, moved, .. }) => {
                if dist(*start, pos) > s.slop_px {
                    *moved = true;
                }
            }
            None => {
                // Free pointer: fire swipe-mode buttons it newly enters.
                let inside_now: HashSet<u32> = s
                    .buttons
                    .iter()
                    .filter(|b| b.mode == TriggerMode::Swipe && b.rect.contains(p.x, p.y))
                    .map(|b| b.id)
                    .collect();
                let was = self.free.entry(p.id).or_default();
                for b in s.buttons.iter().filter(|b| inside_now.contains(&b.id) && !was.contains(&b.id)) {
                    out.commands.push(Command::Trigger { button_id: b.id, slots: b.slots.clone(), kind: JobKind::Once });
                }
                *was = inside_now;
            }
        }
    }

    fn finish(&mut self, pid: i32, pointer: Option<TouchPointer>, out: &mut Outcome) -> bool {
        self.free.remove(&pid);
        match self.owners.remove(&pid) {
            Some(Owner::Button { id, consume, hold_job, .. }) => {
                if hold_job {
                    out.commands.push(Command::Release { button_id: id });
                }
                consume
            }
            Some(Owner::Menu { grab, moved, .. }) => {
                if moved {
                    if let Some(p) = pointer {
                        out.commands.push(Command::MoveMenu { x: p.x + grab.0, y: p.y + grab.1, commit: true });
                    }
                } else {
                    out.commands.push(Command::OpenEditor);
                }
                true
            }
            Some(Owner::Drawer { id, moved, .. }) => {
                if !moved {
                    out.commands.push(Command::ToggleDrawer(id));
                }
                true
            }
            None => false,
        }
    }
}

// ---------------------------------------------------------------------------------------
// Applying commands (shared by the Android glue and tests)
// ---------------------------------------------------------------------------------------

/// Executes the side effects of an [`Outcome`]. Never blocks on the config or UI locks.
pub fn apply_commands(app: &crate::App, commands: Vec<Command>) {
    use crate::overlay_ui::UiCommand;
    for c in commands {
        match c {
            Command::Trigger { button_id, slots, kind } => {
                let r = app.sequencer.trigger(button_id, slots, kind);
                log::debug!("trigger {} -> {:?}", button_id, r);
            }
            Command::Release { button_id } => app.sequencer.release(button_id),
            Command::OpenEditor => app.push_ui_command(UiCommand::OpenEditor),
            Command::MoveMenu { x, y, commit } => app.push_ui_command(UiCommand::MoveMenu { x, y, commit }),
            Command::ToggleDrawer(id) => app.push_ui_command(UiCommand::ToggleDrawer(id)),
            Command::UiDown(x, y) => app.ui_input.lock().unwrap_or_else(|e| e.into_inner()).on_down(x, y),
            Command::UiMove(x, y) => app.ui_input.lock().unwrap_or_else(|e| e.into_inner()).on_move(x, y),
            Command::UiUp(x, y) => app.ui_input.lock().unwrap_or_else(|e| e.into_inner()).on_up(x, y),
        }
    }
}

/// Feeds one frame through the global engine and applies the result. Returns `true` to consume.
pub fn handle_frame(app: &crate::App, frame: &TouchFrame) -> bool {
    let snap = app.hud_snapshot();
    let outcome = {
        let mut engine = app.touch.lock().unwrap_or_else(|e| e.into_inner());
        let o = engine.process(frame, &snap);
        *app.pressed.lock().unwrap_or_else(|e| e.into_inner()) = engine.pressed_ids();
        o
    };
    apply_commands(app, outcome.commands);
    outcome.consume
}

// ---------------------------------------------------------------------------------------
// Android glue
// ---------------------------------------------------------------------------------------

#[cfg(target_os = "android")]
pub mod native {
    use super::*;
    use crate::got_hook::HookRequest;
    use ndk_sys::{AInputEvent, AInputQueue};
    use std::sync::atomic::{AtomicUsize, Ordering};

    const AINPUT_EVENT_TYPE_MOTION: i32 = 2;
    const SOURCE_TOUCHSCREEN: i32 = 0x1002;
    const ACTION_MASK: i32 = 0xff;
    const POINTER_INDEX_MASK: i32 = 0xff00;
    const POINTER_INDEX_SHIFT: i32 = 8;

    type GetEventFn = unsafe extern "C" fn(*mut AInputQueue, *mut *mut AInputEvent) -> i32;

    static ORIG_GET_EVENT: AtomicUsize = AtomicUsize::new(0);

    /// Builds the hook request for the configured touch symbol (HOOK POINT: `host.touch_hook_symbol`).
    pub fn hook_requests(symbol: &str) -> Vec<HookRequest> {
        if symbol.is_empty() {
            return Vec::new();
        }
        if ORIG_GET_EVENT.load(Ordering::SeqCst) == 0 {
            if let Some(a) = crate::input_bridge::symbols::dlsym_default(symbol) {
                ORIG_GET_EVENT.store(a, Ordering::SeqCst);
            } else {
                log::warn!("touch hook: symbol {} not found yet", symbol);
                return Vec::new();
            }
        }
        vec![HookRequest { symbol: symbol.to_string(), replacement: hook_get_event as usize }]
    }

    unsafe fn decode(ev: *const AInputEvent) -> Option<TouchFrame> {
        if ndk_sys::AInputEvent_getType(ev) != AINPUT_EVENT_TYPE_MOTION {
            return None;
        }
        if ndk_sys::AInputEvent_getSource(ev) & SOURCE_TOUCHSCREEN != SOURCE_TOUCHSCREEN {
            return None; // mouse / gamepad / our own injected mouse clicks
        }
        let raw = ndk_sys::AMotionEvent_getAction(ev);
        let masked = raw & ACTION_MASK;
        let count = ndk_sys::AMotionEvent_getPointerCount(ev);
        let mut pointers = Vec::with_capacity(count);
        for i in 0..count {
            pointers.push(TouchPointer {
                id: ndk_sys::AMotionEvent_getPointerId(ev, i),
                x: ndk_sys::AMotionEvent_getX(ev, i),
                y: ndk_sys::AMotionEvent_getY(ev, i),
            });
        }
        let idx = ((raw & POINTER_INDEX_MASK) >> POINTER_INDEX_SHIFT) as usize;
        let id_at = |i: usize| pointers.get(i).map(|p| p.id);
        let action = match masked {
            0 | 5 => TouchAction::Down(id_at(idx)?),   // DOWN, POINTER_DOWN
            1 | 6 => TouchAction::Up(id_at(idx)?),     // UP, POINTER_UP
            2 => TouchAction::Move,
            3 => TouchAction::Cancel,
            _ => return None,
        };
        Some(TouchFrame { action, pointers })
    }

    /// Replacement for `AInputQueue_getEvent`: swallowed events are finished here and the next one
    /// is fetched, so the game never observes them.
    pub unsafe extern "C" fn hook_get_event(queue: *mut AInputQueue, out: *mut *mut AInputEvent) -> i32 {
        let orig_addr = ORIG_GET_EVENT.load(Ordering::SeqCst);
        if orig_addr == 0 {
            return -1;
        }
        let orig: GetEventFn = std::mem::transmute(orig_addr);
        loop {
            let r = orig(queue, out);
            if r < 0 || out.is_null() || (*out).is_null() {
                return r;
            }
            let ev = *out;
            let consumed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                match (decode(ev), crate::app()) {
                    (Some(frame), app) => handle_frame(app, &frame),
                    _ => false,
                }
            }))
            .unwrap_or(false);
            
                
            }))
            .unwrap_or(false);
            if consumed {
                ndk_sys::AInputQueue_finishEvent(queue, ev, 1);
                continue;
            }
            return r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32) -> Rect {
        Rect::new(x, y, 100.0, 100.0)
    }

    fn button(id: u32, r: Rect) -> HitButton {
        HitButton {
            id,
            rect: r,
            mode: TriggerMode::Tap,
            pass_thru: false,
            swipe_enabled: false,
            swipe_dir: SwipeDir::Any,
            hold: HoldBehavior::Repeat,
            repeat_gap_ms: 50,
            slots: preset_mace_swap(id).slots,
        }
    }

    fn snap(buttons: Vec<HitButton>) -> HudSnapshot {
        HudSnapshot {
            w: 2400.0,
            h: 1080.0,
            editor_open: false,
            buttons,
            menu: Some(Rect::new(10.0, 10.0, 80.0, 80.0)),
            drawers: vec![HitDrawer { id: 1, rect: Rect::new(200.0, 10.0, 120.0, 60.0) }],
            swipe_threshold_px: 24.0,
            slop_px: 8.0,
        }
    }

    #[test]
    fn tap_fires_once_on_down() {
        let mut eng = TouchEngine::new();
        let s = snap(vec![button(7, rect(500.0, 500.0))]);
        let down = TouchFrame {
            action: TouchAction::Down(0),
            pointers: vec![TouchPointer { id: 0, x: 550.0, y: 550.0 }],
        };
        let o = eng.process(&down, &s);
        assert!(o.consume);
        assert!(matches!(
            o.commands.as_slice(),
            [Command::Trigger { button_id: 7, kind: JobKind::Once, .. }]
        ));
    }

    #[test]
    fn mixed_multitouch_move_passes_through() {
        let mut eng = TouchEngine::new();
        let mut b = button(1, rect(100.0, 100.0));
        b.mode = TriggerMode::Hold;
        let s = snap(vec![b]);

        // Pointer 0 on button, pointer 1 on free camera area.
        let _ = eng.process(
            &TouchFrame {
                action: TouchAction::Down(0),
                pointers: vec![TouchPointer { id: 0, x: 150.0, y: 150.0 }],
            },
            &s,
        );
        let _ = eng.process(
            &TouchFrame {
                action: TouchAction::Down(1),
                pointers: vec![
                    TouchPointer { id: 0, x: 150.0, y: 150.0 },
                    TouchPointer { id: 1, x: 1200.0, y: 500.0 },
                ],
            },
            &s,
        );
        let mv = eng.process(
            &TouchFrame {
                action: TouchAction::Move,
                pointers: vec![
                    TouchPointer { id: 0, x: 152.0, y: 152.0 },
                    TouchPointer { id: 1, x: 1250.0, y: 510.0 },
                ],
            },
            &s,
        );
        assert!(!mv.consume);

        let up = eng.process(
            &TouchFrame {
                action: TouchAction::Up(0),
                pointers: vec![
                    TouchPointer { id: 0, x: 152.0, y: 152.0 },
                    TouchPointer { id: 1, x: 1250.0, y: 510.0 },
                ],
            },
            &s,
        );
        assert!(up.commands.contains(&Command::Release { button_id: 1 }));
    }

    #[test]
    fn swipe_crossing_into_button_fires() {
        let mut eng = TouchEngine::new();
        let mut b = button(2, rect(600.0, 400.0));
        b.mode = TriggerMode::Swipe;
        let s = snap(vec![b]);

        let _ = eng.process(
            &TouchFrame {
                action: TouchAction::Down(3),
                pointers: vec![TouchPointer { id: 3, x: 400.0, y: 450.0 }],
            },
            &s,
        );
        let mv = eng.process(
            &TouchFrame {
                action: TouchAction::Move,
                pointers: vec![TouchPointer { id: 3, x: 620.0, y: 450.0 }],
            },
            &s,
        );
        assert!(matches!(
            mv.commands.as_slice(),
            [Command::Trigger { button_id: 2, kind: JobKind::Once, .. }]
        ));
    }
}
