//! Dynamic symbol lookup and overlay UI pointer state bridge.

pub mod symbols {
    use std::ffi::CString;

    pub fn dlsym_default(name: &str) -> Option<usize> {
        let c_name = CString::new(name).ok()?;

        #[cfg(unix)]
        unsafe {
            let addr = libc::dlsym(libc::RTLD_DEFAULT, c_name.as_ptr());
            if addr.is_null() {
                None
            } else {
                Some(addr as usize)
            }
        }

        #[cfg(not(unix))]
        {
            let _ = c_name;
            None
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointerPoint {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Default)]
pub struct UiInput {
    pub active: bool,
    pub last_pos: Option<PointerPoint>,
    pub down_pos: Option<PointerPoint>,
    pub up_pos: Option<PointerPoint>,
}

impl UiInput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_down(&mut self, x: f32, y: f32) {
        self.active = true;
        let pt = PointerPoint { x, y };
        self.down_pos = Some(pt);
        self.last_pos = Some(pt);
    }

    pub fn on_move(&mut self, x: f32, y: f32) {
        if self.active {
            self.last_pos = Some(PointerPoint { x, y });
        }
    }

    pub fn on_up(&mut self, x: f32, y: f32) {
        self.active = false;
        let pt = PointerPoint { x, y };
        self.up_pos = Some(pt);
        self.last_pos = Some(pt);
    }
}
