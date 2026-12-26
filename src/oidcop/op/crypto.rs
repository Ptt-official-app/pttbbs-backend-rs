//! The codes and opaque tokens: JWE with AES-256-GCM. Earlier versions of the Go backend issued
//! AES-256-CFB, which is still decrypted.

use aes::Aes256;
use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use cfb_mode::BufDecryptor;
use cfb_mode::cipher::KeyIvInit;
use serde::Deserialize;

use super::environment::Environment;
use crate::gocompat::base64::Encoding;
use crate::gocompat::json::encode::write_string;

const KEY_SIZE: usize = 32;
const NONCE_SIZE: usize = 12;
const TAG_SIZE: usize = 16;
const CFB_IV_SIZE: usize = 16;

const KEY_ALGORITHM: &str = "A256GCMKW";
const CONTENT_ALGORITHM: &str = "A256GCM";

pub struct Crypto {
    key: [u8; KEY_SIZE],
    key_id: String,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    enc: String,
    iv: String,
    tag: String,
}

impl Crypto {
    pub fn new(key: [u8; KEY_SIZE], key_id: impl Into<String>) -> Self {
        Crypto {
            key,
            key_id: key_id.into(),
        }
    }

    pub fn encrypt(&self, environment: &impl Environment, text: &str) -> String {
        let mut content_key = [0; KEY_SIZE];
        environment.fill_random(&mut content_key);
        let mut key_nonce = [0; NONCE_SIZE];
        environment.fill_random(&mut key_nonce);
        let (wrapped_key, key_tag) = seal(&self.key, &key_nonce, &content_key, b"");

        let header = Encoding::RawUrl.encode(&self.header(&key_nonce, &key_tag));
        let mut nonce = [0; NONCE_SIZE];
        environment.fill_random(&mut nonce);
        let (content, tag) = seal(&content_key, &nonce, text.as_bytes(), header.as_bytes());

        let encode = |data: &[u8]| Encoding::RawUrl.encode(data);
        [
            header,
            encode(&wrapped_key),
            encode(&nonce),
            encode(&content),
            encode(&tag),
        ]
        .join(".")
    }

    /// The header as go-jose writes it: sorted by name, without an empty `kid`.
    fn header(&self, nonce: &[u8], tag: &[u8]) -> Vec<u8> {
        let nonce = Encoding::RawUrl.encode(nonce);
        let tag = Encoding::RawUrl.encode(tag);
        let mut fields = vec![
            ("alg", KEY_ALGORITHM),
            ("enc", CONTENT_ALGORITHM),
            ("iv", &nonce),
            ("kid", &self.key_id),
            ("tag", &tag),
        ];
        fields.retain(|(_, value)| !value.is_empty());
        let mut out = Vec::new();
        for (name, value) in fields {
            out.push(if out.is_empty() { b'{' } else { b',' });
            write_string(&mut out, name.as_bytes());
            out.push(b':');
            write_string(&mut out, value.as_bytes());
        }
        out.push(b'}');
        out
    }

    /// A CFB text is not authenticated, so any base64 of 16 bytes or more decrypts to something.
    pub fn decrypt(&self, text: &str) -> Option<Vec<u8>> {
        self.decrypt_jwe(text).or_else(|| self.decrypt_cfb(text))
    }

    fn decrypt_jwe(&self, text: &str) -> Option<Vec<u8>> {
        let mut parts = [const { Vec::new() }; 5];
        let mut texts = text.split('.');
        for part in &mut parts {
            *part = Encoding::RawUrl.decode(texts.next()?.as_bytes()).ok()?;
        }
        if texts.next().is_some() {
            return None;
        }
        let [header_json, wrapped_key, nonce, content, tag] = parts;
        let header: Header = serde_json::from_slice(&header_json).ok()?;
        if header.alg != KEY_ALGORITHM || header.enc != CONTENT_ALGORITHM {
            return None;
        }

        let key_nonce = Encoding::RawUrl.decode(header.iv.as_bytes()).ok()?;
        let key_tag = Encoding::RawUrl.decode(header.tag.as_bytes()).ok()?;
        let content_key = open(&self.key, &key_nonce, wrapped_key, &key_tag, b"")?;
        // Like go-jose, this authenticates the canonical encoding of the header.
        let header = Encoding::RawUrl.encode(&header_json);
        open(&content_key, &nonce, content, &tag, header.as_bytes())
    }

    fn decrypt_cfb(&self, text: &str) -> Option<Vec<u8>> {
        let data = Encoding::RawUrl.decode(text.as_bytes()).ok()?;
        let (iv, content) = data.split_at_checked(CFB_IV_SIZE)?;
        let mut content = content.to_vec();
        BufDecryptor::<Aes256>::new_from_slices(&self.key, iv)
            .ok()?
            .decrypt(&mut content);
        Some(content)
    }
}

fn seal(
    key: &[u8; KEY_SIZE],
    nonce: &[u8; NONCE_SIZE],
    text: &[u8],
    aad: &[u8],
) -> (Vec<u8>, Vec<u8>) {
    let mut content = Aes256Gcm::new(key.into())
        .encrypt(&Nonce::from(*nonce), Payload { msg: text, aad })
        .expect("AES-GCM only fails on texts of more than 64 GiB");
    let tag = content.split_off(content.len() - TAG_SIZE);
    (content, tag)
}

fn open(key: &[u8], nonce: &[u8], mut content: Vec<u8>, tag: &[u8], aad: &[u8]) -> Option<Vec<u8>> {
    let nonce: [u8; NONCE_SIZE] = nonce.try_into().ok()?;
    if tag.len() != TAG_SIZE {
        return None;
    }
    content.extend_from_slice(tag);
    let payload = Payload { msg: &content, aad };
    Aes256Gcm::new_from_slice(key)
        .ok()?
        .decrypt(&Nonce::from(nonce), payload)
        .ok()
}
