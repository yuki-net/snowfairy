use super::*;

pub(super) fn write_credentials(
    transaction: &rusqlite::Transaction<'_>,
    records: &[StoredCredential],
) -> Result<(), CredentialStoreError> {
    let mut insert = transaction
        .prepare(
            "INSERT INTO credentials
             (id, client_id, workspace_id, capabilities, digest, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .map_err(CredentialStoreError::Sqlite)?;
    for record in records {
        let capabilities =
            serde_json::to_string(&record.capabilities).map_err(CredentialStoreError::Json)?;
        insert
            .execute(params![
                &record.id,
                &record.client_id,
                record.workspace_id.as_deref(),
                capabilities,
                &record.digest,
                record.expires_at.min(i64::MAX as u64) as i64,
            ])
            .map_err(CredentialStoreError::Sqlite)?;
    }
    Ok(())
}

pub(super) fn write_devices(
    transaction: &rusqlite::Transaction<'_>,
    devices: &[StoredDevice],
) -> Result<(), CredentialStoreError> {
    let mut insert = transaction
        .prepare(
            "INSERT INTO devices
             (id, client_id, name, kind, status, created_at, last_seen_at, approved_at, revoked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )
        .map_err(CredentialStoreError::Sqlite)?;
    for device in devices {
        insert
            .execute(params![
                &device.id,
                &device.client_id,
                &device.name,
                &device.kind,
                status_text(device.status),
                device.created_at as i64,
                device.last_seen_at as i64,
                device.approved_at.map(|value| value as i64),
                device.revoked_at.map(|value| value as i64),
            ])
            .map_err(CredentialStoreError::Sqlite)?;
    }
    Ok(())
}

pub(super) fn status_text(status: DeviceStatus) -> &'static str {
    match status {
        DeviceStatus::Pending => "pending",
        DeviceStatus::Approved => "approved",
        DeviceStatus::Revoked => "revoked",
    }
}

pub(super) fn parse_status(value: &str) -> Result<DeviceStatus, CredentialStoreError> {
    match value {
        "pending" => Ok(DeviceStatus::Pending),
        "approved" => Ok(DeviceStatus::Approved),
        "revoked" => Ok(DeviceStatus::Revoked),
        _ => Err(CredentialStoreError::InvalidData(format!(
            "unknown device status: {value}"
        ))),
    }
}

#[cfg(unix)]
pub(super) fn restrict_permissions(path: &Path) -> Result<(), CredentialStoreError> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(CredentialStoreError::Io)
}

#[cfg(not(unix))]
pub(super) fn restrict_permissions(_: &Path) -> Result<(), CredentialStoreError> {
    Ok(())
}
