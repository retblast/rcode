use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};

pub fn spawn_shell_command(command: String, cwd: PathBuf) -> Receiver<String> {
    let (tx, rx) = mpsc::channel();
    let tx_worker = tx.clone();
    let builder = std::thread::Builder::new().name("rcode-term-cmd".to_string());
    if let Err(err) = builder.spawn(move || {
        let output = Command::new("sh")
            .args(["-c", &command])
            .current_dir(&cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();
        let text = match output {
            Ok(out) => {
                let mut buf = String::from_utf8_lossy(&out.stdout).into_owned();
                let stderr = String::from_utf8_lossy(&out.stderr);
                if !stderr.is_empty() {
                    if !buf.is_empty() && !buf.ends_with('\n') {
                        buf.push('\n');
                    }
                    buf.push_str(&stderr);
                }
                if !out.status.success() {
                    if !buf.is_empty() && !buf.ends_with('\n') {
                        buf.push('\n');
                    }
                    buf.push_str(&format!("[exit {}]\n", out.status));
                } else if !buf.is_empty() && !buf.ends_with('\n') {
                    buf.push('\n');
                }
                buf
            }
            Err(err) => format!("failed to run command: {err}\n"),
        };
        let _ = tx_worker.send(text);
    }) {
        let _ = tx.send(format!("failed to start worker thread: {err}\n"));
    }
    rx
}
