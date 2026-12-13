//! Two-language UI text (English / Tiếng Việt).
//!
//! Every user-facing string is written as `tr("English", "Tiếng Việt")` right where it is
//! used, so the two versions stay side by side and never drift apart. Strings with values
//! use `{name}` placeholders filled with `.replace("{name}", ...)`.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    En,
    Vi,
}

impl Lang {
    /// Vietnamese when Windows is set to Vietnamese, English otherwise (cached once).
    pub fn system_default() -> Self {
        static SYSTEM_LANG: OnceLock<Lang> = OnceLock::new();
        *SYSTEM_LANG.get_or_init(|| {
            if crate::platform::system_prefers_vietnamese() {
                Lang::Vi
            } else {
                Lang::En
            }
        })
    }

    /// Value for the `--lang` argument passed to the tray process.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Vi => "vi",
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::Vi as u8 {
        Lang::Vi
    } else {
        Lang::En
    }
}

/// Pick the text for the active UI language.
#[inline]
pub fn tr(en: &'static str, vi: &'static str) -> &'static str {
    if lang() == Lang::Vi { vi } else { en }
}
