use super::*;

#[test]
fn failed_workbench_save_does_not_advance_the_host_state() {
    use sf_host_runtime::{WorkbenchPersistence, WorkbenchStoreResult};
    use sf_protocol::workbench::{ConversationViewState, VersionedViewState};
    struct FailingStore;
    impl WorkbenchPersistence for FailingStore {
        fn load(&self) -> std::io::Result<VersionedViewState> {
            Ok(VersionedViewState::default())
        }
        fn compare_and_save(
            &self,
            _: u64,
            _: ConversationViewState,
        ) -> std::io::Result<WorkbenchStoreResult> {
            Err(std::io::Error::other("disk failure"))
        }
    }
    let root = tempfile::tempdir().unwrap();
    let workspace = WorkspaceId::try_new("workspace-failed-save").unwrap();
    let service = BackendService::start(BackendState::new([]).unwrap()).unwrap();
    service
        .register_workspace(
            WorkspaceRegistration::new(
                workspace.clone(),
                "test",
                root.path().to_owned(),
                Arc::new(TestFiles),
            )
            .with_workbench_persistence(Arc::new(FailingStore)),
        )
        .unwrap();
    let session = BackendSession::new(SessionId::try_new("writer").unwrap(), workspace.clone());
    connect(&service, &session, workspace.clone(), 1);
    let event_receiver = service.subscribe(session.clone()).unwrap();
    let result = service.dispatch(
        session.clone(),
        RequestEnvelope {
            request_id: RequestId::try_new("write-failure").unwrap(),
            body: RequestBody::WorkbenchPut(sf_protocol::wire::WorkbenchPutRequest {
                workspace_id: workspace.clone(),
                expected_revision: 0,
                view: serde_json::json!({"show_panel_controls": false}),
            }),
        },
    );
    assert!(result.is_err());
    assert!(event_receiver.try_recv().is_err());
    let current = dispatch(
        &service,
        &session,
        2,
        RequestBody::WorkbenchGet(sf_protocol::wire::WorkbenchGetRequest {
            workspace_id: workspace,
        }),
    );
    assert!(
        matches!(current, ResponseBody::WorkbenchGet(snapshot) if snapshot.revision == 0 && snapshot.view.is_null())
    );
}
