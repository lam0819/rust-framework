//! HMAC-SHA256 signatures, written as lowercase hex.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::config::app::App;

/// The key that signs, which is always the current key. Previous keys only check values that were
/// signed before the key was rotated. The key is the raw string, including any `base64:` prefix,
/// as Laravel Classic uses it. A missing or empty key signs nothing.
pub fn signing_key(app: &App) -> Option<&[u8]> {
    app.key.as_deref().map(str::as_bytes).filter(|key| !key.is_empty())
}

/// The keys that verify: the current key, then each previous key, skipping empty ones.
pub fn verifying_keys(app: &App) -> impl Iterator<Item = &[u8]> {
    app.key
        .iter()
        .chain(&app.previous_keys)
        .map(String::as_bytes)
        .filter(|key| !key.is_empty())
}

/// The signature of `message` under `key`. The message's parts are signed as one value, in order.
pub fn sign(key: &[u8], message: impl IntoIterator<Item = impl AsRef<[u8]>>) -> String {
    hex::encode(mac(key, message).finalize().into_bytes())
}

/// Whether `signature` is the hex of `message`'s signature under `key`, compared in constant time.
pub fn verify(key: &[u8], message: impl IntoIterator<Item = impl AsRef<[u8]>>, signature: &str) -> bool {
    hex::decode(signature).is_ok_and(|signature| mac(key, message).verify_slice(&signature).is_ok())
}

fn mac(key: &[u8], message: impl IntoIterator<Item = impl AsRef<[u8]>>) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    for part in message {
        mac.update(part.as_ref());
    }

    mac
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 4231, test case 2...
    const KEY: &[u8] = b"Jefe";
    const MESSAGE: &str = "what do ya want for nothing?";
    const SIGNATURE: &str = "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843";

    #[test]
    fn signs_the_parts_as_one_message() {
        assert_eq!(sign(KEY, [MESSAGE]), SIGNATURE);
        assert_eq!(sign(KEY, ["what do ya want ", "for nothing?"]), SIGNATURE);
    }

    #[test]
    fn verifies_only_the_whole_signature_of_the_message_and_key() {
        assert!(verify(KEY, [MESSAGE], SIGNATURE));
        assert!(verify(KEY, ["what do ya want ", "for nothing?"], SIGNATURE));

        assert!(!verify(b"Jeff", [MESSAGE], SIGNATURE));
        assert!(!verify(KEY, ["what do ya want for nothing"], SIGNATURE));
        assert!(!verify(KEY, [MESSAGE], &SIGNATURE[..62]));
        assert!(!verify(KEY, [MESSAGE], "not hex"));
        assert!(!verify(KEY, [MESSAGE], ""));
    }
}
