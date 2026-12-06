//! 設定の定義データ。UI はこのデータだけを入力に画面を組み立てる。

use crate::settings::scope::{ScopeKind, SettingsScope};
use crate::settings::value::{Label, SettingOption, SettingValue, ValueKind};

/// 設定キー。定義カタログに存在するキーだけが保存できる。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SettingKey(&'static str);

impl SettingKey {
    pub const fn new(key: &'static str) -> Self {
        Self(key)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

pub const UI_THEME: SettingKey = SettingKey::new("ui.theme");
pub const UI_SYNTAX_THEME: SettingKey = SettingKey::new("ui.syntax-theme");
pub const UI_LOCALE: SettingKey = SettingKey::new("ui.locale");
pub const TERMINAL_FONT_FAMILY: SettingKey = SettingKey::new("terminal.font-family");
pub const TERMINAL_FONT_SIZE: SettingKey = SettingKey::new("terminal.font-size");
pub const TERMINAL_LINE_HEIGHT: SettingKey = SettingKey::new("terminal.line-height-percent");
pub const TERMINAL_CARET_SHAPE: SettingKey = SettingKey::new("terminal.caret-shape");
pub const TERMINAL_DEFAULT_PROFILE: SettingKey = SettingKey::new("terminal.default-profile");
pub const UPDATE_MODE: SettingKey = SettingKey::new("update.mode");
pub const UPDATE_SOURCE: SettingKey = SettingKey::new("update.source");
pub const UPDATE_SOURCE_LOCATION: SettingKey = SettingKey::new("update.source-location");
/// 選択候補の供給元。値そのものではなく、UI が所有する一覧を指す。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionSource {
    /// 定義データが持つ固定候補。
    Values(Vec<SettingOption>),
    /// 登録済みのUIテーマ。
    Themes,
    /// 対応ロケール。
    Locales,
    /// 機能が登録した供給元（[`crate::settings::source::SettingsSourceProvider`]）から取る。
    ///
    /// 候補や既定値が Host の公開情報など実行時の状態に依存する設定は、
    /// その機能が供給者として登録する。定義データは供給元の型を知らない。
    Provided,
}

/// 項目の表示形式。候補の数ではなく、この宣言でコントロールが決まる。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingControl {
    /// 候補から選ぶ。開いたパネルで選ばせる。
    Choice(OptionSource),
    /// 真偽を切り替えるチェックボックス。
    Toggle,
    /// 値を直接入力する欄。数値は数値として保存する。
    Input,
}

/// 1つの設定項目の定義。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingDefinition {
    pub key: SettingKey,
    /// 項目を表示するページID。
    pub page: &'static str,
    /// 表示名の翻訳キー。
    pub label: &'static str,
    /// 補足説明の翻訳キー。
    pub description: Option<&'static str>,
    pub control: SettingControl,
    pub value_kind: ValueKind,
    /// どのスコープまで保存を許すか。定義が無いスコープは保存できない。
    pub scopes: &'static [ScopeKind],
    /// どこにも保存されていないときの値。
    pub default: Option<SettingValue>,
}

impl SettingDefinition {
    pub fn accepts(&self, value: &SettingValue) -> bool {
        if value.kind() != self.value_kind {
            return false;
        }
        match &self.control {
            SettingControl::Choice(OptionSource::Values(options)) => {
                options.iter().any(|option| &option.value == value)
            }
            SettingControl::Choice(_) => true,
            SettingControl::Toggle => matches!(value, SettingValue::Flag(_)),
            SettingControl::Input => match value {
                SettingValue::Text(text) => !text.trim().is_empty(),
                SettingValue::Integer(_) => true,
                SettingValue::Flag(_) => false,
            },
        }
    }

    pub fn allows_scope(&self, scope: &SettingsScope) -> bool {
        self.scopes.contains(&scope.kind())
    }
}

