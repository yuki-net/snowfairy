//! 拡張の入口。導入済み拡張の目録と状態、package・データの置き場所を持つ。
//!
//! ここが扱うのは「どの拡張が入っていて、有効か、非互換か」と「その実体をどこへ置くか」、
//! そして `.sfext` package（zip + `extension.toml`）の読み込みである。読み込みでは manifest
//! が要求する契約と版を Host の提供値と照合し、リリース署名と同じ Ed25519 の規則で署名を
//! 検証する。Wasm ランタイム上での実行はこの crate の対象外（将来段階）。

mod adapter;
mod model;

#[cfg(windows)]
pub use adapter::extension_pty;
pub use adapter::{
    extension_events, extension_panels, extension_targets, extension_v2, extensions,
};
pub use model::manifest_text;
pub use model::{dispatch_policy, extension_paths};

pub use adapter::catalog::{
    CATALOG_SCHEMA, CatalogDocument, ExtensionCatalog, ExtensionCatalogError, ExtensionEntry,
    Registration,
};
pub use adapter::journal::{JOURNAL_SCHEMA, PendingInstall, PendingOperation, PendingPhase};
pub use adapter::package::{
    BUNDLED_EXTENSION, ExtensionLoader, InstallOutcome, MANIFEST_NAME, PACKAGE_SCHEMA,
    PackageCapability, PackageDispatchPolicy, PackageError, PackageFile, PackageKind,
    PackageLocalization, PackageManifest, PayloadCapability, VerifiedPackage,
};
pub use adapter::permissions::CapabilityApprovals;
pub use model::compatibility::{
    ContractId, ContractRequirement, EXTENSION_CONTRACT, HOST_EXTENSION_CONTRACT_VERSION,
    HostContracts, Incompatibility, InvalidContractId,
};
pub use model::declaration::{ExtensionDeclaration, ExtensionDeclarations};
pub use model::id::{ExtensionPackageId, InvalidExtensionPackageId};

/// Host の起動時に、中断した導入・除去を完了または取り消す。
///
/// 目録と `installed/<id>/` の書き込みの間で Host が終了しても、次の起動で
/// 食い違いを残さない。目録を公開する前に呼び、失敗した場合は目録を公開しない。
/// 回復に失敗したまま宣言を配ると、実体の無い「導入済み」を Client に見せる。
pub fn recover_pending_installs(
    catalog: &mut ExtensionCatalog,
) -> Result<usize, ExtensionCatalogError> {
    adapter::journal::recover(catalog)
}
pub use adapter::signature::{SignatureError, TrustedKeys};
pub use model::state::ExtensionState;
pub use model::version::{ExtensionVersion, InvalidExtensionVersion};
