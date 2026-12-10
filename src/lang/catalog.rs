//! Reading the translation files of a locale, in Laravel's two formats.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Why a translation file can't be read.
///
/// The application refuses to start when one of its `lang` files can't be read or isn't a JSON
/// object whose values are strings.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// A translation file or directory can't be read.
    #[error("{path}: {source}")]
    Read {
        /// The path that can't be read.
        path: PathBuf,
        /// The error the operating system reported.
        #[source]
        source: std::io::Error,
    },
    /// A translation file isn't a JSON object whose values are strings.
    #[error("{path}: {source}")]
    Parse {
        /// The path that isn't valid.
        path: PathBuf,
        /// The error the JSON parser reported.
        #[source]
        source: serde_json::Error,
    },
}

/// The translation lines of every locale that a directory holds.
///
/// A catalog reads the same two kinds of files as Laravel for PHP:
///
/// - `{locale}.json` holds keys and lines, such as `{"Welcome": "Welcome"}`.
/// - `{locale}/{group}.json` holds a group's keys, either as dotted keys
///   (`{"messages.welcome": "Welcome"}`) or as items (`{"welcome": "Welcome"}`), like a PHP
///   array file. An item key is also stored under its dotted `group.key` name, so both lookups
///   find it.
///
/// `laravel::lang::get` normally reads a catalog from the application's `lang` directory for you.
/// Build one directly to give a package its own translations:
///
/// ```
/// use laravel::lang::Catalog;
///
/// let mut catalog = Catalog::from_json("en", r#"{"Hello": "Hello"}"#).unwrap();
/// catalog.add_group("en", "messages", r#"{"welcome": "Welcome"}"#).unwrap();
///
/// assert_eq!(catalog.find("en", "Hello"), Some("Hello"));
/// assert_eq!(catalog.find("en", "messages.welcome"), Some("Welcome"));
/// ```
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    /// The lines of each locale's `{locale}.json`.
    json: BTreeMap<String, BTreeMap<String, String>>,
    /// The lines of each locale's group files, flattened and keyed by the dotted name.
    groups: BTreeMap<String, BTreeMap<String, String>>,
}

impl Catalog {
    /// Returns an empty catalog.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads every translation file beneath `path`.
    ///
    /// A path that doesn't exist, or isn't a directory, is an empty catalog, so an application
    /// without translations still starts. `{locale}.json` files sit directly in `path`, and
    /// `{locale}/{group}.json` files sit in a directory named for their locale.
    ///
    /// # Errors
    ///
    /// Returns an error when a directory or file can't be read, or a file isn't a JSON object
    /// whose values are strings.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, LoadError> {
        let path = path.as_ref();
        let entries = match std::fs::read_dir(path) {
            Ok(entries) => entries,
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(Self::default());
            }
            Err(error) => {
                return Err(LoadError::Read {
                    path: path.to_owned(),
                    source: error,
                });
            }
        };

        let mut catalog = Self::default();
        let mut entries = entries
            .collect::<Result<Vec<_>, _>>()
            .map_err(|source| LoadError::Read {
                path: path.to_owned(),
                source,
            })?;
        entries.sort_by_key(std::fs::DirEntry::file_name);

        for entry in entries {
            let entry_path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();

            if entry_path.is_dir() {
                catalog.load_locale(&entry_path, &name)?;
            } else if let Some(locale) = name.strip_suffix(".json") {
                let lines = read_lines(&entry_path)?;
                catalog.json.entry(locale.to_owned()).or_default().extend(lines);
            }
        }

        Ok(catalog)
    }

    /// Returns a catalog holding one locale's `{locale}.json` lines.
    ///
    /// # Errors
    ///
    /// Returns an error when `json` isn't a JSON object whose values are strings.
    pub fn from_json(locale: &str, json: &str) -> Result<Self, LoadError> {
        let mut catalog = Self::default();
        catalog.json.insert(locale.to_owned(), parse("<catalog>", json)?);

        Ok(catalog)
    }

    /// Adds one of `locale`'s group files to the catalog.
    ///
    /// The file's keys may be items (`{"welcome": "Welcome"}`) or full dotted keys
    /// (`{"messages.welcome": "Welcome"}`); an item key is also stored as `group.key`.
    ///
    /// # Errors
    ///
    /// Returns an error when `json` isn't a JSON object whose values are strings.
    pub fn add_group(&mut self, locale: &str, group: &str, json: &str) -> Result<(), LoadError> {
        let lines = parse("<group>", json)?;
        let into = self.groups.entry(locale.to_owned()).or_default();
        let prefix = format!("{group}.");

        for (key, line) in lines {
            if !key.starts_with(&prefix) {
                into.insert(prefix.clone() + &key, line.clone());
            }
            into.insert(key, line);
        }

        Ok(())
    }

    /// Returns the line for `key` in `locale`, checking `{locale}.json` before the group files.
    ///
    /// Keys with a `namespace::` prefix are not resolved here; the translator strips the
    /// namespace before it looks a key up in the package's catalog.
    #[must_use]
    pub fn find(&self, locale: &str, key: &str) -> Option<&str> {
        self.json
            .get(locale)
            .and_then(|lines| lines.get(key))
            .or_else(|| self.groups.get(locale).and_then(|lines| lines.get(key)))
            .map(String::as_str)
    }

    /// Reads the `{group}.json` files in a locale's directory, named by the directory.
    fn load_locale(&mut self, path: &Path, locale: &str) -> Result<(), LoadError> {
        let entries = std::fs::read_dir(path).map_err(|source| LoadError::Read {
            path: path.to_owned(),
            source,
        })?;

        let mut entries = entries
            .collect::<Result<Vec<_>, _>>()
            .map_err(|source| LoadError::Read {
                path: path.to_owned(),
                source,
            })?;
        entries.sort_by_key(std::fs::DirEntry::file_name);

        for entry in entries {
            let entry_path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry_path.is_dir() {
                continue;
            }
            let Some(group) = name.strip_suffix(".json") else {
                continue;
            };

            let lines = read_lines(&entry_path)?;
            let into = self.groups.entry(locale.to_owned()).or_default();
            let prefix = format!("{group}.");

            for (key, line) in lines {
                if !key.starts_with(&prefix) {
                    into.insert(prefix.clone() + &key, line.clone());
                }
                into.insert(key, line);
            }
        }

        Ok(())
    }
}

/// Reads one JSON file whose values are strings.
fn read_lines(path: &Path) -> Result<BTreeMap<String, String>, LoadError> {
    let data = std::fs::read_to_string(path).map_err(|source| LoadError::Read {
        path: path.to_owned(),
        source,
    })?;

    parse(path, &data)
}

/// Parses a JSON object whose values are strings.
fn parse(path: impl AsRef<Path>, json: &str) -> Result<BTreeMap<String, String>, LoadError> {
    serde_json::from_str(json).map_err(|source| LoadError::Parse {
        path: path.as_ref().to_owned(),
        source,
    })
}
