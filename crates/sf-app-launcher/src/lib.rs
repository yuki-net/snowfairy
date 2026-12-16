//! インストール layout の契約と、staging 済み package の適用。
//!
//! launcher の実体（`snowfairy-launcher`）とアプリ側の更新処理が同じ検証・適用規則を
//! 使うための library。ネットワーク・manifest の取得・更新の同意は持たない
//! （`docs/specs/release.md`）。
//!
//! - [`Verifier`]: 信頼済み公開鍵を持ち、manifest の取得・検証・staging・適用を行う。
//!   アプリは repository の registry で作った `Verifier` を使う。
//! - [`run`]: staging を適用して本体を起動する。launcher の実体が使う。

mod adapter;
#[cfg(test)]
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub use adapter::generation::{
    activate_generation, consented_generation, credentials_dir, data_dir, generation_dir,
    generation_for, prepare_generation, read_generation, record_consent, record_generation,
    write_generation,
};

/// launcher と更新処理の失敗。起動可否の判断にだけ使い、原因は stderr へ出す。
pub struct Error {
    message: String,
}

impl Error {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::new(error.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::new(error.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

const INSTALL_ROOT_FLAG: &str = "--install-root";
const INSTALL_ROOT_ENV: &str = "SNOWFAIRY_INSTALL_ROOT";

pub struct Staged {
    pub version: String,
    /// 軸B（data 世代を上げる破壊的変更）かどうか。
    pub breaking: bool,
    pub directory: PathBuf,
}

pub struct Applied {
    pub version: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StageOptions {
    /// `breaking: true` の配布物を置くことを許すか。同意済みのときだけ true。
    pub allow_breaking: bool,
}

/// `versions/<version>/` へ入れるときの条件。
#[derive(Clone, Copy, Debug, Default)]
pub struct ApplyOptions {
    /// `breaking: true` の配布物を適用することを許すか。同意済みのときだけ true。
    pub allow_breaking: bool,
}

/// 信頼済み公開鍵 registry を持つ検証器。
///
/// 信頼の起点は repository の `tools/release/trusted-keys.json` だけである。配布物に含めた
/// 公開鍵を信頼の起点にしない。launcher は build 時に registry を埋め込む。
pub struct Verifier {
    keys: adapter::manifest::TrustedKeys,
}

impl Verifier {
    pub fn repository() -> Result<Self> {
        Ok(Self {
            keys: adapter::manifest::TrustedKeys::repository()?,
        })
    }

    /// registry の bytes を明示して作る。検証規則を確かめるテストが使う。
    pub fn from_registry(raw: &[u8]) -> Result<Self> {
        Ok(Self {
            keys: adapter::manifest::TrustedKeys::parse(raw)?,
        })
    }

    /// registry の複写。同じ信頼の起点を共有する検証器を作る。
    pub fn clone_verifier(&self) -> Self {
        Self {
            keys: self.keys.clone(),
        }
    }

    /// manifest の bytes を形式と署名で検証し、download に必要な内容を返す。
    ///
    /// 取得そのものはアプリ側が行う。launcher は network をリンクしない。
    pub fn inspect(&self, raw: &[u8]) -> Result<ManifestInfo> {
        adapter::manifest::verify_signature(raw, &self.keys)?;
        let parsed = adapter::manifest::parse(raw)?;
        Ok(ManifestInfo {
            version: parsed.version,
            breaking: parsed.breaking,
            notes_url: parsed.notes_url,
            assets: parsed
                .assets
                .into_iter()
                .map(|(platform, asset)| (platform, asset.source))
                .collect(),
        })
    }

    /// 配布物の署名と SHA-256 を検証する。layout は変えない。
    pub fn verify(&self, distribution: &Path) -> Result<Verified> {
        let verified = adapter::manifest::verify_distribution(distribution, &self.keys)?;
        Ok(Verified {
            version: verified.manifest.version,
            breaking: verified.manifest.breaking,
        })
    }

    /// `staging/<version>/` に置いた適用候補を返す。無ければ `None`。
    pub fn staged(&self, root: &Path, version: &str) -> Result<Option<Staged>> {
        adapter::layout::staged_with_keys(root, version, &self.keys)
    }

    /// staging に置かれた候補を新しい順に返す。検証できない候補は飛ばす。
    pub fn pending_staging(&self, root: &Path) -> Result<Vec<Staged>> {
        let mut pending = Vec::new();
        for version in adapter::layout::candidates(root)? {
            match adapter::layout::staged_with_keys(root, &version, &self.keys) {
                Ok(Some(staged)) => pending.push(staged),
                Ok(None) => {}
                Err(error) => eprintln!("staging の {version} を検証できません: {error}"),
            }
        }
        Ok(pending)
    }

    /// 配布物を検証し、`staging/<version>/` へ原子的に置く。
    ///
    /// 現行 version と同じか古い配布物は置かない。`breaking: true` は同意済み
    /// （`allow_breaking`）のときだけ置く。
    pub fn stage(&self, root: &Path, distribution: &Path, options: StageOptions) -> Result<Staged> {
        adapter::layout::stage_with_keys(root, distribution, &self.keys, options)
    }

    /// `staging/<version>/` を検証して `versions/<version>/` へ入れ、pointer を進める。
    pub fn apply(&self, root: &Path, version: &str, options: ApplyOptions) -> Result<Applied> {
        let platform = platform_name().ok_or_else(|| Error::new("対応していない platform"))?;
        adapter::layout::apply_with_platform(root, version, &platform, &self.keys, options)
    }

    /// 現在の pointer が指す version。pointer が無ければ `None`。
    pub fn current_version(&self, root: &Path) -> Result<Option<String>> {
        adapter::layout::read_pointer(root)
    }
}

pub struct Verified {
    pub version: String,
    pub breaking: bool,
}

/// 署名を検証した manifest の内容。download の対象と同意の判断にだけ使う。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestInfo {
    pub version: String,
    pub breaking: bool,
    pub notes_url: String,
    /// platform 名 → manifest と同じ directory からの相対 file 名。
    pub assets: Vec<(String, String)>,
}

/// 配布物の platform 名。`tools/release` の platform 名と揃える。
pub fn platform_name() -> Option<String> {
    let os = match std::env::consts::OS {
        "windows" => "windows",
        "linux" => "linux",
        "macos" => "macos",
        other => return Some(other.to_owned()),
    };
    Some(format!("{os}-{}", std::env::consts::ARCH))
}

/// `candidate` が `current` より新しいか。比較できない形式では、同じでなければ true。
pub fn is_newer(candidate: &str, current: &str) -> bool {
    adapter::layout::is_newer(candidate, current)
}

/// per-user の install root。`--install-root` を除いた既定値。
///
/// 環境変数 `SNOWFAIRY_INSTALL_ROOT`、`<home>/.snowfairy` の順に決める。
pub fn install_root() -> PathBuf {
    if let Some(explicit) = std::env::var_os(INSTALL_ROOT_ENV) {
        return PathBuf::from(explicit);
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(sf_protocol::app_identity::LAUNCHER.data_directory_name())
}

///
/// `breaking: true` の候補は、アプリが同意を記録した version だけ許可する。同意記録の
/// 無い breaking 候補は拒否し、記録を読めない場合も安全側に倒して拒否する。
fn apply_options_for(root: &Path, version: &str) -> ApplyOptions {
    let allow_breaking = adapter::generation::consented_generation(root, version)
        .map(|consented| consented.is_some())
        .unwrap_or(false);
    ApplyOptions { allow_breaking }
}

/// 適用できる staging の候補を 1 つだけ適用する。
///
/// 新しい順に試し、署名・SHA-256・展開内容が一致した最初の候補だけを採用する。
/// 一致しない候補は削除せず残す（未完了の download を壊さないため）。
///
/// `breaking: true` の候補は、アプリが同意を記録した version だけ適用する。適用できた
/// breaking 版に対してだけ、準備済みの data 世代を現在世代へ進める。
fn apply_pending(root: &Path) -> Result<()> {
    let candidates = adapter::layout::candidates(root)?;
    if candidates.is_empty() {
        return Ok(());
    }
    let verifier = Verifier::repository()?;
    let platform = platform_name().ok_or_else(|| Error::new("対応していない platform"))?;
    for version in candidates {
        let consented = adapter::generation::consented_generation(root, &version).unwrap_or(None);
        let options = apply_options_for(root, &version);
        match adapter::layout::apply_with_platform(
            root,
            &version,
            &platform,
            verifier.keys(),
            options,
        ) {
            Ok(applied) => {
                // 同意済みの breaking 版が実際に起動したので、ここで現在世代を進める。
                if let Some(generation) = consented
                    && let Err(error) =
                        adapter::generation::activate_generation(root, &applied.version)
                {
                    eprintln!("launcher: data 世代を切り替えません: {error} ({generation})");
                }
                eprintln!("launcher: {} を適用しました", applied.version);
                return Ok(());
            }
            // 適用しない候補は pointer を変えないため、既存の version で起動できる。
            Err(error) => eprintln!("launcher: staging の {version} を使いません: {error}"),
        }
    }
    Ok(())
}

impl Verifier {
    fn keys(&self) -> &adapter::manifest::TrustedKeys {
        &self.keys
    }
}

pub fn exit_code(result: Result<u8>) -> ExitCode {
    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("launcher: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
pub(crate) use adapter::launch::{app_command, parse_arguments};
pub use adapter::launch::{launch, run};

#[cfg(test)]
mod tests;
