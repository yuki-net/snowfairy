//! 拡張 → Host の `sf.target.*` を提供元の拡張へ中継する。

use std::sync::{Arc, Mutex, Weak};

use serde_json::{Value, json};
use sf_extension_api::v2::{
    INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, RpcError,
    target::{self, TargetDescriptor},
};
use sf_host_extension_runtime::v2::HostMethodHandler;

use super::router::{TargetCallError, TargetRouter};

/// 拡張 → Host の `sf.target.*` を提供元の拡張へ中継する。
///
/// 中継するのは Host だけなので、拡張同士は互いの存在を知らなくてよい。呼び出し元の
/// 拡張自身へ中継すると、同じ接続の応答を待ち合って止まるため拒否する。
pub struct TargetHostRoutes {
    // 接続の transport がこの handler を保持し、router が transport を保持する。
    // ここを強参照にすると `router → transport → handler → router` の循環になり、
    // 最後の `BackendHost` を破棄しても接続と拡張プロセスが回収されない。
    router: Weak<Mutex<TargetRouter>>,
}

impl TargetHostRoutes {
    pub fn new(router: Weak<Mutex<TargetRouter>>) -> Self {
        Self { router }
    }

    fn router(&self) -> Result<Arc<Mutex<TargetRouter>>, RpcError> {
        self.router
            .upgrade()
            .ok_or_else(|| RpcError::new(INTERNAL_ERROR, "target router is unavailable"))
    }
}

impl HostMethodHandler for TargetHostRoutes {
    fn call(
        &self,
        extension: &str,
        method: &str,
        params: Option<&Value>,
    ) -> Result<Value, RpcError> {
        if !method.starts_with("sf.target.") {
            return Err(RpcError::with_data(
                METHOD_NOT_FOUND,
                "the host only serves 'sf.target.*' to extensions",
                json!({ "method": method }),
            ));
        }
        let params = params.cloned().unwrap_or_else(|| json!({}));
        let router = self.router()?;
        let mut router = router
            .lock()
            .map_err(|_| RpcError::new(INTERNAL_ERROR, "target router is unavailable"))?;
        match method {
            // 一覧と作成は特定のターゲットに紐付かない。
            target::LIST_METHOD => {
                let targets: Vec<TargetDescriptor> = router
                    .catalog()
                    .into_iter()
                    .map(|entry| entry.target)
                    .collect();
                Ok(json!({ "targets": targets }))
            }
            target::CREATE_METHOD => {
                let kind = params
                    .get("kind")
                    .and_then(Value::as_str)
                    .ok_or_else(|| RpcError::new(INVALID_PARAMS, "kind is required"))?;
                let label = params.get("label").and_then(Value::as_str);
                router
                    .create(kind, label)
                    .map(|target| json!({ "target": target }))
                    .map_err(|message| RpcError::new(INTERNAL_ERROR, message))
            }
            _ => {
                let target_id = params
                    .get("targetId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| RpcError::new(INVALID_PARAMS, "targetId is required"))?
                    .to_owned();
                if router.provider_of(&target_id) == Some(extension) {
                    return Err(RpcError::with_data(
                        INTERNAL_ERROR,
                        "an extension cannot route a target call back to itself",
                        json!({ "targetId": target_id }),
                    ));
                }
                router
                    .call_with_params(method, params)
                    .map_err(|error| match error {
                        TargetCallError::MissingTarget => {
                            RpcError::new(INVALID_PARAMS, "targetId is required")
                        }
                        TargetCallError::Failed(message) => RpcError::with_data(
                            INTERNAL_ERROR,
                            message,
                            json!({ "targetId": target_id, "method": method }),
                        ),
                    })
            }
        }
    }
}
