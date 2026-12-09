//! Authenticated encryption with the application's keys.
//!
//! When you need to store a secret and read it back later, such as a user's token for another
//! service, encrypt it. [`encrypt_string`] and [`decrypt_string`] encrypt strings with the
//! application's `APP_KEY`, and [`encrypt`] and [`decrypt`] do the same for any serializable
//! value, as JSON. Decrypting tries the current key, then each key in `APP_PREVIOUS_KEYS`, so you
//! can rotate the key without losing data.
//!
//! ```no_run
//! # fn example(token: &str) -> laravel::Result<()> {
//! let encrypted = laravel::crypt::encrypt_string(token)?;
//!
//! assert_eq!(laravel::crypt::decrypt_string(&encrypted)?, token);
//! # Ok(()) }
//! ```
//!
//! An [`Encrypter`] does the work with explicit keys. It encrypts with AES, either in CBC mode
//! with an HMAC-SHA256 MAC or in GCM mode, into a base64-encoded JSON payload.
//!
//! ```
//! use laravel::crypt::{Cipher, Encrypter};
//!
//! let encrypter = Encrypter::new([7; 32], Cipher::Aes256Cbc)?;
//! let payload = encrypter.encrypt_string("secret")?;
//!
//! assert_eq!(encrypter.decrypt_string(&payload)?, "secret");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! See [Encryption](https://github.com/laravel/rust-framework/blob/0.x/docs/encryption.md).

pub(crate) use laravel_database::crypt::*;
#[cfg(feature = "database")]
#[doc(hidden)]
pub use laravel_database::crypt::{__KeepCiphertext, __decrypt_json, __encrypt_json, __same_json};
#[doc(inline)]
pub use laravel_database::crypt::{
    Cipher, DecryptError, EncryptError, Encrypter, KeyError, decrypt, decrypt_string, encrypt, encrypt_string,
};
#[cfg(feature = "database")]
#[doc(inline)]
pub use laravel_database::crypt::{Encryptable, Encrypted};

/// Signs `message` as one value with the application's current `APP_KEY`, returning lowercase hex.
///
/// This is the keyed signature behind [signed URLs](crate::url::signed_route), available to
/// packages that need to sign something of their own, such as a webhook payload or a download link.
/// Signatures always use the current key. [`verify`] also accepts the keys in
/// `APP_PREVIOUS_KEYS`, so rotating `APP_KEY` leaves links signed before the rotation working.
///
/// # Errors
///
/// Fails when the application has no non-empty `APP_KEY`, such as before `key:generate`.
///
/// # Panics
///
/// Panics outside an application [`Context`](crate::context::Context).
pub fn sign(message: impl AsRef<[u8]>) -> crate::Result<String> {
    let app = &crate::config().app;
    let key = app.key.as_deref().filter(|key| !key.is_empty()).ok_or_else(|| {
        laravel_core::error::fail("cannot sign without an `APP_KEY`: run `cargo run -- key:generate`")
    })?;

    Ok(hmac::sign(key.as_bytes(), [message.as_ref()]))
}

/// Whether `signature` is the lowercase hex [signature](sign) of `message` under the application's
/// current `APP_KEY` or any key in `APP_PREVIOUS_KEYS`, compared in constant time.
///
/// # Panics
///
/// Panics outside an application [`Context`](crate::context::Context).
#[must_use]
pub fn verify(message: impl AsRef<[u8]>, signature: &str) -> bool {
    let app = &crate::config().app;
    let message = message.as_ref();

    app.key
        .iter()
        .chain(&app.previous_keys)
        .map(String::as_str)
        .filter(|key| !key.is_empty())
        .any(|key| hmac::verify(key.as_bytes(), [message], signature))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn application_encryption_accepts_owned_and_borrowed_values() {
        let app = crate::Application::configure()
            .replace_env(crate::config::Env::default())
            .with_config(|config, _| config.app.key = Some(Encrypter::generate_key(Cipher::Aes256Cbc)))
            .create();

        app.scope(async || {
            let values = vec!["Taylor".to_owned(), "Abigail".to_owned()];
            let borrowed = encrypt(&values).unwrap();
            let owned = encrypt(values).unwrap();
            let expected = vec!["Taylor".to_owned(), "Abigail".to_owned()];
            assert_eq!(decrypt::<Vec<String>>(&borrowed).unwrap(), expected);
            assert_eq!(decrypt::<Vec<String>>(&owned).unwrap(), expected);
        })
        .await;
    }

    #[tokio::test]
    async fn signatures_sign_with_the_current_key_and_verify_with_previous_ones() {
        let app = crate::Application::configure()
            .replace_env(crate::config::Env::default())
            .with_config(|config, _| {
                config.app.key = Some("current-app-key".to_owned());
                config.app.previous_keys = vec!["previous-app-key".to_owned()];
            })
            .create();

        app.scope(async || {
            let signature = sign("payload").unwrap();

            // New signatures use the current key only.
            assert_eq!(signature, hmac::sign(b"current-app-key", [b"payload"]));
            assert_ne!(signature, hmac::sign(b"previous-app-key", [b"payload"]));

            // Verification accepts both the current and any previous key.
            assert!(verify("payload", &signature));
            assert!(verify("payload", &hmac::sign(b"previous-app-key", [b"payload"])));

            // A changed message or an unknown key fails.
            assert!(!verify("other", &signature));
            assert!(!verify("payload", &hmac::sign(b"another-key", [b"payload"])));
            assert!(!verify("payload", "not hex"));
        })
        .await;
    }

    #[tokio::test]
    async fn signing_without_a_key_fails() {
        let app = crate::Application::configure()
            .replace_env(crate::config::Env::default())
            .with_config(|config, _| config.app.key = None)
            .create();

        app.scope(async || {
            assert!(sign("payload").is_err());
            assert!(!verify("payload", "00"));
        })
        .await;
    }
}
