use sf_protocol::wire::{ClientId, WorkspaceId};

use crate::model::secret::SECRET_BYTES;

pub use sf_protocol::wire::CredentialHandle;
pub use sf_protocol::wire::{CredentialId, InvalidCredentialId};

/// 乱数 16 byte から credential ID を作る。
pub(crate) fn id_from_random_bytes(bytes: &[u8; 16]) -> CredentialId {
    CredentialId::parse(hex_encode(bytes)).expect("generated credential ID is valid")
}

pub(crate) struct CredentialRecord {
    pub(crate) client_id: ClientId,
    /// Workspace 限定 credential の固定先。切り替え可能な credential は持たない。
    pub(crate) workspace_id: Option<WorkspaceId>,
    pub(crate) capabilities: sf_protocol::wire::CapabilitySet,
    pub(crate) digest: [u8; SECRET_BYTES],
    pub(crate) expires_at: u64,
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_id_parser_requires_the_canonical_wire_form() {
        assert!(CredentialId::parse("0123456789abcdef0123456789abcdef").is_ok());
        assert!(CredentialId::parse("short").is_err());
        assert!(CredentialId::parse("0123456789ABCDEF0123456789ABCDEF").is_err());
    }
}
