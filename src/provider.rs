//! SPDX-License-Identifier: GPL-3.0-or-later
//! Quota provider selection. Exactly one provider is displayed; each provider keeps its own slot so cached data is never mixed.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Claude,
    /// Default for existing installations. Unknown saved values also fall back here.
    #[default]
    #[serde(other)]
    Codex,
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude",
        }
    }
    pub fn index(self) -> usize {
        match self {
            Self::Codex => 0,
            Self::Claude => 1,
        }
    }
    pub fn find_exe(self) -> Option<PathBuf> {
        match self {
            Self::Codex => crate::rpc::find_codex(),
            Self::Claude => crate::claude::find_exe(),
        }
    }
}

/// One independent slot per provider.
#[derive(Debug)]
pub struct Slots<T>([Option<T>; 2]);

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self([None, None])
    }
}

impl<T> Slots<T> {
    pub fn park(&mut self, provider: Provider, value: T) {
        self.0[provider.index()] = Some(value);
    }
    pub fn get(&self, provider: Provider) -> Option<&T> { self.0[provider.index()].as_ref() }

    pub fn restore(&mut self, provider: Provider) -> Option<T> {
        self.0[provider.index()].take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_unknown_values_are_codex() {
        assert_eq!(Provider::default(), Provider::Codex);
        assert_eq!(serde_json::from_str::<Provider>("\"claude\"").unwrap(), Provider::Claude);
        assert_eq!(serde_json::from_str::<Provider>("\"mystery\"").unwrap(), Provider::Codex);
        assert_eq!(serde_json::to_string(&Provider::Claude).unwrap(), "\"claude\"");
    }

    #[test]
    fn slots_keep_providers_separate() {
        let mut slots = Slots::default();
        slots.park(Provider::Codex, "codex-state");
        slots.park(Provider::Claude, "claude-state");
        assert_eq!(slots.restore(Provider::Claude), Some("claude-state"));
        assert_eq!(slots.restore(Provider::Claude), None);
        assert_eq!(slots.restore(Provider::Codex), Some("codex-state"));
    }
}
