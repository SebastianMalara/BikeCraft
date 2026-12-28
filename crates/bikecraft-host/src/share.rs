//! Encrypted project sharing, the same container Studio writes and opens
//! (`docs/specs/encrypted-sharing-studio.md`, `bikecraft share-export`/`share-open`):
//!
//! - file: the ASCII header `BikeCraft share v1` and a newline, a 12-byte random
//!   nonce, then the AES-256-GCM ciphertext of the project's UTF-8 JSON with its
//!   16-byte tag; the header is the associated data;
//! - key: 32 random bytes, base64url without padding (43 characters), never in
//!   the file;
//! - at most 512,000 bytes of JSON before encryption.
//!
//! Everything happens on this device: nothing is sent anywhere, and every copy
//! gets a new key and nonce. Opening authenticates the whole ciphertext before
//! the JSON is parsed.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde_json::Value;

pub const HEADER: &[u8] = b"BikeCraft share v1\n";
pub const NONCE_LEN: usize = 12;
pub const TAG_LEN: usize = 16;
pub const MAX_PLAINTEXT: usize = 512_000;
pub const MAX_FILE_BYTES: usize = HEADER.len() + NONCE_LEN + TAG_LEN + MAX_PLAINTEXT;
/// The file name Studio downloads.
pub const FILE_NAME: &str = "bikecraft.bikecraft-share";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The project is larger than 512,000 bytes of JSON.
    TooLarge,
    /// No random source.
    Random,
    /// Wrong size or header: not a share file.
    Format,
    /// Not a 43-character base64url key of 32 bytes.
    Key,
    /// The key has the right shape and an invalid base64url encoding.
    KeyEncoding,
    /// Wrong key or altered file.
    Authentication,
    /// Decrypted, but the JSON is invalid.
    Project,
    /// Decrypted a valid JSON value other than an object.
    NotObject,
}

impl Error {
    /// Message key: Studio's two dialog errors.
    pub fn key(self) -> &'static str {
        match self {
            Self::TooLarge | Self::Random => "share.exportError",
            _ => "share.importError",
        }
    }
}

/// A fresh encrypted copy and the key to send separately.
pub struct Sealed {
    pub file: Vec<u8>,
    pub key: String,
}

fn random(buf: &mut [u8]) -> Result<(), Error> {
    #[cfg(not(target_family = "wasm"))]
    return getrandom::getrandom(buf).map_err(|_| Error::Random);
    #[cfg(target_family = "wasm")]
    {
        let crypto = web_sys::window()
            .and_then(|w| w.crypto().ok())
            .ok_or(Error::Random)?;
        crypto
            .get_random_values_with_u8_array(buf)
            .map(|_| ())
            .map_err(|_| Error::Random)
    }
}

/// The key's text form: base64url without padding.
pub fn key_text(key: &[u8; 32]) -> String {
    URL_SAFE_NO_PAD.encode(key)
}

/// Read a key as Studio does: surrounding spaces are ignored, then exactly 43
/// base64url characters that decode to 32 bytes and encode back the same.
pub fn key_bytes(text: &str) -> Result<[u8; 32], Error> {
    let t = text.trim();
    if t.len() != 43
        || !t
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(Error::Key);
    }
    let bytes = URL_SAFE_NO_PAD.decode(t).map_err(|_| Error::KeyEncoding)?;
    let key: [u8; 32] = bytes.try_into().map_err(|_| Error::KeyEncoding)?;
    if key_text(&key) != t {
        return Err(Error::KeyEncoding);
    }
    Ok(key)
}

