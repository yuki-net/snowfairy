use super::*;

impl TargetRouter {
    /// 拡張が提供するターゲットの作成。提供元の選択 UI は #634 で扱うため、
    /// 現時点では接続済みの拡張のうち ID 順で最初のものへ送る。
    pub fn create(&mut self, kind: &str, label: Option<&str>) -> Result<TargetDescriptor, String> {
        let extension = self
            .transports
            .keys()
            .next()
            .cloned()
            .ok_or_else(|| "no extension provides targets".to_owned())?;
        let mut params = json!({ "kind": kind });
        if let Some(label) = label {
            params["label"] = json!(label);
        }
        let value = self.request_via(&extension, target::CREATE_METHOD, params)?;
        self.refresh(&extension)?;
        serde_json::from_value(value["target"].clone())
            .map_err(|error| format!("sf.target.create result is invalid: {error}"))
    }

    pub fn destroy(&mut self, target_id: &str) -> Result<(), String> {
        self.request_with(target_id, target::DESTROY_METHOD, &target_params(target_id))?;
        if let Some(extension) = self.registry.provider_of(target_id).map(str::to_owned) {
            // 破棄後の状態を台帳へ反映する。取得に失敗しても破棄自体は成立している。
            let _ = self.refresh(&extension);
        }
        Ok(())
    }

    pub fn status(&mut self, target_id: &str) -> Result<TargetStatus, String> {
        let value =
            self.request_with(target_id, target::STATUS_METHOD, &target_params(target_id))?;
        parse::<TargetStatusResult>(value, target::STATUS_METHOD).map(|result| result.status)
    }

    pub fn ports(&mut self, target_id: &str) -> Result<Vec<TargetPort>, String> {
        let value =
            self.request_with(target_id, target::PORTS_METHOD, &target_params(target_id))?;
        parse::<TargetPortsResult>(value, target::PORTS_METHOD).map(|result| result.ports)
    }

    pub fn exec_start(&mut self, params: TargetExecStartParams) -> Result<String, String> {
        let target_id = params.target_id.clone();
        let value = self.request_with(&target_id, target::EXEC_START_METHOD, &params)?;
        parse::<TargetExecStartResult>(value, target::EXEC_START_METHOD)
            .map(|result| result.exec_id)
    }

    pub fn exec_cancel(&mut self, target_id: &str, exec_id: &str) -> Result<(), String> {
        let params = TargetExecCancelParams {
            target_id: target_id.to_owned(),
            exec_id: exec_id.to_owned(),
        };
        self.request_with(target_id, target::EXEC_CANCEL_METHOD, &params)
            .map(|_| ())
    }

    pub fn term_open(&mut self, params: TargetTermOpenParams) -> Result<String, String> {
        let target_id = params.target_id.clone();
        let value = self.request_with(&target_id, target::TERM_OPEN_METHOD, &params)?;
        parse::<TargetTermOpenResult>(value, target::TERM_OPEN_METHOD)
            .map(|result| result.terminal_id)
    }

    pub fn term_input(&mut self, params: TargetTermInputParams) -> Result<(), String> {
        let target_id = params.target_id.clone();
        self.request_with(&target_id, target::TERM_INPUT_METHOD, &params)
            .map(|_| ())
    }

    pub fn term_resize(&mut self, params: TargetTermResizeParams) -> Result<(), String> {
        let target_id = params.target_id.clone();
        self.request_with(&target_id, target::TERM_RESIZE_METHOD, &params)
            .map(|_| ())
    }

    pub fn term_close(&mut self, target_id: &str, terminal_id: &str) -> Result<(), String> {
        let params = TargetTermCloseParams {
            target_id: target_id.to_owned(),
            terminal_id: terminal_id.to_owned(),
        };
        self.request_with(target_id, target::TERM_CLOSE_METHOD, &params)
            .map(|_| ())
    }

    pub fn fs_read(&mut self, target_id: &str, path: &str) -> Result<TargetFsReadResult, String> {
        let params = TargetFsReadParams {
            target_id: target_id.to_owned(),
            path: path.to_owned(),
        };
        let value = self.request_with(target_id, target::FS_READ_METHOD, &params)?;
        parse(value, target::FS_READ_METHOD)
    }

    pub fn fs_write(
        &mut self,
        target_id: &str,
        path: &str,
        bytes_base64: &str,
    ) -> Result<(), String> {
        let params = TargetFsWriteParams {
            target_id: target_id.to_owned(),
            path: path.to_owned(),
            bytes_base64: bytes_base64.to_owned(),
        };
        self.request_with(target_id, target::FS_WRITE_METHOD, &params)
            .map(|_| ())
    }

    pub fn git_status(
        &mut self,
        target_id: &str,
        path: Option<&str>,
    ) -> Result<TargetGitStatusResult, String> {
        let params = TargetGitStatusParams {
            target_id: target_id.to_owned(),
            path: path.map(str::to_owned),
        };
        let value = self.request_with(target_id, target::GIT_STATUS_METHOD, &params)?;
        parse(value, target::GIT_STATUS_METHOD)
    }

    pub fn git_diff(
        &mut self,
        target_id: &str,
        path: Option<&str>,
        staged: bool,
    ) -> Result<TargetGitDiffResult, String> {
        let params = TargetGitDiffParams {
            target_id: target_id.to_owned(),
            path: path.map(str::to_owned),
            staged,
        };
        let value = self.request_with(target_id, target::GIT_DIFF_METHOD, &params)?;
        parse(value, target::GIT_DIFF_METHOD)
    }
}
