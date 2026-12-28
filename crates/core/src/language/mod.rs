//! Interface language, shared by every crate. French is the source language.
mod english;

use serde::{Deserialize, Serialize};
use std::{cell::Cell, collections::HashMap, sync::LazyLock};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Fr,
    En,
}

// The current language is local to each thread: background jobs enter the one of their caller.
// Keep commands, file names, stored shortcut bindings and document data unchanged.
thread_local! { static CURRENT: Cell<Language> = const { Cell::new(Language::Fr) }; }

static ENGLISH: LazyLock<HashMap<&str, &str>> =
    LazyLock::new(|| english::ENTRIES.iter().copied().collect());

pub struct Scope(Language);

impl Language {
    pub fn current() -> Self {
        CURRENT.get()
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Fr => "fr",
            Self::En => "en",
        }
    }

    #[must_use]
    pub fn enter(self) -> Scope {
        Scope(CURRENT.replace(self))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

pub fn tr(source: &str) -> &str {
    match CURRENT.get() {
        Language::Fr => source,
        Language::En => ENGLISH.get(source).copied().unwrap_or(source),
    }
}

/// Like `format!`, with the French and English texts checked at compile time.
#[macro_export]
macro_rules! say {
    ($fr:literal => $en:literal $(, $($arg:tt)*)?) => {
        match $crate::language::Language::current() {
            $crate::language::Language::Fr => format!($fr $(, $($arg)*)?),
            $crate::language::Language::En => format!($en $(, $($arg)*)?),
        }
    };
}

#[test]
fn entries_are_sorted_unique_and_never_translated_twice() {
    let entries = english::ENTRIES;
    for pair in entries.windows(2) {
        assert!(pair[0].0 < pair[1].0, "Misplaced entry: {}", pair[1].0);
    }
    let _en = Language::En.enter();
    for (_, english) in entries {
        assert_eq!(tr(english), *english);
    }
}
