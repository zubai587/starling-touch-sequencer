//! Hook request definitions and registration helper for native symbol interception.

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRequest {
    pub symbol: String,
    pub replacement: usize,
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