/// 設定ナビの1行。子を持てば折りたためる見出し、持たなければページを開く葉になる。
///
/// 子も同じ型を取るため入れ子の深さに制限はない。アイコンを持てるのは見出し行だけで、
/// 葉はページを指すだけなのでアイコンを持てない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingNode {
    /// この行の直前に区切り線を引く。
    pub separator_before: bool,
    pub kind: SettingNodeKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingNodeKind {
    /// 子を持つ見出し行。自分自身はページを開かない。
    Branch {
        id: &'static str,
        /// 表示名の翻訳キー。
        label: &'static str,
        /// 設定ナビのアイコン名。UI が自前のアイコンカタログで解決する。
        icon: &'static str,
        children: &'static [SettingNode],
    },
    /// 設定ページを開く葉行。表示名はページの定義から取る。
    Page { page: &'static str },
}

impl SettingNode {
    /// ページを開く葉行。見出し行と同じ形で宣言できるようにする。
    pub const fn leaf(page: &'static str) -> Self {
        Self {
            separator_before: false,
            kind: SettingNodeKind::Page { page },
        }
    }

    /// 見出し行のID。葉行は開閉も選択もしないため持たない。
    pub fn branch_id(&self) -> Option<&'static str> {
        match self.kind {
            SettingNodeKind::Branch { id, .. } => Some(id),
            SettingNodeKind::Page { .. } => None,
        }
    }

    /// 見出し行の表示名の翻訳キー。
    pub fn label(&self) -> Option<&'static str> {
        match self.kind {
            SettingNodeKind::Branch { label, .. } => Some(label),
            SettingNodeKind::Page { .. } => None,
        }
    }

    /// 行が指すページ。見出し行は開くページを持たない。
    pub fn page(&self) -> Option<&'static str> {
        match self.kind {
            SettingNodeKind::Branch { .. } => None,
            SettingNodeKind::Page { page } => Some(page),
        }
    }
}

/// ページを表示できる条件。UI はこの宣言だけを評価する。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAvailability {
    /// 常に表示する。
    Always,
    /// 指定した機能の View が稼働している間は表示しない。組み込みの代替ページがある場合に使う。
    UnlessFeatureViewActive {
        owner: &'static str,
        content_type: &'static str,
    },
    /// 指定した供給元が実行時に利用できるときだけ表示する。
    Provided { provider: PageProvider },
}

/// ページの表示条件が参照する供給元。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageProvider {
    WebControl,
    ExtensionSettings,
}

impl PageProvider {
    /// 宣言と評価器が扱う全供給元。追加時は評価器の網羅 match も更新する。
    pub const ALL: &'static [PageProvider] = &[Self::WebControl, Self::ExtensionSettings];
}

/// ページを開いたときの動作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageAction {
    /// Web 接続情報を取り直す。
    RefreshWeb,
}

/// 機能が所有するページ本文の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeaturePage {
    /// 現在の Web 接続情報。
    /// Web の招待と端末管理。
    WebDevices,
    /// 拡張が提供する設定。
    Extensions,
}

/// ページの表示条件が参照してよい機能 ID。
pub const PAGE_FEATURE_TERMINAL: &str = "snowfairy.terminal";
/// ページの表示条件が参照してよい View の content type。
pub const PAGE_VIEW_TERMINAL_GRID: &str = "snowfairy.content.terminal-grid.v1";

const KNOWN_PAGE_FEATURES: &[&str] = &[PAGE_FEATURE_TERMINAL];
const KNOWN_PAGE_VIEWS: &[&str] = &[PAGE_VIEW_TERMINAL_GRID];

/// 実際に設定項目を並べるページ。1ページに1つ以上の項目を持つ。
///
/// 例外として、保存値を持たない接続情報のようなページは
/// [`SettingPageContent::Feature`] とし、項目を持たない。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingPage {
    pub id: &'static str,
    pub label: &'static str,
    pub description: Option<&'static str>,
    pub content: SettingPageContent,
    pub availability: PageAvailability,
    pub on_open: Option<PageAction>,
}

