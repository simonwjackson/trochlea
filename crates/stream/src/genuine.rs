//! Whether a file is the one that the makers of yt-dlp signed.

use pgp::{
    composed::{Deserializable, DetachedSignature, SignedPublicKey},
    types::KeyDetails,
};
use sha2::{Digest, Sha256};

/// The key of yt-dlp's releases, from its own repository. A new key needs a new version of the app.
const KEY: &str = include_str!("yt-dlp-key.asc");
const FINGERPRINT: &str = "ac0cbbe6848d6a873464af4e57cf65933b5a7581";
const FILE: &str = "yt-dlp";

/// Why a download is not used.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum NotGenuine {
    #[error("the key cannot be read")]
    Key,
    #[error("the signature cannot be read")]
    Signature,
    #[error("the list of checksums is not signed by yt-dlp")]
    List,
    #[error("the file is not in the signed list")]
    Missing,
    #[error("the file is another one than the signed one")]
    File,
}

#[derive(Debug)]
pub(crate) struct Key(SignedPublicKey);

impl Key {
    /// The one that the app trusts.
    pub fn of_yt_dlp() -> Result<Self, NotGenuine> {
        let key = Self::read(KEY)?;
        let fingerprint = key.0.fingerprint().to_string().to_lowercase();
        (fingerprint == FINGERPRINT)
            .then_some(key)
            .ok_or(NotGenuine::Key)
    }

    pub fn read(text: &str) -> Result<Self, NotGenuine> {
        let (key, _) = SignedPublicKey::from_string(text).map_err(|_| NotGenuine::Key)?;
        Ok(Self(key))
    }

    /// The checksum of yt-dlp in a list that this key signed.
    pub fn checksum(&self, list: &[u8], signature: &[u8]) -> Result<String, NotGenuine> {
        let signature =
            DetachedSignature::from_bytes(signature).map_err(|_| NotGenuine::Signature)?;
        let by_a_part = || {
            self.0.public_subkeys.iter().any(|part| {
                part.verify_bindings(&self.0.primary_key).is_ok()
                    && signature.verify(part, list).is_ok()
            })
        };
        if signature.verify(&self.0, list).is_err() && !by_a_part() {
            return Err(NotGenuine::List);
        }
        String::from_utf8_lossy(list)
            .lines()
            .filter_map(|line| line.split_once("  "))
            .find(|(_, name)| *name == FILE)
            .map(|(checksum, _)| checksum.to_lowercase())
            .ok_or(NotGenuine::Missing)
    }
}

pub(crate) fn has_checksum(file: &[u8], checksum: &str) -> Result<(), NotGenuine> {
    let own: String = Sha256::digest(file)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    (own == checksum.to_lowercase())
        .then_some(())
        .ok_or(NotGenuine::File)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    // The real list of 2026.12.12 and its real signature, as they are on GitHub.
    const LIST: &[u8] = include_bytes!("../tests/release/SHA2-256SUMS");
    const SIGNATURE: &[u8] = include_bytes!("../tests/release/SHA2-256SUMS.sig");

    #[test]
    fn the_real_signature_of_yt_dlp_is_right() {
        let key = Key::of_yt_dlp().unwrap();
        assert_eq!(
            key.checksum(LIST, SIGNATURE).unwrap(),
            "64dc23fcd1838b1c085d20b4e60c63add7d8847f93348f58f28dc91ddf9a07cf"
        );
    }

    #[test]
    fn one_changed_letter_in_the_list_is_noticed() {
        let key = Key::of_yt_dlp().unwrap();
        let mut list = LIST.to_vec();
        list[0] = b'7';
        assert_eq!(key.checksum(&list, SIGNATURE), Err(NotGenuine::List));
        assert_eq!(key.checksum(LIST, b"nonsense"), Err(NotGenuine::Signature));
    }

    #[test]
    fn a_file_needs_its_own_checksum() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(has_checksum(b"", empty), Ok(()));
        assert_eq!(has_checksum(b"x", empty), Err(NotGenuine::File));
    }
}
