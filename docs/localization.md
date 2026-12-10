# Localization

- [Introduction](#introduction)
- [Configuration](#configuration)
- [Loading translations](#loading-translations)
- [Retrieving translations](#retrieving-translations)
    - [Replacements](#replacements)
    - [Pluralization](#pluralization)
- [The request locale](#the-request-locale)
- [Package translations](#package-translations)

<a name="introduction"></a>
## Introduction

`laravel::lang` translates messages with the same files, placeholders, and plural rules as
Laravel for PHP. It reads the application's `lang` directory, so a project that already has PHP
or Go translations can use them unchanged.

<a name="configuration"></a>
## Configuration

The `lang` section holds the application's language, its fallback language, and the directory
that holds its translation files:

| Field | Environment | Default |
| --- | --- | --- |
| `locale` | `APP_LOCALE` | `en` |
| `fallback_locale` | `APP_FALLBACK_LOCALE` | `en` |
| `path` | `LANG_PATH` | `{APP_BASE_PATH}/lang` |

Set them in the environment, or change the section in a config file:

```rust
use laravel::config::config;

fn configure() {
    config().lang.locale = "fr".to_owned();
}
```

<a name="loading-translations"></a>
## Loading translations

The translator reads both kinds of file Laravel uses:

- `lang/{locale}.json` holds JSON-string keys, such as `{"Welcome": "Welcome"}`.
- `lang/{locale}/{group}.json` holds a group's keys, either as dotted keys
  (`{"messages.welcome": "Welcome"}`) or as items (`{"welcome": "Welcome"}`), like Laravel's PHP
  array files. An item key is also readable as `group.key`.

An application without a `lang` directory still starts; it translates every key to the key
itself. A malformed JSON file stops the application from starting, so a broken translation is
found before a request is served.

<a name="retrieving-translations"></a>
## Retrieving translations

Call `lang::get` with a key and any replacements:

```rust
use laravel::lang;

let welcome = lang::get("messages.welcome", &[("name", "Taylor")]);
```

The translator checks the request's locale, then the fallback locale, then returns the key. A key
that isn't found still has its placeholders replaced, which makes missing translations visible
without breaking the page.

<a name="replacements"></a>
### Replacements

Replacements are Laravel's:

| Placeholder | Value |
| --- | --- |
| `:name` | The value as given |
| `:Name` | The value with its first character uppercased |
| `:NAME` | The value uppercased |

Longer keys replace first, so `:foobar` wins over `:foo`. Replacement is atomic: a value that
contains another key's text is left alone, so replacing `:foo` with `baz:bar` does not then
replace `:bar`.

<a name="pluralization"></a>
### Pluralization

`lang::choice` chooses the form that matches a count:

```rust
use laravel::lang;

lang::choice("messages.apples", 5, &[]);
```

With `lang/en/messages.json` holding:

```json
{
  "messages.apples": "{0} No apples|[1,1] :count apple|[2,*] :count apples"
}
```

`choice` sets `:count` to the count unless the caller sets it. The translator ports Laravel's
`MessageSelector`: explicit conditions such as `{0}`, `{1.3}`, `[1,9]`, and `[4,*]` win first,
and otherwise the locale's plural rule chooses a plain form. `zh` therefore has one form, `en`
has two, and `ru` and `pl` have three. A line found through the fallback locale follows the
fallback language's plural rule.

<a name="the-request-locale"></a>
## The request locale

The application translates into `lang.locale` by default. A request can translate into another
language with `lang::set_locale`, such as from middleware that reads a header or a route
parameter:

```rust
use laravel::http::{Middleware, Next, Request, Response};
use laravel::lang;

struct SetLanguage;

impl Middleware for SetLanguage {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        lang::set_locale("fr");

        Ok(next.run(request).await)
    }
}
```

The override belongs to the current context, which is one request, command, job, or
`Application::scope`. The framework does not touch the session or a user column; how a request
picks its language stays in the application.

<a name="package-translations"></a>
## Package translations

A package contributes translations under its own namespace from its service provider:

```rust
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

struct Billing;

impl ServiceProvider for Billing {
    fn register(&self, app: &mut Registrar) {
        app.lang().add("billing", "packages/billing/lang");
    }
}
```

The directory has the same layout as the application's `lang` directory: `{locale}.json` and
`{locale}/{group}.json`. Look a line up as `billing::messages.paid`:

```rust
lang::get("billing::messages.paid", &[("number", "123")]);
```

A relative path resolves against the application's
[base path](configuration.md). A package that embeds its files in the binary can build a
`laravel::lang::Catalog` instead and register it with `app.lang().add_catalog("billing", catalog)`.
