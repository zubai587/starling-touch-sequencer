//! Hook request definitions, symbol resolution, and GOT patching for native interception.

use std::collections::HashMap;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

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
