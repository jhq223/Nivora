//! Per-screen locale selection over rust-i18n's compiled resource tables.

use rust_i18n::t;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Localizer {
    locale: String,
}

impl Default for Localizer {
    fn default() -> Self {
        Self::new("en-US")
    }
}

impl Localizer {
    pub fn new(locale: impl Into<String>) -> Self {
        Self {
            locale: locale.into(),
        }
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn text(&self, key: &str) -> String {
        t!(key, locale = &self.locale).into_owned()
    }
}
