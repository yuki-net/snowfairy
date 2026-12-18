use super::*;

#[test]
fn reads_do_not_wait_for_a_slow_save() {
    struct SlowRepository {
        document: Mutex<SettingsDocument>,
        started: mpsc::Sender<()>,
        release: Mutex<Receiver<()>>,
    }

    impl SettingsRepository for SlowRepository {
        fn load(&self) -> Result<SettingsDocument, SettingsError> {
            Ok(self.document.lock().unwrap().clone())
        }

        fn save(&self, document: &SettingsDocument) -> Result<(), SettingsError> {
            self.started.send(()).unwrap();
            self.release.lock().unwrap().recv().unwrap();
            *self.document.lock().unwrap() = document.clone();
            Ok(())
        }
    }

    let (started, started_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let model = Arc::new(SettingsModel::new(SettingsContext::new()));
    model
        .attach(
            SettingsScope::User,
            Arc::new(SlowRepository {
                document: Mutex::new(SettingsDocument::empty(SettingsScope::User)),
                started,
                release: Mutex::new(release_rx),
            }),
        )
        .unwrap();

    let writer_model = model.clone();
    let writer = std::thread::spawn(move || {
        writer_model.set(
            SettingsScope::User,
            UI_THEME,
            SettingValue::text("snowfairy.white"),
        )
    });
    started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(model.resolved().theme(), "snowfairy.dark");
    release.send(()).unwrap();
    writer.join().unwrap().unwrap();
    assert_eq!(model.resolved().theme(), "snowfairy.white");
}
