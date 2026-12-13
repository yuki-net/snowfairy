use super::*;

#[cfg(feature = "worker")]
impl ExtensionRuntime {
    pub fn deactivate(&mut self, id: &str) -> Result<(), String> {
        let loaded = self
            .loaded
            .remove(id)
            .ok_or_else(|| "extension is not active".to_owned())?;
        let mut loaded = match loaded {
            LoadedExtension::Native(mut extension) => return extension.deactivate(),
            LoadedExtension::Component(component) => component,
        };
        loaded
            .store
            .set_fuel(CALL_FUEL)
            .map_err(|error| error.to_string())?;
        let func = loaded
            .instance
            .get_typed_func::<(), ()>(&mut loaded.store, "deactivate")
            .map_err(|error| error.to_string())?;
        func.call(&mut loaded.store, ())
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// 拡張操作を実行する。payload の検証と操作権限は呼び出し元の契約が担う。
    pub fn dispatch(
        &mut self,
        id: &str,
        operation: &str,
        payload: &str,
        context: &InvocationContext,
    ) -> Result<String, String> {
        if !context.valid()
            || operation.is_empty()
            || operation.len() > 256
            || payload.len() > MAX_DISPATCH_BYTES
        {
            return Err("invalid dispatch request".into());
        }
        let loaded = self.loaded.get_mut(id).ok_or("extension is not active")?;
        let loaded = match loaded {
            LoadedExtension::Native(extension) => {
                return extension.dispatch(operation, payload, context);
            }
            LoadedExtension::Component(component) => component,
        };
        loaded
            .store
            .set_fuel(CALL_FUEL)
            .map_err(|error| error.to_string())?;
        let function = loaded
            .instance
            .get_typed_func::<(&str, &str, &str, &str), (Result<String, String>,)>(
                &mut loaded.store,
                "dispatch",
            )
            .map_err(|_| "extension does not support dispatch v1".to_owned())?;
        let (result,) = function
            .call(
                &mut loaded.store,
                (operation, payload, &context.session, &context.workspace),
            )
            .map_err(|error| error.to_string())?;
        if result
            .as_ref()
            .map_or_else(|error| error.len(), |value| value.len())
            > MAX_DISPATCH_BYTES
        {
            return Err("dispatch response too large".into());
        }
        result
    }

    pub fn handle(&mut self, request: Request) -> Response {
        if matches!(request, Request::Handshake) {
            return Response {
                ok: true,
                error: None,
                lifecycle_version: Some(LIFECYCLE_VERSION.to_owned()),
                pty_version: Some(PTY_VERSION.to_owned()),
                process_info_version: Some(PROCESS_INFO_VERSION.to_owned()),
                dispatch_version: Some(DISPATCH_VERSION.to_owned()),
                native_version: if cfg!(windows) {
                    Some("1.0.0".to_owned())
                } else {
                    None
                },
                result: None,
            };
        }
        if let Request::Dispatch {
            id,
            operation,
            payload,
            context,
        } = request
        {
            return match self.dispatch(&id, &operation, &payload, &context) {
                Ok(result) => Response {
                    ok: true,
                    error: None,
                    lifecycle_version: None,
                    pty_version: None,
                    process_info_version: None,
                    dispatch_version: None,
                    native_version: None,
                    result: Some(result),
                },
                Err(error) => Response {
                    ok: false,
                    error: Some(error),
                    lifecycle_version: None,
                    pty_version: None,
                    process_info_version: None,
                    dispatch_version: None,
                    native_version: None,
                    result: None,
                },
            };
        }
        let result = match request {
            Request::Handshake | Request::Dispatch { .. } => unreachable!(),
            Request::Activate {
                id,
                component,
                require_dispatch,
            } => {
                if component.len() > MAX_COMPONENT_BYTES.div_ceil(3) * 4 {
                    Err("component limit exceeded".into())
                } else {
                    STANDARD
                        .decode(component)
                        .map_err(|_| "invalid component encoding".to_owned())
                        .and_then(|bytes| {
                            self.activate_with_contracts(&id, &bytes, require_dispatch)
                        })
                }
            }
            Request::ActivateNative { .. } => {
                Err("native image requires trusted worker input".into())
            }
            Request::Deactivate { id } => self.deactivate(&id),
            Request::Shutdown => {
                let ids: Vec<_> = self.loaded.keys().cloned().collect();
                let mut failure = None;
                for id in ids {
                    if let Err(error) = self.deactivate(&id) {
                        failure.get_or_insert(error);
                    }
                }
                failure.map_or(Ok(()), Err)
            }
        };
        match result {
            Ok(()) => Response {
                ok: true,
                error: None,
                lifecycle_version: None,
                pty_version: None,
                process_info_version: None,
                dispatch_version: None,
                native_version: None,
                result: None,
            },
            Err(error) => Response {
                ok: false,
                error: Some(error),
                lifecycle_version: None,
                pty_version: None,
                process_info_version: None,
                dispatch_version: None,
                native_version: None,
                result: None,
            },
        }
    }
}
