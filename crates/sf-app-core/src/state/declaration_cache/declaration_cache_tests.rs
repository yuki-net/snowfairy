use super::*;

pub(super) fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Memory(Mutex<Option<DeclarationCacheRecord>>);
    impl DeclarationCacheRepository for Memory {
        fn load(&self) -> Result<Option<DeclarationCacheRecord>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, record: &DeclarationCacheRecord) -> Result<(), String> {
            *self.0.lock().unwrap() = Some(record.clone());
            Ok(())
        }
        fn clear(&self) -> Result<(), String> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    fn response() -> HostExtensionsListResponse {
        serde_json::from_value(serde_json::json!({
            "extensions":[{"id":"dev.example.one","version":"1.0.0","installed":true,"enabled":true,"active":true}],
            "contributions":[]
        }))
        .unwrap()
    }

    fn cached_response() -> HostExtensionsListResponse {
        let mut response = response();
        for extension in &mut response.extensions {
            extension.active = None;
        }
        response
    }

    #[test]
    fn declarations_and_layout_are_stored_independently() {
        let memory = Arc::new(Memory(Mutex::new(None)));
        let cache = DeclarationCache::new(memory.clone());
        let layout = ChromeLayout {
            top_bar: false,
            bottom_bar_height: 48.0,
            ..Default::default()
        };
        cache.store_chrome_layout(&layout).unwrap();
        assert!(cache.load().unwrap().unwrap().response.is_none());

        cache.store_declarations(&response()).unwrap();
        let restored = cache.load().unwrap().unwrap();
        assert_eq!(restored.response, Some(cached_response()));
        assert_eq!(restored.chrome_layout, layout);
        assert!(!restored.expired);
    }

    #[test]
    fn expired_declarations_are_dropped_but_the_layout_survives() {
        let memory = Arc::new(Memory(Mutex::new(Some(DeclarationCacheRecord {
            cache_version: DECLARATION_CACHE_VERSION,
            scope: None,
            saved_at_unix: 1,
            response: Some(response()),
            chrome_layout: ChromeLayout {
                top_bar: false,
                ..Default::default()
            },
        }))));
        let cache = DeclarationCache::new(memory);
        let restored = cache.load().unwrap().unwrap();
        assert!(restored.expired);
        assert!(restored.response.is_none());
        assert!(!restored.chrome_layout.top_bar);
    }

    #[test]
    fn version_mismatch_resets_declarations_and_keeps_compatible_layout() {
        let record = DeclarationCacheRecord {
            cache_version: DECLARATION_CACHE_VERSION + 1,
            scope: None,
            saved_at_unix: now_unix(),
            response: Some(response()),
            chrome_layout: ChromeLayout {
                bottom_bar_height: 64.0,
                ..Default::default()
            },
        };
        let restored = record.restore(now_unix());
        assert!(restored.version_reset);
        assert!(restored.response.is_none());
        assert_eq!(restored.chrome_layout.bottom_bar_height, 64.0);
    }

    struct CorruptOnce {
        failed: std::sync::atomic::AtomicBool,
        record: Mutex<Option<DeclarationCacheRecord>>,
    }

    impl DeclarationCacheRepository for CorruptOnce {
        fn load(&self) -> Result<Option<DeclarationCacheRecord>, String> {
            if !self.failed.swap(true, std::sync::atomic::Ordering::SeqCst) {
                return Err("corrupt".into());
            }
            Ok(self.record.lock().unwrap().clone())
        }
        fn save(&self, record: &DeclarationCacheRecord) -> Result<(), String> {
            *self.record.lock().unwrap() = Some(record.clone());
            Ok(())
        }
        fn clear(&self) -> Result<(), String> {
            *self.record.lock().unwrap() = None;
            Ok(())
        }
    }

    #[test]
    fn a_corrupt_cache_is_replaced_by_the_next_save() {
        let repository = Arc::new(CorruptOnce {
            failed: std::sync::atomic::AtomicBool::new(false),
            record: Mutex::new(None),
        });
        let cache = DeclarationCache::new(repository);
        cache.store_declarations(&response()).unwrap();
        assert_eq!(
            cache.load().unwrap().unwrap().response,
            Some(cached_response())
        );
    }

    #[test]
    fn saving_the_layout_does_not_extend_the_declaration_ttl() {
        let memory = Arc::new(Memory(Mutex::new(Some(DeclarationCacheRecord {
            cache_version: DECLARATION_CACHE_VERSION,
            scope: None,
            saved_at_unix: 1,
            response: Some(response()),
            chrome_layout: ChromeLayout::default(),
        }))));
        let cache = DeclarationCache::new(memory);
        cache
            .store_chrome_layout(&ChromeLayout {
                top_bar: false,
                ..Default::default()
            })
            .unwrap();
        let record = cache.load().unwrap().unwrap();
        assert!(record.expired);
        assert!(record.response.is_none());
        assert!(!record.chrome_layout.top_bar);
    }

    #[test]
    fn touching_an_unchanged_fetch_extends_the_declaration_ttl() {
        let memory = Arc::new(Memory(Mutex::new(Some(DeclarationCacheRecord {
            cache_version: DECLARATION_CACHE_VERSION,
            scope: None,
            saved_at_unix: now_unix().saturating_sub(DECLARATION_CACHE_TTL_SECONDS + 60),
            response: Some(response()),
            chrome_layout: ChromeLayout::default(),
        }))));
        let cache = DeclarationCache::new(memory);
        assert!(cache.load().unwrap().unwrap().expired);
        cache.touch_declarations().unwrap();
        assert!(
            !cache.load().unwrap().unwrap().expired,
            "同じ内容の取得でも有効期限を更新する"
        );
    }

    #[test]
    fn another_host_cannot_reuse_the_cached_declarations() {
        let memory = Arc::new(Memory(Mutex::new(Some(DeclarationCacheRecord {
            cache_version: DECLARATION_CACHE_VERSION,
            scope: Some("host-a".into()),
            saved_at_unix: now_unix(),
            response: Some(response()),
            chrome_layout: ChromeLayout::default(),
        }))));
        let cache = DeclarationCache::scoped(memory, Some("host-b".into()));
        let restored = cache.load().unwrap().unwrap();
        assert!(restored.version_reset);
        assert!(restored.response.is_none());
    }

    #[test]
    fn storing_new_declarations_keeps_the_current_layout() {
        let memory = Arc::new(Memory(Mutex::new(None)));
        let cache = DeclarationCache::new(memory);
        cache
            .store_chrome_layout(&ChromeLayout {
                top_bar: false,
                ..Default::default()
            })
            .unwrap();
        cache.store_declarations(&response()).unwrap();
        let restored = cache.load().unwrap().unwrap();
        assert!(!restored.chrome_layout.top_bar);
        assert!(restored.response.is_some());
    }
}
