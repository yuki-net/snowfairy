use super::*;

/// journal に載っていない `.swap` と `.staging-*` を片付ける。
pub(super) fn clean_leftovers(catalog: &mut ExtensionCatalog) -> Result<(), ExtensionCatalogError> {
    let root = catalog.root().to_path_buf();
    let swap = root.join(SWAP_DIR);
    if swap.is_dir() {
        for entry in fs::read_dir(&swap).map_err(ExtensionCatalogError::Io)? {
            let entry = entry.map_err(ExtensionCatalogError::Io)?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(id) = entry
                .file_name()
                .to_str()
                .and_then(|name| ExtensionPackageId::try_new(name.to_owned()).ok())
            else {
                continue;
            };
            let backup = swap_path(&root, &id);
            let target = resolve(catalog.installed_directory(&id))?;
            if target.is_dir() {
                fs::remove_dir_all(&backup).map_err(ExtensionCatalogError::Io)?;
            } else {
                move_directory(&backup, &target)?;
            }
        }
    }
    let installed = root.join("installed");
    if installed.is_dir() {
        for entry in fs::read_dir(&installed).map_err(ExtensionCatalogError::Io)? {
            let entry = entry.map_err(ExtensionCatalogError::Io)?;
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(STAGING_PREFIX)
            {
                fs::remove_dir_all(entry.path()).map_err(ExtensionCatalogError::Io)?;
            }
        }
    }
    Ok(())
}

pub(crate) fn swap_path(root: &Path, id: &ExtensionPackageId) -> PathBuf {
    root.join(SWAP_DIR).join(id.as_str())
}

pub(super) fn move_directory(from: &Path, to: &Path) -> Result<(), ExtensionCatalogError> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(ExtensionCatalogError::Io)?;
    }
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::CrossesDevices => {
            copy_directory(from, to)?;
            fs::remove_dir_all(from).map_err(ExtensionCatalogError::Io)
        }
        Err(error) => Err(ExtensionCatalogError::Io(error)),
    }
}

fn copy_directory(from: &Path, to: &Path) -> Result<(), ExtensionCatalogError> {
    fs::create_dir_all(to).map_err(ExtensionCatalogError::Io)?;
    for entry in fs::read_dir(from).map_err(ExtensionCatalogError::Io)? {
        let entry = entry.map_err(ExtensionCatalogError::Io)?;
        let path = entry.path();
        let destination = to.join(entry.file_name());
        if path.is_dir() {
            copy_directory(&path, &destination)?;
        } else {
            fs::copy(&path, &destination).map_err(ExtensionCatalogError::Io)?;
        }
    }
    Ok(())
}

pub(super) fn journal_path(root: &Path) -> PathBuf {
    root.join(JOURNAL_FILE)
}

pub(super) fn load(
    root: &Path,
) -> Result<BTreeMap<ExtensionPackageId, PendingInstall>, ExtensionCatalogError> {
    let bytes = match fs::read(journal_path(root)) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(ExtensionCatalogError::Io(error)),
    };
    let document: JournalDocument =
        serde_json::from_slice(&bytes).map_err(ExtensionCatalogError::Invalid)?;
    if document.schema != JOURNAL_SCHEMA {
        return Err(ExtensionCatalogError::UnsupportedSchema(document.schema));
    }
    let mut pending = BTreeMap::new();
    for record in document.pending {
        if pending.insert(record.id.clone(), record).is_some() {
            return Err(ExtensionCatalogError::InvalidEntry);
        }
    }
    Ok(pending)
}

pub(super) fn store(
    root: &Path,
    pending: &BTreeMap<ExtensionPackageId, PendingInstall>,
) -> Result<(), ExtensionCatalogError> {
    fs::create_dir_all(root).map_err(ExtensionCatalogError::Io)?;
    if pending.is_empty() {
        match fs::remove_file(journal_path(root)) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(ExtensionCatalogError::Io(error)),
        }
    }
    let document = JournalDocument {
        schema: JOURNAL_SCHEMA,
        pending: pending.values().cloned().collect(),
    };
    let bytes = serde_json::to_vec_pretty(&document).map_err(ExtensionCatalogError::Invalid)?;
    let mut temporary = tempfile::NamedTempFile::new_in(root).map_err(ExtensionCatalogError::Io)?;
    {
        use io::Write;
        temporary
            .write_all(&bytes)
            .and_then(|()| temporary.as_file().sync_all())
            .map_err(ExtensionCatalogError::Io)?;
    }
    temporary
        .persist(journal_path(root))
        .map_err(|error| ExtensionCatalogError::Io(error.error))?;
    Ok(())
}
