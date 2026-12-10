//! The translator: the application's translation catalog and the package namespaces it holds.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::config::Config;
use crate::context::{Context, Internals as _};
use crate::lang::catalog::{Catalog, LoadError};
use crate::lang::plural::choose;

/// The context value that holds a request's locale override, set by
/// [`set_locale`](crate::lang::set_locale).
pub(super) const LOCALE_KEY: &str = "laravel.locale";

/// The translations a package contributes under its own namespace.
///
/// A package registers namespaces during `ServiceProvider::register`:
///
/// ```
/// use laravel::container::Registrar;
/// use laravel::foundation::ServiceProvider;
///
/// struct Billing;
///
/// impl ServiceProvider for Billing {
///     fn register(&self, app: &mut Registrar) {
///         app.lang().add("billing", "packages/billing/lang");
///     }
/// }
/// ```
///
/// Then `billing::messages.paid` resolves to the `messages.paid` line in the package's
/// `{locale}/messages.json`. A path that is relative resolves against the application's
/// [base path](crate::config::app::App::base_path).
#[derive(Debug, Default)]
pub struct Namespaces {
    entries: BTreeMap<String, Source>,
}

/// Where a namespace's translations come from.
#[derive(Debug)]
enum Source {
    /// A directory with the same layout as the application's `lang` directory.
    Path(PathBuf),
    /// A catalog the package already built, such as from embedded files.
    Catalog(Catalog),
}

impl Namespaces {
    /// Adds a namespace whose translations live in the directory `path`.
    ///
    /// The directory has the application's `lang` layout: `{locale}.json` files and
    /// `{locale}/{group}.json` files. A relative path resolves against the application's base
    /// path.
    pub fn add(&mut self, namespace: impl Into<String>, path: impl Into<PathBuf>) {
        self.entries.insert(namespace.into(), Source::Path(path.into()));
    }

    /// Adds a namespace whose translations are already in `catalog`, such as a package that
    /// embeds its files in the binary.
    pub fn add_catalog(&mut self, namespace: impl Into<String>, catalog: Catalog) {
        self.entries.insert(namespace.into(), Source::Catalog(catalog));
    }
}

/// The translations of an application, built when the application is assembled.
///
/// Most code uses [`get`](crate::lang::get), [`choice`](crate::lang::choice), and
/// [`locale`](crate::lang::locale) instead of a `Translator` directly. The application stores
/// one in its parts, so its files are read once rather than on every lookup.
#[derive(Debug)]
pub struct Translator {
    /// The configured locale, used when the context has no override.
    locale: String,
    /// The locale checked when a key is missing from the configured locale.
    fallback: String,
    /// The application's own translations.
    catalog: Catalog,
    /// The translations each package namespace contributes.
    namespaces: BTreeMap<String, Catalog>,
}

impl Translator {
    /// Reads the application's `lang` files and every package namespace.
    pub(crate) fn new(config: &Config, namespaces: Namespaces) -> Result<Self, LoadError> {
        let base = &config.app.base_path;
        let path = config
            .lang
            .path
            .as_deref()
            .filter(|path| !path.is_empty())
            .map_or_else(|| base.join("lang"), PathBuf::from);

        let catalog = Catalog::load(&path)?;
        let mut resolved = BTreeMap::new();

        for (namespace, source) in namespaces.entries {
            if namespace.is_empty() {
                continue;
            }
            let catalog = match source {
                Source::Path(path) => Catalog::load(if path.is_absolute() { path } else { base.join(path) })?,
                Source::Catalog(catalog) => catalog,
            };
            resolved.insert(namespace, catalog);
        }

        Ok(Self {
            locale: non_empty(config.lang.locale.clone()).unwrap_or_else(|| "en".to_owned()),
            fallback: non_empty(config.lang.fallback_locale.clone()).unwrap_or_else(|| "en".to_owned()),
            catalog,
            namespaces: resolved,
        })
    }

    /// Returns the translation of `key`, applying `replace` to its placeholders.
    ///
    /// A missing key falls back to the fallback locale, then to the key itself.
    #[must_use]
    pub fn get(&self, key: &str, replace: &[(&str, &str)]) -> String {
        let locale = self.current_locale();
        let line = self.lookup(&locale, key).map_or(key, |(line, _)| line);

        replace_placeholders(line, replace)
    }

