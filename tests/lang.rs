use laravel::Application;
use laravel::config::Env;
use laravel::foundation::StartupError;
use laravel::lang;

use crate::support::TempDir;

/// The same fixtures as the Go and PHP translators' tests.
const FILES: &[(&str, &str)] = &[
    (
        "lang/en.json",
        r#"{
  "Hello": "Hello",
  "Hello :name": "Hello :name",
  "Welcome, :Name": "Welcome, :Name",
  "Goodbye :NAME": "Goodbye :NAME",
  "breeze :foo :foobar": "breeze :foo :foobar",
  "Hello :foo!": "Hello :foo!",
  "HTML <b>bold</b>": "HTML <b>bold</b>"
}"#,
    ),
    (
        "lang/en/messages.json",
        r#"{
  "messages.welcome": "Welcome to the application",
  "messages.welcome_name": "Welcome, :name",
  "messages.apple": "{0} No apples|[1,1] :count apple|[2,*] :count apples",
  "messages.files": "one file|many files",
  "messages.items": "{0} none|[1,*] :count item"
}"#,
    ),
    (
        "lang/en/validation.json",
        r#"{
  "required": "The :attribute field is required."
}"#,
    ),
    ("lang/lv/messages.json", r#"{"messages.only_lv": "Sveiki"}"#),
    ("lang/ru/messages.json", r#"{"messages.files": "файл|файла|файлов"}"#),
    ("lang/zh/messages.json", r#"{"messages.files": "个文件|多个文件"}"#),
    (
        "packages/billing/en/messages.json",
        r#"{"messages.paid": "Invoice :number paid"}"#,
    ),
];

fn application(env: &[(&str, &str)], with_billing: bool) -> (TempDir, Application) {
    let directory = TempDir::with_files("lang", FILES);
    let mut vars = vec![("APP_BASE_PATH", directory.to_str().unwrap())];
    vars.extend_from_slice(env);

    let mut builder = Application::configure().replace_env(Env::from_iter(vars));
    if with_billing {
        builder = builder.with_services(|app| {
            app.lang().add("billing", "packages/billing");
        });
    }

    (directory, builder.create())
}

#[tokio::test]
async fn reads_json_and_group_translations() {
    let (_directory, app) = application(&[], false);

    app.scope(async || {
        assert_eq!(lang::get("Hello", &[]), "Hello");
        assert_eq!(lang::get("HTML <b>bold</b>", &[]), "HTML <b>bold</b>");
        assert_eq!(lang::get("messages.welcome", &[]), "Welcome to the application");

        // A group file may key its lines by the item alone, like a PHP array file.
        assert_eq!(
            lang::get("validation.required", &[("attribute", "name")]),
            "The name field is required."
        );
    })
    .await;
}

#[tokio::test]
async fn a_missing_key_is_the_key_itself() {
    let (_directory, app) = application(&[], false);

    app.scope(async || {
        assert_eq!(lang::get("messages.unknown", &[]), "messages.unknown");
        assert_eq!(lang::get("missing :name", &[("name", "Taylor")]), "missing Taylor");
    })
    .await;
}

#[tokio::test]
async fn replacements_use_laravels_casing() {
    let (_directory, app) = application(&[], false);

    app.scope(async || {
        assert_eq!(lang::get("Hello :name", &[("name", "Taylor")]), "Hello Taylor");
        assert_eq!(lang::get("Welcome, :Name", &[("name", "taylor")]), "Welcome, Taylor");
        assert_eq!(lang::get("Goodbye :NAME", &[("name", "taylor")]), "Goodbye TAYLOR");
    })
    .await;
}

#[tokio::test]
async fn replacements_use_the_longest_key_first_and_do_not_cascade() {
    let (_directory, app) = application(&[], false);

    app.scope(async || {
        assert_eq!(
            lang::get("breeze :foo :foobar", &[("foo", "bar"), ("foobar", "taylor")]),
            "breeze bar taylor"
        );
        assert_eq!(
            lang::get("breeze :foo :foobar", &[("foo", "foo bar baz"), ("foobar", "taylor")]),
            "breeze foo bar baz taylor"
        );
        assert_eq!(
            lang::get("Hello :foo!", &[("foo", "baz:bar"), ("bar", "abcdef")]),
            "Hello baz:bar!"
        );
    })
    .await;
}

#[tokio::test]
async fn a_missing_key_falls_back_to_the_fallback_locale() {
    let (_directory, app) = application(&[("APP_LOCALE", "lv")], false);

    app.scope(async || {
        assert_eq!(lang::get("messages.only_lv", &[]), "Sveiki");
        assert_eq!(lang::get("messages.welcome", &[]), "Welcome to the application");
    })
    .await;
}

#[tokio::test]
async fn the_locale_comes_from_the_environment() {
    let (_directory, app) = application(&[("APP_LOCALE", "lv")], false);

    app.scope(async || assert_eq!(lang::locale(), "lv")).await;
}

#[tokio::test]
async fn set_locale_overrides_the_request_locale() {
    let (_directory, app) = application(&[], false);

    app.scope(async || {
        lang::set_locale("lv");

        assert_eq!(lang::locale(), "lv");
        assert_eq!(lang::get("messages.only_lv", &[]), "Sveiki");
        assert_eq!(lang::get("messages.welcome", &[]), "Welcome to the application");
    })
    .await;

    // The override belongs to that context, not to the application.
    app.scope(async || assert_eq!(lang::locale(), "en")).await;
}

#[tokio::test]
async fn a_choice_uses_explicit_conditions_first() {
    let (_directory, app) = application(&[], false);

    app.scope(async || {
        assert_eq!(lang::choice("messages.apple", 0, &[]), "No apples");
        assert_eq!(lang::choice("messages.apple", 1, &[]), "1 apple");
        assert_eq!(lang::choice("messages.apple", 5, &[]), "5 apples");
    })
    .await;
}

#[tokio::test]
async fn a_choice_uses_the_languages_plural_forms() {
    let (_english, english) = application(&[], false);
    english
        .scope(async || {
            assert_eq!(lang::choice("messages.files", 1, &[]), "one file");
            assert_eq!(lang::choice("messages.files", 2, &[]), "many files");
        })
        .await;

    let (_russian, russian) = application(&[("APP_LOCALE", "ru")], false);
    russian
        .scope(async || {
            assert_eq!(lang::choice("messages.files", 1, &[]), "файл");
            assert_eq!(lang::choice("messages.files", 2, &[]), "файла");
            assert_eq!(lang::choice("messages.files", 5, &[]), "файлов");
            assert_eq!(lang::choice("messages.files", 21, &[]), "файл");
        })
        .await;

    let (_chinese, chinese) = application(&[("APP_LOCALE", "zh")], false);
    chinese
        .scope(async || {
            assert_eq!(lang::choice("messages.files", 1, &[]), "个文件");
            assert_eq!(lang::choice("messages.files", 5, &[]), "个文件");
        })
        .await;
}

#[tokio::test]
async fn a_fallback_line_uses_the_fallback_languages_plural_rule() {
    let (_directory, app) = application(&[("APP_LOCALE", "lv")], false);

    app.scope(async || {
        assert_eq!(lang::choice("messages.files", 1, &[]), "one file");
        assert_eq!(lang::choice("messages.files", 2, &[]), "many files");
    })
    .await;
}

#[tokio::test]
async fn a_choice_replaces_count_unless_the_caller_does() {
    let (_directory, app) = application(&[], false);

    app.scope(async || {
        assert_eq!(lang::choice("messages.apple", 1234, &[]), "1234 apples");
        assert_eq!(
            lang::choice("messages.apple", 1234, &[("count", "1,234")]),
            "1,234 apples"
        );
    })
    .await;
}

#[tokio::test]
async fn a_package_namespace_is_registered_at_boot() {
    let (_directory, app) = application(&[], true);

    app.scope(async || {
        assert_eq!(
            lang::get("billing::messages.paid", &[("number", "123")]),
            "Invoice 123 paid"
        );
        assert_eq!(lang::get("billing::messages.unknown", &[]), "billing::messages.unknown");
    })
    .await;
}

#[test]
fn an_unreadable_translation_file_stops_the_application() {
    let directory = TempDir::with_files("lang-broken", &[("lang/en.json", "{")]);

    let error = Application::configure()
        .replace_env(Env::from_iter([("APP_BASE_PATH", directory.to_str().unwrap())]))
        .try_create()
        .unwrap_err();

    assert!(matches!(error, StartupError::Lang(_)), "{error:?}");
}
