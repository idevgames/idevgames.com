//! The cookie encryption key.
//!
//! `IDG_COOKIE_SECRET` is expanded exactly the way Rocket derived its private
//! cookie key (`cookie::Key::derive_from`), under the same `cookie` crate and
//! `secure` features, so sessions issued by the previous server decrypt here.

use topcoat::{
    context::{Cx, context},
    cookie::Key,
};

/// The process-wide key, installed on the router at startup.
#[derive(Clone)]
pub struct CookieKey(pub Key);

impl CookieKey {
    /// Derives the key from the base64 secret Rocket accepted: 32 decoded bytes
    /// expand into the signing/encryption pair, 64 bytes are used directly.
    pub fn from_secret(secret: &str) -> Result<Self, String> {
        use base64::Engine as _;
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(secret.trim())
            .map_err(|error| format!("IDG_COOKIE_SECRET is not valid base64: {error}"))?;
        if decoded.len() < 32 {
            return Err(format!(
                "IDG_COOKIE_SECRET decodes to {} bytes; at least 32 are required \
                 (generate one with `openssl rand -base64 32`)",
                decoded.len()
            ));
        }
        if decoded.iter().all(|byte| *byte == 0) {
            return Err("IDG_COOKIE_SECRET decodes to all zeroes; generate a real secret".into());
        }
        // Rocket used a 512-bit value directly and expanded a 256-bit one; keep
        // both paths so an existing deployment's cookie key is unchanged.
        let key = if decoded.len() >= 64 {
            Key::from(&decoded[..64])
        } else {
            Key::derive_from(&decoded)
        };
        Ok(Self(key))
    }
}

pub fn cookie_key(cx: &Cx) -> &Key {
    &context::<CookieKey>(cx).0
}
