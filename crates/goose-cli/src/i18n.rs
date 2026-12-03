use anyhow::{ensure, Context, Result};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, OnceLock};

type Catalog = HashMap<String, String>;

const BUILTIN_CATALOGS: &[(&str, &str)] = &[("it", include_str!("i18n/it.json"))];
static LOCALE: LazyLock<String> = LazyLock::new(selected_locale);
static OVERRIDE_MESSAGES: OnceLock<Catalog> = OnceLock::new();
static BUILTIN_MESSAGES: LazyLock<Option<Catalog>> = LazyLock::new(|| {
    catalog_for_locale(&LOCALE, BUILTIN_CATALOGS).map(|(locale, json)| {
        parse_catalog(locale, json).expect("invalid built-in CLI message catalog")
    })
});
static ENGLISH_MESSAGES: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("i18n/en.json")).expect("invalid English message catalog")
});

fn selected_locale() -> String {
    let locale = std::env::var("GOOSE_LOCALE")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "en".to_string());
    locale
        .split(['.', '@'])
        .next()
        .unwrap_or("en")
        .replace('_', "-")
}

/// Install an optional catalog for the selected GOOSE_LOCALE or its base language.
/// Install it before running the CLI. Missing entries use the built-in locale,
/// then English.
pub fn install_catalogs(catalogs: &[(&str, &str)]) -> Result<()> {
    if let Some((locale, json)) = catalog_for_locale(&LOCALE, catalogs) {
        let messages = parse_catalog(locale, json)?;
        ensure!(
            OVERRIDE_MESSAGES.set(messages).is_ok(),
            "CLI message overrides are already installed"
        );
    }
    Ok(())
}

fn catalog_for_locale<'a>(
    locale: &str,
    catalogs: &[(&'a str, &'a str)],
) -> Option<(&'a str, &'a str)> {
    let language = locale.split('-').next().unwrap_or("en");
    catalogs
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(locale))
        .or_else(|| {
            catalogs
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(language))
        })
        .copied()
}

fn parse_catalog(locale: &str, json: &str) -> Result<Catalog> {
    let messages = serde_json::from_str(json)
        .with_context(|| format!("Invalid CLI catalog for locale {locale}"))?;
    validate_catalog(&messages)
        .with_context(|| format!("Invalid CLI catalog for locale {locale}"))?;
    Ok(messages)
}

fn validate_catalog(messages: &Catalog) -> Result<()> {
    for (id, template) in messages {
        let english = ENGLISH_MESSAGES
            .get(id)
            .with_context(|| format!("Unknown CLI message ID: {id}"))?;
        let names =
            placeholders(template).with_context(|| format!("Invalid placeholders in {id}"))?;
        ensure!(
            names == placeholders(english)?,
            "Placeholders for {id} must match the English catalog"
        );
    }
    Ok(())
}

fn placeholders(mut template: &str) -> Result<HashSet<&str>> {
    let mut names = HashSet::new();
    while let Some((text, rest)) = template.split_once('{') {
        ensure!(!text.contains('}'), "Unexpected closing brace");
        let (name, rest) = rest.split_once('}').context("Unclosed placeholder")?;
        ensure!(
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'),
            "Invalid placeholder name: {name}"
        );
        names.insert(name);
        template = rest;
    }
    ensure!(!template.contains('}'), "Unexpected closing brace");
    Ok(names)
}

pub(crate) fn message(id: &'static str) -> &'static str {
    OVERRIDE_MESSAGES
        .get()
        .and_then(|messages| messages.get(id))
        .or_else(|| {
            BUILTIN_MESSAGES
                .as_ref()
                .and_then(|messages| messages.get(id))
        })
        .or_else(|| ENGLISH_MESSAGES.get(id))
        .map(String::as_str)
        .unwrap_or_else(|| panic!("Unknown CLI message ID: {id}"))
}

pub(crate) fn format_message(id: &'static str, args: &[(&str, &str)]) -> String {
    let mut template = message(id);
    let mut result = String::with_capacity(template.len());

    while let Some((text, rest)) = template.split_once('{') {
        let (name, rest) = rest
            .split_once('}')
            .unwrap_or_else(|| panic!("Unclosed placeholder in {id}"));
        let (_, value) = args
            .iter()
            .find(|(key, _)| *key == name)
            .unwrap_or_else(|| panic!("Missing argument {name} for {id}"));
        result.push_str(text);
        result.push_str(value);
        template = rest;
    }

    result.push_str(template);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_catalog_can_reorder_placeholders() {
        let messages = HashMap::from([(
            "info.verified".to_string(),
            "In {seconds}s: {status}".to_string(),
        )]);
        assert!(validate_catalog(&messages).is_ok());
    }

    #[test]
    fn catalog_rejects_unknown_keys_and_invalid_placeholders() {
        for (id, template) in [
            ("info.typo", "Text"),
            ("info.run_command", "Run '{cmd}'"),
            ("info.run_command", "Run the command"),
            ("info.run_command", "Run '{command'"),
            ("info.run_command", "Run '{command}' }"),
            ("info.version", "Version {number}"),
        ] {
            let messages = HashMap::from([(id.to_string(), template.to_string())]);
            let error = validate_catalog(&messages).unwrap_err();
            assert!(error.to_string().contains(id), "{error:#}");
        }
    }
}
