use super::*;

pub(super) fn check_once(root: &Path, policy: &UpdatePolicy, verifier: &Verifier) -> UpdateStatus {
    if policy.mode == UpdateMode::Off {
        return UpdateStatus::Idle;
    }
    if policy.source.uses_location() && policy.location.is_none() {
        return UpdateStatus::Failed {
            message: "配布元の場所が未設定です".to_owned(),
        };
    }
    let source = match policy.source() {
        Ok(source) => source,
        Err(error) => {
            return UpdateStatus::Failed {
                message: error.to_string(),
            };
        }
    };
    let current = verifier
        .current_version(root)
        .ok()
        .flatten()
        .unwrap_or_default();
    let remote = match fetch_manifest(&source, verifier) {
        Ok(remote) => remote,
        Err(error) => {
            return UpdateStatus::Failed {
                message: error.to_string(),
            };
        }
    };
    if !current.is_empty() && !sf_app_launcher::is_newer(&remote.version, &current) {
        return UpdateStatus::Idle;
    }
    // 既に検証済みで staging にある同じ版は、download も通知もやり直さない。
    // pointer は次の launcher 起動まで旧版のままなので、毎回「新着」と誤認しやすい。
    if verifier
        .staged(root, &remote.version)
        .ok()
        .flatten()
        .is_some()
    {
        return match sf_app_launcher::consented_generation(root, &remote.version) {
            Ok(Some(_)) => UpdateStatus::Staged {
                version: remote.version,
                breaking: true,
            },
            _ => UpdateStatus::Staged {
                version: remote.version,
                breaking: false,
            },
        };
    }
    // 通知のみのモードでは download しない。適用は利用者の操作から行う。
    if policy.mode == UpdateMode::Notify {
        return UpdateStatus::Available {
            version: remote.version,
            notes_url: remote.notes_url,
        };
    }
    // 軸B は同意なしに download・staging しない。何が reset されるかを示して同意を取る。
    if remote.breaking {
        let current_generation = sf_app_launcher::read_generation(root).unwrap_or(1);
        return UpdateStatus::Breaking {
            version: remote.version,
            notes_url: remote.notes_url,
            current_generation,
        };
    }
    // 軸A は署名と SHA-256 を検証して staging まで進める。breaking は受け付けない。
    match fetch_and_stage(
        root,
        &source,
        verifier,
        StageOptions {
            allow_breaking: false,
        },
        |manifest: &RemoteManifest| {
            // 再取得した manifest が、通知した version より古ければ受け付けない。
            // 通知と違う版を staging しない。
            !manifest.breaking && !sf_app_launcher::is_newer(&remote.version, &manifest.version)
        },
    ) {
        Ok(Some(staged)) => UpdateStatus::Staged {
            version: staged.version,
            breaking: false,
        },
        Ok(None) => UpdateStatus::Idle,
        Err(error) => UpdateStatus::Failed {
            message: error.to_string(),
        },
    }
}

/// 同意済みの軸B。新しい data 世代を並置し、staging へ置く。
pub(super) fn consent_once(
    root: &Path,
    policy: &UpdatePolicy,
    verifier: &Verifier,
    version: &str,
) -> UpdateStatus {
    let source = match policy.source() {
        Ok(source) => source,
        Err(error) => {
            return UpdateStatus::Failed {
                message: error.to_string(),
            };
        }
    };
    let staged = fetch_and_stage(
        root,
        &source,
        verifier,
        StageOptions {
            allow_breaking: true,
        },
        |manifest: &RemoteManifest| manifest.version == version && manifest.breaking,
    );
    let staged = match staged {
        Ok(Some(staged)) => staged,
        Ok(None) => {
            return UpdateStatus::Failed {
                message: "同意した version の配布物が見つかりません".to_owned(),
            };
        }
        Err(error) => {
            return UpdateStatus::Failed {
                message: error.to_string(),
            };
        }
    };
    // 新しい世代を用意し、同意済みとして記録する。現在世代の pointer はまだ進めない。
    // 適用は次の launcher が行い、実際に起動したときだけ世代を切り替える。
    // どちらかが失敗したら staging の候補を消す。残すと次の確認が同意待ちに入れず、
    // 再同意できないまま候補だけが停滞する。
    let generation = match sf_app_launcher::prepare_generation(root) {
        Ok(generation) => generation,
        Err(error) => {
            discard_staged(root, &staged.version);
            return UpdateStatus::Failed {
                message: error.to_string(),
            };
        }
    };
    if let Err(error) = sf_app_launcher::record_consent(root, &staged.version, generation) {
        discard_staged(root, &staged.version);
        return UpdateStatus::Failed {
            message: error.to_string(),
        };
    }
    UpdateStatus::Staged {
        version: staged.version,
        breaking: true,
    }
}

/// 同意処理が失敗したときに、適用予定にしない staging 候補を消す。
pub(super) fn discard_staged(root: &Path, version: &str) {
    let _ = std::fs::remove_dir_all(root.join("staging").join(version));
}
