use super::*;

impl SettingsModel {
    /// writer lock を保持したまま共通の文書保存経路を使う。
    pub(super) fn persist_updates(
        &self,
        scope: SettingsScope,
        values: &[(&str, Option<SettingValue>)],
    ) -> Result<(), SettingsError> {
        // 保存中は state を触らない。遅い I/O の間も読み取りは待たせない。
        let (repository, document) = {
            let inner = self.inner.lock().unwrap();
            let owner = inner.owners.get(&scope).ok_or_else(|| {
                SettingsError::new(format!("設定の保存先がありません: {scope:?}"))
            })?;
            let mut document = owner.document.clone();
            let mut changed = false;
            for (key, value) in values {
                if document.values.get(*key) == value.as_ref() {
                    continue;
                }
                changed = true;
                match value {
                    Some(value) => {
                        document.values.insert((*key).to_owned(), value.clone());
                    }
                    None => {
                        document.values.remove(*key);
                    }
                }
            }
            if !changed {
                return Ok(());
            }
            (owner.repository.clone(), document)
        };
        repository.save(&document)?;
        {
            let mut inner = self.inner.lock().unwrap();
            if let Some(owner) = inner.owners.get_mut(&scope) {
                owner.document = document;
            }
        }
        self.publish();
        Ok(())
    }

    /// 変更の購読を開始する。購読中は最新の実効値だけを順に受け取る。
    pub fn subscribe(&self) -> SettingsWatch {
        let (sender, receiver) = mpsc::channel();
        self.inner.lock().unwrap().subscribers.push(sender);
        SettingsWatch(receiver)
    }

    pub(super) fn publish(&self) {
        let resolved = self.resolved();
        let mut inner = self.inner.lock().unwrap();
        inner
            .subscribers
            .retain(|subscriber| subscriber.send(resolved.clone()).is_ok());
    }
}
