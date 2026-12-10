//! The `lang` configuration section, which says which language the application translates into.

use super::Section;

/// The application's locales and the directory that holds its translation files.
///
/// [`Lang::from_env`] reads the section from the environment. Read it as
/// `laravel::config().lang`.
///
/// | Field | Environment | Default |
/// | --- | --- | --- |
/// | `locale` | `APP_LOCALE` | `en` |
/// | `fallback_locale` | `APP_FALLBACK_LOCALE` | `en` |
/// | `path` | `LANG_PATH` | the application's `lang` directory |
///
/// A request may translate into another language with
/// `laravel::lang::set_locale`, without changing this section.
///
/// ```
/// use laravel::config::Env;
/// use laravel::config::lang::Lang;
///
/// let env = Env::from_iter([("APP_LOCALE", "fr"), ("APP_FALLBACK_LOCALE", "en")]);
/// let lang = Lang::from_env(&env);
///
/// assert_eq!(lang.locale, "fr");
/// assert_eq!(lang.fallback_locale, "en");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Section)]
pub struct Lang {
    /// The language the application translates into by default, read from `APP_LOCALE`. A request
    /// may override it with `laravel::lang::set_locale`.
    #[env("APP_LOCALE", default = "en")]
    pub locale: String,
    /// The language the translator checks when a key is missing from [`locale`](Lang::locale),
    /// read from `APP_FALLBACK_LOCALE`.
    #[env("APP_FALLBACK_LOCALE", default = "en")]
    pub fallback_locale: String,
    /// The directory that holds the translation files, read from `LANG_PATH`. `None` uses the
    /// `lang` directory under the application's
    /// [base path](crate::config::app::App::base_path).
    #[env("LANG_PATH")]
    pub path: Option<String>,
}
