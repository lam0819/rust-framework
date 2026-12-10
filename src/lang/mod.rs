//! Translate messages with the same `lang` files as Laravel for PHP.
//!
//! A translation lives in the application's `lang` directory, in one of Laravel's two formats:
//!
//! - `lang/{locale}.json` holds JSON-string keys, such as `{"Welcome": "Welcome"}`.
//! - `lang/{locale}/{group}.json` holds a group's keys, either as dotted keys
//!   (`{"messages.welcome": "Welcome"}`) or as items (`{"welcome": "Welcome"}`), like Laravel's
//!   PHP array files.
//!
//! [`get`] returns a line, and [`choice`] returns the plural form for a count:
//!
//! ```no_run
//! use laravel::lang;
//!
//! lang::get("messages.welcome", &[("name", "Taylor")]);
//! lang::choice("messages.apples", 5, &[]);
//! ```
//!
//! With `lang/en/messages.json` holding:
//!
//! ```json
//! {
//!   "messages.welcome": "Welcome, :name",
//!   "messages.apples": "{0} No apples|[1,1] :count apple|[2,*] :count apples"
//! }
//! ```
//!
//! The replacements are Laravel's: `:name` becomes the value as given, `:Name` uppercases its
//! first character, and `:NAME` uppercases all of it. Longer keys replace first, and replacement
//! is atomic, so a value that contains another key's text is left alone.
//!
//! [`choice`] ports Laravel's `MessageSelector`: explicit conditions such as `{0}` and `[1,9]`
//! win, and otherwise the locale's plural rule chooses a plain form. `zh` therefore has one form,
//! `en` has two, and `ru` and `pl` have three.
//!
//! The application translates into [`APP_LOCALE`](crate::config::lang::Lang::locale) by default
//! and falls back to [`APP_FALLBACK_LOCALE`](crate::config::lang::Lang::fallback_locale). A
//! request can translate into another language with [`set_locale`]; the framework does not store
//! that choice in a session or a user column, so the application decides how a request picks its
//! language.
//!
//! A package contributes its own translations under a namespace with
//! [`Registrar::lang`](crate::container::Registrar::lang), such as `billing::messages.paid`.
//!
//! To learn more, check out the [localization guide](https://github.com/laravel/rust-framework/blob/0.x/docs/localization.md).

mod catalog;
mod plural;
mod translator;

pub use self::catalog::{Catalog, LoadError};
pub use self::translator::{Namespaces, Translator};
use crate::context::{Context, Internals as _};

/// Returns the translation of `key`, with `replace` filling `:name`, `:Name`, and `:NAME`
/// placeholders.
///
/// The translator checks the request's locale, then the fallback locale, then returns the key
/// itself. A missing key still has its placeholders replaced.
///
/// # Panics
///
/// Panics outside the application, such as in a task spawned without its
/// [`Context`](crate::context::Context).
#[track_caller]
#[must_use]
pub fn get(key: &str, replace: &[(&str, &str)]) -> String {
    let context = Context::expect("laravel::lang::get()");
    context.part::<Translator>().get(key, replace)
}

/// Returns the plural form of `key` for `count`, with `:count` set unless `replace` sets it.
///
/// The plural rule is that of the language the line came from, so a line found through the
/// fallback locale follows the fallback language's rule.
///
/// # Panics
///
/// Panics outside the application, such as in a task spawned without its
/// [`Context`](crate::context::Context).
#[track_caller]
#[must_use]
pub fn choice(key: &str, count: i64, replace: &[(&str, &str)]) -> String {
    let context = Context::expect("laravel::lang::choice()");
    context.part::<Translator>().choice(key, count, replace)
}

/// Returns the language the current context translates into: the one set by [`set_locale`], or
/// the application's configured locale.
///
/// # Panics
///
/// Panics outside the application, such as in a task spawned without its
/// [`Context`](crate::context::Context).
#[track_caller]
#[must_use]
pub fn locale() -> String {
    let context = Context::expect("laravel::lang::locale()");
    context.part::<Translator>().locale()
}

/// Translates the rest of the current context into `locale`, such as a middleware that picks a
/// language for one request.
///
/// It changes nothing outside the context, so a session or a user preference stays in the
/// application. Set it back, or run the code in a fresh request, to translate into the configured
/// locale again.
///
/// ```no_run
/// use laravel::http::{Middleware, Next, Request, Response};
///
/// struct SetLanguage;
///
/// impl Middleware for SetLanguage {
///     async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
///         laravel::lang::set_locale("fr");
///
///         Ok(next.run(request).await)
///     }
/// }
/// ```
///
/// # Panics
///
/// Panics outside the application, such as in a task spawned without its
/// [`Context`](crate::context::Context).
#[track_caller]
pub fn set_locale(locale: impl Into<String>) {
    crate::context::add_hidden(LOCALE_KEY, locale.into());
}

/// The context value that holds a request's locale override.
const LOCALE_KEY: &str = translator::LOCALE_KEY;
