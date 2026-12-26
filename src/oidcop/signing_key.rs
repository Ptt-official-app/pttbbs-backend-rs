use ed25519_dalek::SECRET_KEY_LENGTH;
use ed25519_dalek::pkcs8::spki::der::asn1::{ObjectIdentifier, OctetStringRef};
use ed25519_dalek::pkcs8::spki::der::{self, Decode, Reader, SliceReader};

use super::ERR_INVALID_SIGNING_KEY;
use super::op::storage::SigningKey;
use crate::gocompat::error::{Error, Result, read_file};
use crate::gocompat::pem;

const ED25519: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.101.112");

/// Loads an ed25519 private key from a PEM (PKCS#8) file.
pub fn load_signing_key(id: &str, path: &str) -> Result<SigningKey> {
    let der = pem::decode(&read_file(path)?).ok_or(ERR_INVALID_SIGNING_KEY)?;
    Ok(SigningKey {
        id: id.to_string(),
        key: parse_pkcs8_private_key(&der)?,
    })
}

/// `x509.ParsePKCS8PrivateKey` for the only kind of key that is accepted. The `pkcs8` crate checks
/// more than Go does, such as the version and what follows the private key.
fn parse_pkcs8_private_key(der: &[u8]) -> Result<ed25519_dalek::SigningKey> {
    let info = PrivateKeyInfo::parse(der).map_err(|error| invalid(format!("key: {error}")))?;
    if info.algorithm != ED25519 {
        return Err(ERR_INVALID_SIGNING_KEY);
    }
    if info.has_parameters {
        return Err(invalid("key parameters".to_string()));
    }
    let seed = SliceReader::new(info.private_key)
        .and_then(|mut reader| <&OctetStringRef>::decode(&mut reader))
        .map_err(|error| invalid(format!("key: {error}")))?
        .as_bytes();
    let seed: &[u8; SECRET_KEY_LENGTH] = seed
        .try_into()
        .map_err(|_| invalid(format!("key length: {}", seed.len())))?;
    Ok(ed25519_dalek::SigningKey::from_bytes(seed))
}

fn invalid(what: String) -> Error {
    Error::from_display(format!("x509: invalid Ed25519 private {what}"))
}

struct PrivateKeyInfo<'a> {
    algorithm: ObjectIdentifier,
    has_parameters: bool,
    private_key: &'a [u8],
}

impl<'a> PrivateKeyInfo<'a> {
    fn parse(der: &'a [u8]) -> der::Result<Self> {
        SliceReader::new(der)?.sequence(|info| {
            // Go reads the version into an int, and does not look at it.
            i64::decode(info)?;
            let (algorithm, has_parameters) = info.sequence(|identifier| {
                let algorithm = ObjectIdentifier::decode(identifier)?;
                let has_parameters = !identifier.is_finished();
                skip_rest(identifier)?;
                der::Result::Ok((algorithm, has_parameters))
            })?;
            let private_key = <&OctetStringRef>::decode(info)?.as_bytes();
            skip_rest(info)?;
            Ok(PrivateKeyInfo {
                algorithm,
                has_parameters,
                private_key,
            })
        })
    }
}

fn skip_rest(reader: &mut SliceReader<'_>) -> der::Result<()> {
    reader.drain(reader.remaining_len())
}