/// ページ本文の供給元。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingPageContent {
    /// 定義データの設定項目から組み立てる。
    Settings,
    /// 機能が所有する実行時の状態を表示する。保存値を持たない。
    Feature(FeaturePage),
}

/// 定義データ一式。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionCatalog {
    nav: Vec<SettingNode>,
    pages: Vec<SettingPage>,
    settings: Vec<SettingDefinition>,
}

impl DefinitionCatalog {
    pub fn new(
        nav: Vec<SettingNode>,
        pages: Vec<SettingPage>,
        settings: Vec<SettingDefinition>,
    ) -> Self {
        Self {
            nav,
            pages,
            settings,
        }
    }

    pub fn nav(&self) -> &[SettingNode] {
        &self.nav
    }

    pub fn pages(&self) -> &[SettingPage] {
        &self.pages
    }

    /// ナビに並ぶ葉を表示順に返す。
    pub fn nav_pages(&self) -> Vec<&SettingPage> {
        let mut ids = Vec::new();
        collect_nav_pages(&self.nav, &mut ids);
        ids.into_iter().filter_map(|id| self.page(id)).collect()
    }

    /// ナビの根から数えた、指定ページを葉に持つ行の祖先。
    ///
    /// 返るのは見出し行だけで、葉そのものは含まない。ナビに無ければ空。
    pub fn nav_path(&self, page: &str) -> Vec<&SettingNode> {
        let mut path = Vec::new();
        if find_nav_path(&self.nav, page, &mut path) {
            path
        } else {
            Vec::new()
        }
    }

    /// ナビツリーを持たず、ナビ末尾へ宣言順で並ぶページ。
    pub fn appended_pages(&self) -> impl Iterator<Item = &SettingPage> {
        let mut ids = Vec::new();
        collect_nav_pages(&self.nav, &mut ids);
        self.pages
            .iter()
            .filter(move |page| !ids.contains(&page.id))
    }

    pub fn settings(&self) -> &[SettingDefinition] {
        &self.settings
    }

    pub fn page(&self, id: &str) -> Option<&SettingPage> {
        self.pages.iter().find(|page| page.id == id)
    }

    pub fn definition(&self, key: SettingKey) -> Option<&SettingDefinition> {
        self.settings
            .iter()
            .find(|definition| definition.key == key)
    }

    /// ページに並べる項目を定義順で返す。
    pub fn settings_of(&self, page: &str) -> impl Iterator<Item = &SettingDefinition> {
        self.settings
            .iter()
            .filter(move |definition| definition.page == page)
    }

    /// ナビ先頭の葉。ナビが空なら宣言順の先頭ページ。
    pub fn first_page(&self) -> Option<&SettingPage> {
        self.nav_pages()
            .into_iter()
            .next()
            .or_else(|| self.pages.first())
    }

