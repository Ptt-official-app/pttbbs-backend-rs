use std::path::PathBuf;

use ed25519_dalek::SigningKey;
use ed25519_dalek::pkcs8::EncodePrivateKey;
use ed25519_dalek::pkcs8::spki::der::pem::LineEnding;
use serde_json::Value;

use super::*;
use crate::go_test;
use crate::gocompat::base64::Encoding;
use crate::testutil::mongo_dbname;
use crate::types::OIDC_OP_SIGNING_KEY_FILE;

/// `t.TempDir()`
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{}-{name}", mongo_dbname()));
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn write(&self, name: &str, content: impl AsRef<[u8]>) -> String {
        std::fs::write(self.0.join(name), content).unwrap();
        self.path(name)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn test_new_storage_signing_key() {
    let t = go_test!("TestNewStorage_SigningKey");
    let _state = crate::types::testinit::set_is_test();

    let priv_key = SigningKey::from_bytes(&[3; 32]);
    let dir = TempDir::new("signing-key");
    let key_file = dir.write(
        "signing.pem",
        priv_key.to_pkcs8_pem(LineEnding::LF).unwrap(),
    );

    t.run("from file: same key after restart", || {
        OIDC_OP_SIGNING_KEY_FILE.set(key_file);

        let s1 = Storage::new().unwrap();
        let s2 = Storage::new().unwrap();

        assert_eq!(s1.signing_key.key, priv_key);
        assert_eq!(s1.signing_key.key, s2.signing_key.key);
        assert_eq!(
            s1.signing_key.key.verifying_key(),
            s2.signing_key.key.verifying_key()
        );
    });

    t.run("no file: random key", || {
        OIDC_OP_SIGNING_KEY_FILE.set(String::new());

        let s1 = Storage::new().unwrap();
        let s2 = Storage::new().unwrap();

        assert_ne!(s1.signing_key.key, s2.signing_key.key);
    });

    t.run("invalid file", || {
        OIDC_OP_SIGNING_KEY_FILE.set(dir.write("bad.pem", "not a pem"));
        assert_eq!(Storage::new().err(), Some(ERR_INVALID_SIGNING_KEY));

        let missing = dir.path("missing.pem");
        OIDC_OP_SIGNING_KEY_FILE.set(missing.clone());
        let error = Storage::new().err().unwrap();
        assert_eq!(
            error.to_string(),
            format!("open {missing}: no such file or directory")
        );
    });

    OIDC_OP_SIGNING_KEY_FILE.reset();
}

/// The files and what Go makes of them come from `tools/oidcop/signing_keys_test.go`.
#[test]
fn key_files_are_read_like_go() {
    let text = std::fs::read("tests/fixtures/oidcop/signing_keys.json").unwrap();
    let records: Vec<Value> = serde_json::from_slice(&text).unwrap();
    assert!(records.len() > 50);
    let dir = TempDir::new("key-files");
    for record in records {
        let text = |name: &str| record[name].as_str().unwrap();
        let name = text("name");
        let content = Encoding::Std.decode(text("file").as_bytes()).unwrap();
        match load_signing_key("key_id", &dir.write("key.pem", content)) {
            Ok(key) => {
                assert_eq!(text("error"), "", "{name}");
                let public_key = key.key.verifying_key().to_bytes();
                let public_key: String = public_key.iter().map(|b| format!("{b:02x}")).collect();
                assert_eq!(public_key, text("public_key"), "{name}");
            }
            // The other errors have another text.
            Err(error) if text("error") == ERR_INVALID_SIGNING_KEY.to_string() => {
                assert_eq!(error, ERR_INVALID_SIGNING_KEY, "{name}");
            }
            Err(error) => assert_ne!(text("error"), "", "{name}: {error}"),
        }
    }
}
