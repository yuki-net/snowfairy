//! v2 拡張プロセスの起動、stdio の受け渡し、終了時の回収。
//!
//! 拡張は Host が spawn した子プロセスで、stdin/stdout を 1 行 1 メッセージの
//! 通り道として使う。stderr は Host の標準エラーへ垂れ流さず捨てる
//! （拡張のログが Host のログ欄を埋めないようにする）。
//!
//! 子孫の回収は OS のまとめ役に任せる。Windows は Job Object、それ以外は
//! 専用のプロセスグループで、直接の子ではなくグループ単位で終了する。

use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread,
    time::{Duration, Instant},
};

use protocol_extension_api::v2::MAX_LINE_BYTES;

use super::LinkError;

/// 終了要求から実際に消えるまで待つ上限。
pub const TERMINATION_TIMEOUT: Duration = Duration::from_secs(2);

/// 読み取り側から 1 回の受信で返る結果。
pub(super) enum ChildLine {
    Message(Vec<u8>),
    Timeout,
    /// 読み取りが終わった理由（EOF か IO error）。
    Closed(String),
}

pub(super) struct ChildProcess {
    child: Child,
    /// `None` にすると書き込みスレッドが終わり、拡張の stdin が閉じる。
    stdin: Option<Sender<Vec<u8>>>,
    lines: Receiver<Result<Vec<u8>, String>>,
    /// Windows のみ。job handle を閉じた瞬間に配下が終了する。
    #[cfg(windows)]
    job: Option<super::job::ProcessJob>,
    /// 拡張のプロセスグループ ID（拡張自身の PID）。
    #[cfg(unix)]
    group: i32,
    exited: Option<ExitStatus>,
}

impl ChildProcess {
    pub(super) fn spawn(executable: &Path, args: &[String]) -> Result<Self, LinkError> {
        let mut command = Command::new(executable);
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // 拡張は常駐するため、コンソール window を開かせない。
            command.creation_flags(0x0800_0000);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            // 拡張とその子孫を 1 つのプロセスグループにまとめ、終了時にまとめて落とす。
            command.process_group(0);
        }
        let mut child = command
            .spawn()
            .map_err(|error| LinkError::Spawn(error.to_string()))?;

        #[cfg(windows)]
        let job = match super::job::ProcessJob::new() {
            Ok(job) => {
                // 入れ子 job を許さない環境では割り当てに失敗する。その場合も
                // 直接の子の終了は行えるため、job を持たずに続行する。
                if job.assign(child.id()).is_ok() {
                    Some(job)
                } else {
                    None
                }
            }
            Err(_) => None,
        };
        #[cfg(unix)]
        let group = child.id() as i32;

        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| LinkError::Spawn("extension stdin is unavailable".into()))?;
        let (writer, requests) = channel::<Vec<u8>>();
        thread::spawn(move || {
            while let Ok(bytes) = requests.recv() {
                if stdin.write_all(&bytes).and_then(|_| stdin.flush()).is_err() {
                    break;
                }
            }
        });

        let mut stdout = child
            .stdout
            .take()
            .ok_or_else(|| LinkError::Spawn("extension stdout is unavailable".into()))?;
        let (reader, lines) = channel();
        thread::spawn(move || {
            let mut stdout = BufReader::new(&mut stdout);
            loop {
                let mut line = Vec::new();
                let limit = MAX_LINE_BYTES as u64 + 1;
                match stdout.by_ref().take(limit).read_until(b'\n', &mut line) {
                    // 0 byte は拡張の終了。呼び出し側は close として扱う。
                    Ok(0) => break,
                    Ok(size) if size as u64 <= MAX_LINE_BYTES as u64 => {
                        if reader.send(Ok(line)).is_err() {
                            break;
                        }
                    }
                    Ok(_) => {
                        let _ = reader.send(Err("extension line is too large".into()));
                        break;
                    }
                    Err(error) => {
                        let _ = reader.send(Err(error.to_string()));
                        break;
                    }
                }
            }
        });

        Ok(Self {
            child,
            stdin: Some(writer),
            lines,
            #[cfg(windows)]
            job,
            #[cfg(unix)]
            group,
            exited: None,
        })
    }

    /// 1 行を書き込む。改行は呼び出し側が付ける。
    pub(super) fn write_line(&self, bytes: Vec<u8>) -> Result<(), LinkError> {
        self.stdin
            .as_ref()
            .ok_or_else(|| LinkError::Closed("extension stdin is closed".into()))?
            .send(bytes)
            .map_err(|_| LinkError::Closed("extension process is gone".into()))
    }

    /// 1 メッセージを受け取る。`timeout` を過ぎたら [`ChildLine::Timeout`]。
    pub(super) fn recv(&mut self, timeout: Duration) -> ChildLine {
        match self.lines.recv_timeout(timeout) {
            Ok(Ok(line)) => ChildLine::Message(line),
            Ok(Err(message)) => ChildLine::Closed(message),
            Err(RecvTimeoutError::Timeout) => ChildLine::Timeout,
            Err(RecvTimeoutError::Disconnected) => {
                ChildLine::Closed("extension closed stdout".into())
            }
        }
    }

    /// 拡張が終了していればその状態。まだなら `None`。
    pub(super) fn exited(&mut self) -> Option<ExitStatus> {
        if self.exited.is_none() {
            self.exited = self.child.try_wait().ok().flatten();
        }
        self.exited
    }

    /// 拡張とその子孫を終了し、直接の子の終了を待つ。何度呼んでも安全。
    pub(super) fn terminate(&mut self) {
        // 書き込み側を先に閉じ、正常終了の余地を残してからグループを落とす。
        self.stdin = None;
        #[cfg(unix)]
        {
            // プロセスグループのリーダーは拡張自身。PID 再利用の影響を受けないよう、
            // 直接の子がまだ生きている間にグループごと落とす。
            unsafe { libc::killpg(self.group, libc::SIGKILL) };
        }
        #[cfg(windows)]
        {
            // job handle を閉じると KILL_ON_JOB_CLOSE で配下が終了する。
            self.job = None;
        }
        let _ = self.child.kill();
        let deadline = Instant::now() + TERMINATION_TIMEOUT;
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => {
                    self.exited = Some(status);
                    return;
                }
                Ok(None) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(10));
                }
                _ => {
                    self.exited = self.child.try_wait().ok().flatten();
                    return;
                }
            }
        }
    }
}

impl Drop for ChildProcess {
    fn drop(&mut self) {
        self.terminate();
    }
}
