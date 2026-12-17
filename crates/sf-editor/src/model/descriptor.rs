//! Editor feature の宣言。コマンド宣言はコアの宣言表が持つ。

use crate::id;

pub fn descriptor() -> sf_protocol::extension_ui::FeatureDescriptor {
    // コマンド宣言はコアの宣言表が持つ。ここでは Editor feature の有効化だけを表す。
    sf_protocol::extension_ui::FeatureDescriptor::core(id::FEATURE_EDITOR)
}

pub fn rust_descriptor() -> sf_protocol::extension_ui::FeatureDescriptor {
    sf_protocol::extension_ui::FeatureDescriptor::bundled(
        id::FEATURE_RUST,
        [sf_protocol::extension_ui::ActivationCondition::OnLanguage(
            "rust".into(),
        )],
    )
    .requires("workspace.process")
}
