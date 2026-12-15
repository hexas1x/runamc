//! Offline accounts: a username in, a deterministic UUID and a dummy token out.

use md5::{Digest, Md5};
use uuid::Uuid;

/// An offline account. No Microsoft auth involved.
#[derive(Debug, Clone)]
pub struct OfflineAccount {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
}

impl OfflineAccount {
    pub fn new(username: impl Into<String>) -> Self {
        let username = username.into();
        let uuid = offline_uuid(&username);
        Self {
            username,
            uuid,
            access_token: "0".to_string(),
        }
    }
}

/// Minecraft's offline UUID: MD5 of `"OfflinePlayer:<name>"`, marked as v3.
pub fn offline_uuid(username: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{username}").as_bytes());

    let digest = hasher.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest);

    // RFC 4122 version 3 (name-based, MD5) and the IETF variant.
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    Uuid::from_bytes(bytes).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_is_deterministic_and_v3() {
        let a = offline_uuid("Steve");
        let b = offline_uuid("Steve");
        assert_eq!(a, b);

        let parsed = Uuid::parse_str(&a).unwrap();
        assert_eq!(parsed.get_version_num(), 3);
    }

    #[test]
    fn different_names_differ() {
        assert_ne!(offline_uuid("Steve"), offline_uuid("Alex"));
    }
}
