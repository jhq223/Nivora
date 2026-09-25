//! Per-screen locale selection over rust-i18n's compiled resource tables.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Localizer {
    locale: String,
    fallback: String,
    messages: BTreeMap<String, BTreeMap<String, String>>,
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
            fallback: "en-US".into(),
            messages: BTreeMap::new(),
        }
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    pub fn text(&self, key: &str) -> String {
        for locale in [self.locale.as_str(), self.fallback.as_str(), "en-US"] {
            let mut current = Some(locale);
            while let Some(locale) = current {
                if let Some(value) = self.messages.get(locale).and_then(|table| table.get(key)) {
                    return value.clone();
                }
                if let Some(value) = crate::_rust_i18n_backend_translate(locale, key) {
                    return value.into_owned();
                }
                current = locale.rsplit_once('-').map(|(language, _)| language);
            }
        }
        key.to_owned()
    }

    /// Change this localizer without changing any other application's locale.
    /// Reapply translated labels (or rebuild a declarative page) after switching.
    pub fn set_locale(&mut self, locale: impl Into<String>) {
        self.locale = locale.into();
    }

    pub fn set_fallback(&mut self, locale: impl Into<String>) {
        self.fallback = locale.into();
    }

    /// Add application messages, overriding library messages with the same key.
    pub fn insert(
        &mut self,
        locale: impl Into<String>,
        key: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.messages
            .entry(locale.into())
            .or_default()
            .insert(key.into(), value.into());
    }

    /// Substitute `{name}` placeholders in one pass; inserted values are not parsed.
    pub fn format(&self, key: &str, arguments: &[(&str, &str)]) -> String {
        let template = self.text(key);
        let mut output = String::new();
        let mut rest = template.as_str();
        while let Some(start) = rest.find('{') {
            output.push_str(&rest[..start]);
            let Some(end) = rest[start..].find('}').map(|end| start + end) else {
                output.push_str(&rest[start..]);
                return output;
            };
            let name = &rest[start + 1..end];
            output.push_str(
                arguments
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map_or(&rest[start..=end], |(_, value)| *value),
            );
            rest = &rest[end + 1..];
        }
        output.push_str(rest);
        output
    }
}
