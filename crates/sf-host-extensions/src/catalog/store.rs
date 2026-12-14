use super::*;

impl ExtensionCatalog {
    /// `root` の目録を読む。file が無ければ空の目録として扱う。
    ///
    /// 壊れた file は空として扱わずに失敗させる。読み直せない目録を黙って
    /// 作り直すと、導入済み拡張の宣言を失うため。
    pub fn open(root: PathBuf) -> Result<Self, ExtensionCatalogError> {
        let entries = load_entries(&root)?;
        Ok(Self { root, entries })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn entries(&self) -> impl Iterator<Item = &ExtensionEntry> {
        self.entries.values()
    }

    pub fn get(&self, id: &ExtensionPackageId) -> Option<&ExtensionEntry> {
        self.entries.get(id)
    }

    /// file から目録を読み直す。
    ///
    /// 同じ state directory を別の入口も使う。memory の写しだけで判断すると、他が書いた
    /// 宣言を見落とすため、状態を変える操作の前後で file を正本にする。
    pub fn reload(&mut self) -> Result<(), ExtensionCatalogError> {
        self.entries = load_entries(&self.root)?;
        Ok(())
    }

    /// 宣言を登録する。同じ `id`・`version`・状態の再登録は目録を変えない。
    ///
    /// 無効化や版の交代は目録の置き換えとして扱い、反映は入口の再起動で行う。
    /// これを冪等にするため、登録は現在の file を lock 内で読み直してから書く。
    /// 同じ宣言でも置き場所だけは用意し直し、途中で消えた directory を残さない。
    pub fn register(
        &mut self,
        entry: ExtensionEntry,
    ) -> Result<Registration, ExtensionCatalogError> {
        fs::create_dir_all(&self.root).map_err(ExtensionCatalogError::Io)?;
        let _lock = ExclusiveFile::acquire(&self.root.join(LOCK_FILE))?;
        let mut entries = load_entries(&self.root)?;
        let result = Self::insert(&mut entries, entry.clone());
        self.prepare_placement(&entry)?;
        if result != Registration::Unchanged {
            write_entries(&self.root, &entries)?;
        }
        self.entries = entries;
        Ok(result)
    }

    /// 有効状態だけを変える。
    ///
    /// 反映は入口の再起動で行う。未導入・非互換の拡張は有効にできないため `None` を
    /// 返し、目録を書き換えない。同じ状態への変更は `Registration::Unchanged`。
    ///
    /// 目録は memory の写しではなく lock 内で file から読み直す。別の入口が書いた
    /// 宣言を、古い memory の写しで上書きしないため。
    pub fn set_enabled(
        &mut self,
        id: &ExtensionPackageId,
        enabled: bool,
    ) -> Result<Option<Registration>, ExtensionCatalogError> {
        fs::create_dir_all(&self.root).map_err(ExtensionCatalogError::Io)?;
        let _lock = ExclusiveFile::acquire(&self.root.join(LOCK_FILE))?;
        let mut entries = load_entries(&self.root)?;
        let Some(current) = entries.get(id) else {
            self.entries = entries;
            return Ok(None);
        };
        if !current.state.is_installed() {
            self.entries = entries;
            return Ok(None);
        }
        let entry = ExtensionEntry::new(
            current.id.clone(),
            current.version.clone(),
            current.state.with_enabled(enabled),
        )
        .with_bundled(current.bundled);
        let result = Self::insert(&mut entries, entry.clone());
        self.prepare_placement(&entry)?;
        if result != Registration::Unchanged {
            write_entries(&self.root, &entries)?;
        }
        self.entries = entries;
        Ok(Some(result))
    }

    fn insert(
        entries: &mut BTreeMap<ExtensionPackageId, ExtensionEntry>,
        entry: ExtensionEntry,
    ) -> Registration {
        match entries.get(&entry.id) {
            Some(current) if current == &entry => Registration::Unchanged,
            Some(_) => {
                entries.insert(entry.id.clone(), entry);
                Registration::Updated
            }
            None => {
                entries.insert(entry.id.clone(), entry);
                Registration::Created
            }
        }
    }

    /// 目録から宣言を取り除く。導入に失敗した package の宣言を戻すためにだけ使う。
    ///
    /// データの置き場所と、その目録を指す file は残す。`register` と違い、失敗しても
    /// 元の宣言を失わないことを優先し、file を書けなければ memory の写しも変えない。
    pub(crate) fn forget(&mut self, id: &ExtensionPackageId) -> Result<(), ExtensionCatalogError> {
        let _lock = ExclusiveFile::acquire(&self.root.join(LOCK_FILE))?;
        let mut entries = load_entries(&self.root)?;
        if entries.remove(id).is_none() {
            self.entries = entries;
            return Ok(());
        }
        write_entries(&self.root, &entries)?;
        self.entries = entries;
        Ok(())
    }

    /// 導入済み package の展開先。読み書きは行わない。
    pub fn installed_directory(
        &self,
        id: &ExtensionPackageId,
    ) -> Result<PathBuf, InvalidExtensionPackageId> {
        directory_under(self.root.join(INSTALLED_DIR), id.as_str())
    }

    /// 拡張データの正本の置き場所。Client 側は再取得可能な cache にだけ持つ。
    pub fn data_directory(
        &self,
        id: &ExtensionPackageId,
    ) -> Result<PathBuf, InvalidExtensionPackageId> {
        directory_under(self.root.join(DATA_DIR), id.as_str())
    }

    /// 宣言に対応する directory を用意する。
    ///
    /// package の展開は別段階なので `installed/<id>/` はここで作らない。空の
    /// directory を置くと「package が入っている」と誤認させるため、実体を置く
    /// 段階が作る。データの置き場所だけを先に用意する。
    ///
    /// `create_dir_all` の成功だけでは実際に作られたと判断しない。Windows の予約
    /// デバイス名など、作成したように見せて何も作らない path があり、その状態で
    /// 目録を書くと拡張データの置き場所を失う。作成後に実在を確かめる。
    fn prepare_placement(&self, entry: &ExtensionEntry) -> Result<(), ExtensionCatalogError> {
        let data = self
            .data_directory(&entry.id)
            .map_err(|_| ExtensionCatalogError::InvalidEntry)?;
        fs::create_dir_all(&data).map_err(ExtensionCatalogError::Io)?;
        if !data.is_dir() {
            return Err(ExtensionCatalogError::InvalidEntry);
        }
        Ok(())
    }
}