/// Encrypt `plaintext` with `key` and `nonce` into the v1 container.
pub fn seal_with(
    plaintext: &[u8],
    key: &[u8; 32],
    nonce: &[u8; NONCE_LEN],
) -> Result<Vec<u8>, Error> {
    if plaintext.len() > MAX_PLAINTEXT {
        return Err(Error::TooLarge);
    }
    let cipher = Aes256Gcm::new(key.into());
    let sealed = cipher
        .encrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: plaintext,
                aad: HEADER,
            },
        )
        .map_err(|_| Error::Authentication)?;
    let mut out = Vec::with_capacity(HEADER.len() + NONCE_LEN + sealed.len());
    out.extend_from_slice(HEADER);
    out.extend_from_slice(nonce);
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// A new encrypted copy of `document` under a new random key and nonce.
pub fn seal(document: &Value) -> Result<Sealed, Error> {
    // Studio encrypts `JSON.stringify(document)`; the canonical text is the same
    // JSON with sorted keys and JavaScript's number format.
    let plaintext = crate::json::canonical(document);
    if plaintext.len() > MAX_PLAINTEXT {
        return Err(Error::TooLarge);
    }
    let mut key = [0u8; 32];
    let mut nonce = [0u8; NONCE_LEN];
    random(&mut key)?;
    random(&mut nonce)?;
    let file = seal_with(plaintext.as_bytes(), &key, &nonce);
    let text = key_text(&key);
    key.fill(0);
    Ok(Sealed {
        file: file?,
        key: text,
    })
}

/// Open a v1 container with `key_text`: size and header first, then the key,
/// then authentication of the whole ciphertext, and only then the JSON.
pub fn open(bytes: &[u8], key_text: &str) -> Result<Value, Error> {
    let min = HEADER.len() + NONCE_LEN + TAG_LEN;
    if bytes.len() <= min || bytes.len() > MAX_FILE_BYTES || !bytes.starts_with(HEADER) {
        return Err(Error::Format);
    }
    let mut key = key_bytes(key_text)?;
    let cipher = Aes256Gcm::new((&key).into());
    key.fill(0);
    let nonce = &bytes[HEADER.len()..HEADER.len() + NONCE_LEN];
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: &bytes[HEADER.len() + NONCE_LEN..],
                aad: HEADER,
            },
        )
        .map_err(|_| Error::Authentication)?;
    let text = std::str::from_utf8(&plaintext).map_err(|_| Error::Project)?;
    let value: Value = serde_json::from_str(text).map_err(|_| Error::Project)?;
    if !value.is_object() {
        return Err(Error::NotObject);
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn seal_and_open_round_trip_with_fresh_keys() {
        let doc = json!({"schema_version": 1, "geometry": {"name": "Road", "reach": 385.0}});
        let a = seal(&doc).unwrap();
        let b = seal(&doc).unwrap();
        assert_ne!(a.key, b.key, "every copy has its own key");
        assert_ne!(
            a.file[HEADER.len()..HEADER.len() + NONCE_LEN],
            b.file[HEADER.len()..HEADER.len() + NONCE_LEN]
        );
        assert!(a.file.starts_with(HEADER));
        assert_eq!(a.key.len(), 43);
        assert!(
            !a.file.windows(a.key.len()).any(|w| w == a.key.as_bytes()),
            "the key is not in the file"
        );
        assert!(crate::json::same(
            &open(&a.file, &format!("  {}\n", a.key)).unwrap(),
            &doc
        ));
        assert_eq!(open(&a.file, &b.key).unwrap_err(), Error::Authentication);
    }

    #[test]
    fn altered_files_bad_keys_and_sizes_are_refused() {
        let doc = json!({"geometry": {"name": "Road"}});
        let s = seal(&doc).unwrap();
        let mut altered = s.file.clone();
        *altered.last_mut().unwrap() ^= 1;
        assert_eq!(open(&altered, &s.key).unwrap_err(), Error::Authentication);
        let mut header = s.file.clone();
        header[0] = b'b';
        assert_eq!(
            open(&header, &s.key).unwrap_err(),
            Error::Format,
            "the header is checked"
        );
        assert_eq!(open(&s.file[..30], &s.key).unwrap_err(), Error::Format);
        assert_eq!(open(&s.file, "short").unwrap_err(), Error::Key);
        assert_eq!(
            open(&s.file, &format!("{}=", &s.key[..42])).unwrap_err(),
            Error::Key
        );
        let big = json!({"a": "x".repeat(MAX_PLAINTEXT)});
        assert_eq!(seal(&big).err(), Some(Error::TooLarge));
        // An authentic file that is not a project object.
        let key = [7u8; 32];
        let file = seal_with(b"[1,2]", &key, &[1; NONCE_LEN]).unwrap();
        assert_eq!(open(&file, &key_text(&key)).unwrap_err(), Error::NotObject);
    }
}