    /// ナビゲーションが壊れていないかを検証する。
    pub fn validate(&self) -> Result<(), String> {
        let mut branch_ids: Vec<&'static str> = Vec::new();
        let mut leaf_pages: Vec<&'static str> = Vec::new();
        self.validate_nav(&self.nav, &mut branch_ids, &mut leaf_pages)?;
        for page in &self.pages {
            if self.pages.iter().filter(|p| p.id == page.id).count() > 1 {
                return Err(format!("ページIDが重複しています: {}", page.id));
            }
            match page.availability {
                PageAvailability::Always => {}
                PageAvailability::UnlessFeatureViewActive {
                    owner,
                    content_type,
                } => {
                    if !KNOWN_PAGE_FEATURES.contains(&owner) {
                        return Err(format!(
                            "未知の機能を参照しています: {} -> {}",
                            page.id, owner
                        ));
                    }
                    if !KNOWN_PAGE_VIEWS.contains(&content_type) {
                        return Err(format!(
                            "未知の View を参照しています: {} -> {}",
                            page.id, content_type
                        ));
                    }
                }
                PageAvailability::Provided { .. } => {} // 型で網羅されている。
            }
            // 機能が所有するページは保存値を持たないため、項目を要求しない。
            if page.content == SettingPageContent::Settings
                && self.settings_of(page.id).next().is_none()
            {
                return Err(format!("ページに設定項目がありません: {}", page.id));
            }
        }
        for definition in &self.settings {
            if self
                .settings
                .iter()
                .filter(|other| other.key == definition.key)
                .count()
                > 1
            {
                return Err(format!(
                    "設定キーが重複しています: {}",
                    definition.key.as_str()
                ));
            }
            if self.page(definition.page).is_none() {
                return Err(format!(
                    "設定のページが存在しません: {} -> {}",
                    definition.key.as_str(),
                    definition.page
                ));
            }
            if definition.scopes.is_empty() {
                return Err(format!(
                    "設定にスコープがありません: {}",
                    definition.key.as_str()
                ));
            }
            if let Some(default) = &definition.default
                && !definition.accepts(default)
            {
                return Err(format!(
                    "既定値が定義と一致しません: {}",
                    definition.key.as_str()
                ));
            }
        }
        Ok(())
    }

    fn validate_nav(
        &self,
        nodes: &[SettingNode],
        branch_ids: &mut Vec<&'static str>,
        leaf_pages: &mut Vec<&'static str>,
    ) -> Result<(), String> {
        for node in nodes {
            match node.kind {
                SettingNodeKind::Branch {
                    id,
                    label,
                    icon,
                    children,
                } => {
                    if branch_ids.contains(&id) {
                        return Err(format!("見出しのIDが重複しています: {}", id));
                    }
                    if self.page(id).is_some() {
                        return Err(format!("見出しのIDがページIDと衝突しています: {}", id));
                    }
                    if label.is_empty() {
                        return Err(format!("見出しに表示名がありません: {}", id));
                    }
                    if icon.is_empty() {
                        return Err(format!("見出しにアイコンがありません: {}", id));
                    }
                    if children.is_empty() {
                        return Err(format!("見出しに子がありません: {}", id));
                    }
                    branch_ids.push(id);
                    self.validate_nav(children, branch_ids, leaf_pages)?;
                }
                SettingNodeKind::Page { page } => {
                    if self.page(page).is_none() {
                        return Err(format!(
                            "ナビの行が存在しないページを指しています: {}",
                            page
                        ));
                    }
                    if leaf_pages.contains(&page) {
                        return Err(format!("ナビに同じページが複数あります: {}", page));
                    }
                    leaf_pages.push(page);
                }
            }
        }
        Ok(())
    }
}

/// ナビの葉が指すページIDを表示順に集める。
fn collect_nav_pages(nodes: &[SettingNode], out: &mut Vec<&'static str>) {
    for node in nodes {
        match node.kind {
            SettingNodeKind::Branch { children, .. } => collect_nav_pages(children, out),
            SettingNodeKind::Page { page } => out.push(page),
        }
    }
}

/// 指定ページを葉に持つ行までの経路を引く。見つからなければ false。
fn find_nav_path<'a>(
    nodes: &'a [SettingNode],
    page: &str,
    path: &mut Vec<&'a SettingNode>,
) -> bool {
    for node in nodes {
        match node.kind {
            SettingNodeKind::Branch { children, .. } => {
                path.push(node);
                if find_nav_path(children, page, path) {
                    return true;
                }
                path.pop();
            }
            SettingNodeKind::Page { page: id } => {
                if id == page {
                    return true;
                }
            }
        }
    }
    false
}

/// 表示ラベルの翻訳キーを取り出す。
pub fn label_key(label: Label) -> Option<&'static str> {
    match label {
        Label::Key(key) => Some(key),
        Label::Literal(_) => None,
    }
}
