mod actions;
mod appearance;
mod dialog;
mod input;
mod operations;
mod presentation;
mod requests;
mod sessions;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use sf_app_core::state::ResolvedSettings;
use sf_protocol::ids::ConversationId;
use sf_protocol::terminal::{TerminalError, TerminalInput};
use sf_terminal::state::{RestoredTerminal, TerminalSession};

use appearance::{
    terminal_caret, terminal_font_family, terminal_font_size, terminal_line_height_percent,
    terminal_profile,
};
use requests::{AutoStart, TerminalRequests};
use sessions::{DrainProjection, TerminalSessions};

/// Terminal Resourceの変化。Shellは受信してタブをResource参照へ更新する。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalFeatureEvent {
    /// 新しい Terminal を開始した。
    Started(sf_protocol::terminal::TerminalId),
    /// 新しいタブを開く操作。タブは Shell が1つ増やす。
    NewTabRequested,
}

pub struct TerminalFeature {
    worker: sf_app_shell::runtime::client_adapter::ClientWorker<TerminalSessions>,
    live_sessions: Arc<AtomicBool>,
    pub(super) terminals: Vec<sf_protocol::terminal::TerminalSnapshot>,
    /// 各 Terminal の画面サイズの優先権。フィット表示の判定に使う。
    pub(super) owners: HashMap<String, Option<String>>,
    /// この Client 自身の caller id。owner と比較して優先ウィンドウかを判定する。
    pub(super) caller_id: Option<String>,
    /// 表示文言の解決に使うロケール。設定の locale 変更で切り替える。
    pub(super) locale: sf_ui_kit::localization::Localizer,
    /// `terminals` に適用した最後の版。古い結果で上書きしないために使う。
    projected: u64,
    pub(super) discovered: Vec<sf_protocol::terminal::TerminalSnapshot>,
    pub(super) selected: Option<sf_protocol::terminal::TerminalId>,
    selected_by_context:
        HashMap<(Option<PathBuf>, ConversationId), sf_protocol::terminal::TerminalId>,
    bound_resource: Option<sf_protocol::terminal::TerminalId>,
    pub(super) focus: gpui::FocusHandle,
    pub(super) marked: String,
    /// 左ドラッグで指定したセル範囲。
    pub(super) selection: Option<super::selection::TerminalSelection>,
    /// 左ボタンを押したままこの Terminal 上でドラッグしているか。
    pub(super) selecting: bool,
    /// 端末ごとの送信待ち入力。Text のバッチ化と入力順序を担う。
    pub(super) inputs: Vec<(
        sf_protocol::terminal::TerminalId,
        super::input::TerminalInputQueue,
    )>,
    input_sequence: u64,
    input_flush_scheduled: bool,
    /// 失敗後に再同期付きの再送を 1 回だけ行うための印。
    input_recovery: bool,
    resyncing_inputs: bool,
    /// 再同期を開始したコンテキスト世代。切り替え後の古い結果を捨てるために使う。
    input_epoch: u64,
    /// 入力失敗で表示中のエラー。次の入力成功時に同じ端末の同じ message だけを消す。
    input_error: Option<(sf_protocol::terminal::TerminalId, String)>,
    /// 右クリック／セッション一覧ボタンで開くメニューのアンカー。None のときは閉じている。
    pub(super) context_menu: Option<()>,
    pub(super) context_anchor: Option<gpui::Point<gpui::Pixels>>,
    /// 表示中の共通ダイアログと、その結果の購読。
    pub(super) dialog: Option<gpui::Entity<sf_ui_kit::components::PanelDialog>>,
    pub(super) dialog_subscription: Option<gpui::Subscription>,
    /// ダイアログの対象 Terminal。結果の照合に使う。
    pub(super) dialog_terminal: Option<sf_protocol::terminal::TerminalId>,
    /// 描画に使うフォント設定。設定 UI から変更できるようにする。
    pub(super) font_family: gpui::SharedString,
    pub(super) font_size: f32,
    pub(super) line_height_percent: u8,
    pub(super) caret_shape: sf_protocol::settings::TerminalCaretShape,
    /// Host が許可する Terminal profile。既定プロファイルの解決と例外操作に使う。
    pub(super) profiles: sf_protocol::terminal::TerminalProfiles,
    /// 設定画面へ公開する profile 一覧。設定の供給元と共有する。
    pub(super) profiles_catalog: std::rc::Rc<std::cell::RefCell<super::TerminalProfileCatalog>>,
    /// 設定で選ばれた既定 profile ID。`None` は Host の既定に従う。
    pub(super) default_profile: Option<sf_protocol::terminal::TerminalProfileId>,
    /// ターミナルタブを初めて開いたときの自動起動状態。
    auto_start: AutoStart,
    /// タブ表示後に自動起動を要求されたか。
    pub(super) pending_auto_start: bool,
    /// ターミナルタブが画面に出ているか。表示の切り替えだけでは終了しない。
    pub(super) focus_on_activate: bool,
    tab_visible: bool,
    /// 投影を適用した回数。変化のない通知が投影しないことを検証する。
    #[cfg(test)]
    pub(super) projections: usize,
    /// Host の profile 一覧を読み終えたか。読み終えるまで既定 profile は決めない。
    profiles_loaded: bool,
    /// 非同期 backend が一時的に一覧を返せなかった場合、次の変更通知で再取得する。
    profiles_retry: bool,
    pub(super) last_metrics: Option<sf_ui_kit::components::CellGridMetrics>,
    /// 直近の描画で求めた表示領域の列数・行数。初回起動をこのサイズで行う。
    pub(super) pending_size: Option<(u16, u16)>,
    pub(super) last_size: Option<(sf_protocol::terminal::TerminalId, (u16, u16))>,
    /// 行の内容から shaped line を引き当てるキャッシュ。フォント変更時に捨てる。
    pub(super) line_cache: sf_ui_kit::components::CellGridLineCache,
    /// 出力の notify を frame 単位に集約するための印。render の冒頭で戻す。
    pub(super) pending_output_render: bool,
    /// Terminal出力の表示状態。
    /// None = 未処理（output変更を検知していない）
    /// Some(None) = scroll pending（outputは変更済みだがscroll-followが未完了）
    /// Some(Some((id, revision))) = 完了（scroll-followが成功した）
    pub(super) visible_output: Option<Option<(sf_protocol::terminal::TerminalId, u64)>>,
    pub(super) root: Option<std::path::PathBuf>,
    conversation: ConversationId,
    requests: TerminalRequests,
    pub(super) message: String,
    message_from_drain: bool,
    pub(super) scroll: sf_ui_kit::components::ScrollState,
    /// 幅優先権のないウィンドウでの拡大段階。0 は全画面フィット。
    pub(super) zoom: u8,
}

impl gpui::EventEmitter<TerminalFeatureEvent> for TerminalFeature {}

mod projection_summaries;