    /// Returns the plural form of `key` for `count`, with `:count` set unless `replace` sets it.
    ///
    /// The plural rule is that of the language the line came from, so a line found through the
    /// fallback locale follows the fallback language's rule.
    #[must_use]
    pub fn choice(&self, key: &str, count: i64, replace: &[(&str, &str)]) -> String {
        let locale = self.current_locale();
        let (line, at) = self
            .lookup(&locale, key)
            .map_or_else(|| (key, locale.clone()), |(line, at)| (line, at));

        let mut replacements: Vec<(String, String)> = replace
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        if !replacements.iter().any(|(key, _)| key == "count") {
            replacements.push(("count".to_owned(), count.to_string()));
        }
        let replacements: Vec<(&str, &str)> = replacements
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();

        replace_placeholders(&choose(line, count as f64, &at), &replacements)
    }

    /// Returns the language the current context translates into.
    #[must_use]
    pub fn locale(&self) -> String {
        self.current_locale()
    }

    /// Returns the language the current context translates into: the request's override, or the
    /// configured locale.
    fn current_locale(&self) -> String {
        let overridden = Context::with_current(|context| {
            context
                .values()
                .hidden()
                .get(LOCALE_KEY)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .flatten();

        overridden.and_then(non_empty).unwrap_or_else(|| self.locale.clone())
    }

    /// Finds `key` in `locale`, then the fallback locale, returning the line and the locale it
    /// came from.
    fn lookup<'a>(&'a self, locale: &str, key: &str) -> Option<(&'a str, String)> {
        let (namespace, key) = split_namespace(key);
        let catalog = if namespace.is_empty() {
            Some(&self.catalog)
        } else {
            self.namespaces.get(namespace)
        }?;

        if let Some(line) = catalog.find(locale, key) {
            return Some((line, locale.to_owned()));
        }
        if self.fallback != locale
            && let Some(line) = catalog.find(&self.fallback, key)
        {
            return Some((line, self.fallback.clone()));
        }

        None
    }
}

/// Splits a namespaced key such as `billing::messages.paid` into its namespace and the key
/// within it.
fn split_namespace(key: &str) -> (&str, &str) {
    key.split_once("::").unwrap_or(("", key))
}

/// Returns `Some` when `value` isn't empty.
fn non_empty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

/// Fills `:name`, `:Name`, and `:NAME` from `replace`.
///
/// Longer keys replace first, and replacement is atomic: a value that contains another key's
/// text is left alone.
fn replace_placeholders(line: &str, replace: &[(&str, &str)]) -> String {
    if replace.is_empty() {
        return line.to_owned();
    }

    let mut substitutions: Vec<(String, String)> = Vec::with_capacity(replace.len() * 3);
    let mut add = |old: String, new: String| {
        if let Some(found) = substitutions.iter_mut().find(|(key, _)| *key == old) {
            found.1 = new;
        } else {
            substitutions.push((old, new));
        }
    };

    for (key, value) in replace {
        add(format!(":{}", upper_first(key)), upper_first(value));
    }
    for (key, value) in replace {
        add(format!(":{}", key.to_uppercase()), value.to_uppercase());
    }
    for (key, value) in replace {
        add(format!(":{key}"), (*value).to_owned());
    }

    substitutions.sort_by_key(|(left, _)| std::cmp::Reverse(left.len()));

    let mut replaced = String::with_capacity(line.len());
    let mut remaining = line;

    while !remaining.is_empty() {
        if let Some((old, new)) = substitutions
            .iter()
            .find(|(old, _)| remaining.starts_with(old.as_str()))
        {
            replaced.push_str(new);
            remaining = &remaining[old.len()..];
        } else {
            let character = remaining.chars().next().expect("a non-empty string has a character");
            replaced.push(character);
            remaining = &remaining[character.len_utf8()..];
        }
    }

    replaced
}

/// Uppercases the first character of `value`.
fn upper_first(value: &str) -> String {
    let mut characters = value.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}
