//! 直近の公開宣言とウィンドウ配置のローカルキャッシュ。
//!
//! 低回線・切断時でも画面枠と基本操作を維持し、再接続後は Host の宣言で
//! 置き換える。保存形式は端末ごとの実装（Desktop は file）に任せ、ここでは
//! 有効期限とリセット条件だけを決める。
//!
//! - 宣言の有効期限は [`DECLARATION_CACHE_TTL_SECONDS`]。期限切れでは宣言だけを
//!   捨て、利用者の配置は残す。
//! - `cache_version` が変わったら宣言を捨てる。配置は互換な限り残す。
//! - Host が返した宣言が正本。再接続時は常に応答で置き換え、ローカル配置は
//!   削除しない。宣言に無い ID は描画時に無視する（登録側で解決できなければ出さない）。

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sf_protocol::extension_ui::ChromeLayout;
use sf_protocol::wire::HostExtensionsListResponse;

pub const DECLARATION_CACHE_VERSION: u32 = 1;
pub const DECLARATION_CACHE_TTL_SECONDS: u64 = 7 * 24 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeclarationCacheRecord {
    #[serde(default)]
    pub cache_version: u32,
    /// 接続先 Host の識別子。別 Host の宣言を混ぜないための名前空間。
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub saved_at_unix: u64,
    /// Host が最後に返した宣言。取得前は `None`。
    #[serde(default)]
    pub response: Option<HostExtensionsListResponse>,
    #[serde(default)]
    pub chrome_layout: ChromeLayout,
}

impl Default for DeclarationCacheRecord {
    fn default() -> Self {
        Self {
            cache_version: DECLARATION_CACHE_VERSION,
            scope: None,
            saved_at_unix: 0,
            response: None,
            chrome_layout: ChromeLayout::default(),
        }
    }
}

/// 復元結果。宣言だけが期限・版で無効になりうる。
#[derive(Clone, Debug, PartialEq)]
pub struct RestoredDeclarations {
    pub response: Option<HostExtensionsListResponse>,
    pub chrome_layout: ChromeLayout,
    pub expired: bool,
    pub version_reset: bool,
}

impl DeclarationCacheRecord {
    pub fn restore(self, now_unix: u64) -> RestoredDeclarations {
        self.restore_with_scope(now_unix, None)
    }

    pub fn restore_with_scope(self, now_unix: u64, scope: Option<&str>) -> RestoredDeclarations {
        let scope_reset = self.scope.as_deref() != scope;
        let version_reset = self.cache_version != DECLARATION_CACHE_VERSION || scope_reset;
        let expired = !version_reset
            && now_unix.saturating_sub(self.saved_at_unix) > DECLARATION_CACHE_TTL_SECONDS;
        let mut response = (!version_reset && !expired)
            .then_some(self.response)
            .flatten();
        if let Some(response) = response.as_mut() {
            // キャッシュは停止状態を確定できない。active を知らない値として扱う。
            for extension in &mut response.extensions {
                extension.active = None;
            }
        }
        RestoredDeclarations {
            response,
            chrome_layout: self.chrome_layout.normalized(),
            expired,
            version_reset,
        }
    }
}

/// 保存先。読み書きの失敗は UI を止めず、呼び出し側が警告に留める。
pub trait DeclarationCacheRepository: Send + Sync {
    fn load(&self) -> Result<Option<DeclarationCacheRecord>, String>;
    fn save(&self, record: &DeclarationCacheRecord) -> Result<(), String>;
    fn clear(&self) -> Result<(), String>;
}

/// 複数スレッド（宣言取得と UI 配置保存）が同じ記録を壊さないための入口。
#[derive(Clone)]
pub struct DeclarationCache {
    repository: Arc<dyn DeclarationCacheRepository>,
    scope: Option<String>,
    lock: Arc<Mutex<()>>,
}

impl std::fmt::Debug for DeclarationCache {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeclarationCache")
            .finish_non_exhaustive()
    }
}

impl DeclarationCache {
    pub fn new(repository: Arc<dyn DeclarationCacheRepository>) -> Self {
        Self::scoped(repository, None)
    }

    /// 接続先ごとに宣言を分ける。同じ file に別 Host の宣言を混ぜない。
    pub fn scoped(repository: Arc<dyn DeclarationCacheRepository>, scope: Option<String>) -> Self {
        Self {
            repository,
            scope,
            lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn load(&self) -> Result<Option<RestoredDeclarations>, String> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Ok(self
            .repository
            .load()?
            .map(|record| record.restore_with_scope(now_unix(), self.scope.as_deref())))
    }

    /// 取得に成功した宣言だけを更新する。既存の配置は保つ。
    pub fn store_declarations(&self, response: &HostExtensionsListResponse) -> Result<(), String> {
        self.update(true, |record| {
            record.response = Some(response.clone());
        })
    }

    /// 取得に成功した時点で宣言の有効期限だけを更新する。
    ///
    /// 内容が変わらない取得でも呼ぶ。呼び出し側で間隔を絞り、file を毎回
    /// 書き換えないようにする。
    pub fn touch_declarations(&self) -> Result<(), String> {
        self.update(true, |_| {})
    }

    /// 利用者の配置だけを更新する。宣言の取得前でも保存できる。
    ///
    /// 配置の保存では宣言の有効期限を延ばさない。
    pub fn store_chrome_layout(&self, layout: &ChromeLayout) -> Result<(), String> {
        self.update(false, |record| {
            record.chrome_layout = layout.clone().normalized();
        })
    }

    fn update(
        &self,
        refresh_declarations: bool,
        change: impl FnOnce(&mut DeclarationCacheRecord),
    ) -> Result<(), String> {
        let _guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // 壊れた file で永久に保存できなくならないよう、読み直せない場合は作り直す。
        let mut record = match self.repository.load() {
            Ok(Some(record)) => record,
            Ok(None) => DeclarationCacheRecord::default(),
            Err(error) => {
                eprintln!("宣言キャッシュを読み直せないため作り直します: {error}");
                DeclarationCacheRecord::default()
            }
        };
        if record.cache_version != DECLARATION_CACHE_VERSION
            || record.scope.as_deref() != self.scope.as_deref()
        {
            record = DeclarationCacheRecord {
                chrome_layout: record.chrome_layout,
                ..Default::default()
            };
        }
        change(&mut record);
        record.cache_version = DECLARATION_CACHE_VERSION;
        record.scope = self.scope.clone();
        if refresh_declarations {
            record.saved_at_unix = now_unix();
        }
        self.repository.save(&record)
    }
}

mod declaration_cache_tests;
use declaration_cache_tests::*;
