use std::{path::Path, process::Stdio, time::Duration};

use tokio::{process::Command, time::timeout};

const BUILD_TIMEOUT: Duration = Duration::from_secs(300);
const FAILURE_LINES: usize = 20;

pub(crate) async fn build(root: &Path) -> Result<(), String> {
    let started = std::time::Instant::now();
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    let child = Command::new(npm)
        .args(["run", "build"])
        .current_dir(root.join("web"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| format!("npm run build を開始できません: {error}"))?;
    let output = timeout(BUILD_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| "npm run build がtimeoutしました".to_owned())?
        .map_err(|error| format!("npm run build の待機に失敗しました: {error}"))?;
    if output.status.success() {
        eprintln!("web: built in {}s", started.elapsed().as_secs_f32().round());
        return Ok(());
    }
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let lines: Vec<_> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let tail = lines[lines.len().saturating_sub(FAILURE_LINES)..].join("\n");
    Err(format!("exit code {:?}\n{tail}", output.status.code()))
}
