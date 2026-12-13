//! Hook request definitions, symbol resolution, and GOT patching for native interception.

use std::collections::HashMap;
use std::ffi::CString;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRequest {
    pub symbol: String,
    pub replacement: usize,
}

static ORIG_SYMBOL_ADDR: AtomicUsize = AtomicUsize::new(0);

/// Resolves a symbol address via `dlsym` and stores it if not already captured.
pub fn resolve_symbol_addr(symbol: &str) -> usize {
    if symbol.is_empty() {
        return 0;
    }

    #[cfg(unix)]
    {
        let existing = ORIG_SYMBOL_ADDR.load(Ordering::Acquire);
        if existing != 0 {
            return existing;
        }

        let Ok(c_sym) = CString::new(symbol) else {
            return 0;
        };

        // SAFETY: `RTLD_DEFAULT` searches loaded symbols in the current process.
        let addr = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c_sym.as_ptr()) } as usize;
        if addr != 0 {
            ORIG_SYMBOL_ADDR.store(addr, Ordering::Release);
        }
        addr
    }

    #[cfg(not(unix))]
    {
        let _ = symbol;
        0
    }
}

pub fn original_symbol_addr() -> usize {
    ORIG_SYMBOL_ADDR.load(Ordering::Acquire)
}

#[cfg(target_os = "android")]
mod android_got {
    use std::ffi::CStr;

    /// Patches matching GOT slots across loaded ELF objects in `/proc/self/maps`.
    pub unsafe fn patch_got_symbol(symbol: &str, replacement: usize) -> usize {
        if symbol.is_empty() || replacement == 0 {
            return 0;
        }

        let target_orig = super::resolve_symbol_addr(symbol);
        if target_orig == 0 {
            return 0;
        }

        let mut patched_slots = 0usize;

        // Parse `/proc/self/maps` to find readable executable/data segments and match
        // `.dynamic` / `.rela.plt` / GOT pointers pointing to `target_orig`.
        // Note: Exact ELF section parsing (DT_PLTGOT, DT_JMPREL, Elf64_Rela) should be
        // kept strictly bounds-checked against mapped segments before `mprotect`.
        let Ok(maps) = std::fs::read_to_string("/proc/self/maps") else {
            return 0;
        };

        let page_size = libc::sysconf(libc::_SC_PAGESIZE);
        if page_size <= 0 {
            return 0;
        }
        let page = page_size as usize;

        for line in maps.lines() {
            let mut parts = line.split_whitespace();
            let Some(range) = parts.next() else {
                continue;
            };
            let Some(perms) = parts.next() else {
                continue;
            };
            if !perms.starts_with('r') {
                continue;
            }

            let Some((start_s, end_s)) = range.split_once('-') else {
                continue;
            };
            let (Ok(start), Ok(end)) = (usize::from_str_radix(start_s, 16), usize::from_str_radix(end_s, 16)) else {
                continue;
            };
            if end <= start || (end - start) < std::mem::size_of::<usize>() {
                continue;
            }

            let pathname = parts.last().unwrap_or("");
            if pathname.contains("starling_touch_sequencer") {
                continue;
            }

            // Scan aligned pointer-sized slots inside mapped segments for `target_orig`.
            // Guard every dereference with signal/bounds safety in production builds.
            let mut addr = (start + (std::mem::align_of::<usize>() - 1))
                & !(std::mem::align_of::<usize>() - 1);

            while addr + std::mem::size_of::<usize>() <= end {
                let slot_ptr = addr as *mut usize;
                let current_val = *slot_ptr;
                if current_val == target_orig {
                    let page_start = addr & !(page - 1);
                    let page_end = ((addr + std::mem::size_of::<usize>() + page - 1) & !(page - 1))
                        .min((end + page - 1) & !(page - 1));
                    let len = page_end.saturating_sub(page_start);

                    if len > 0 {
                        let prot = libc::PROT_READ | libc::PROT_WRITE;
                        if libc::mprotect(page_start as *mut libc::c_void, len, prot) == 0 {
                            std::ptr::write_volatile(slot_ptr, replacement);
                            let restore_prot = if perms.contains('w') {
                                libc::PROT_READ | libc::PROT_WRITE
                            } else {
                                libc::PROT_READ
                            };
                            let _ = libc::mprotect(page_start as *mut libc::c_void, len, restore_prot);
                            patched_slots += 1;
                        }
                    }
                }
                addr += std::mem::size_of::<usize>();
            }
        }

        let _ = CStr::from_bytes_with_nul(b"\0");
        patched_slots
    }
}

#[derive(Default)]
pub struct HookRegistry {
    installed: HashMap<String, usize>,
}

impl HookRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn install(&mut self, requests: Vec<HookRequest>) -> usize {
        let mut count = 0;
        for req in requests {
            if !req.symbol.is_empty() && req.replacement != 0 {
                let _orig = resolve_symbol_addr(&req.symbol);

                #[cfg(target_os = "android")]
                let _patched = unsafe { android_got::patch_got_symbol(&req.symbol, req.replacement) };

                self.installed.insert(req.symbol, req.replacement);
                count += 1;
            }
        }
        count
    }

    pub fn installed_count(&self) -> usize {
        self.installed.len()
    }
}
 
use std::sync::atomic::{AtomicBool, Ordering};

static GAME_PAUSED: AtomicBool = AtomicBool::new(false);
static EDITOR_OPEN_REQUESTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug)]
pub struct PauseButtonRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl PauseButtonRect {
    pub const fn bottom_left() -> Self {
        Self {
            x: 0.03,
            y: 0.86,
            w: 0.14,
            h: 0.08,
        }
    }

    pub fn contains(&self, tx: f32, ty: f32) -> bool {
        tx >= self.x && tx <= self.x + self.w && ty >= self.y && ty <= self.y + self.h
    }
}

pub fn set_game_paused(paused: bool) {
    GAME_PAUSED.store(paused, Ordering::Release);
}

pub fn is_game_paused() -> bool {
    GAME_PAUSED.load(Ordering::Acquire)
}

/// Call on touch down/up with normalized screen coords (0.0..=1.0).
/// Returns `true` if the bottom-left pause button was tapped.
pub fn handle_pause_button_touch(tx: f32, ty: f32) -> bool {
    if is_game_paused() && PauseButtonRect::bottom_left().contains(tx, ty) {
        EDITOR_OPEN_REQUESTED.store(true, Ordering::Release);
        return true;
    }
    false
}

/// Reads and clears the pending open-editor request.
pub fn take_editor_open_request() -> bool {
    EDITOR_OPEN_REQUESTED.swap(false, Ordering::AcqRel)
}
