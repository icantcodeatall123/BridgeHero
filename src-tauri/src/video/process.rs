//! Running yt-dlp / ffmpeg: line-by-line output (lossy UTF-8, `\r` or `\n` separated, bounded memory),
//! cancellation that kills the whole process tree, and the registry of running downloads that `videoCancelDownload` uses.

use std::collections::HashMap;
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, watch};

/// Longest single output line kept (a `--dump-json` line for one video is well under this).
const MAX_LINE: usize = 16 * 1024 * 1024;
/// Most stdout kept when it is captured (search / info JSON).
const MAX_STDOUT: usize = 64 * 1024 * 1024;
/// Most stderr kept (the tail is what error messages are built from).
const MAX_STDERR: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
	Stdout,
	Stderr,
}

#[derive(Debug)]
pub struct Finished {
	pub status: ExitStatus,
	pub stdout: String,
	pub stderr: String,
}

#[derive(Debug)]
pub enum RunError {
	/// The program couldn't be started.
	Spawn(std::io::Error),
	/// Cancelled through the registry; the process tree was killed.
	Cancelled,
	Io(std::io::Error),
}

impl std::fmt::Display for RunError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			RunError::Spawn(e) | RunError::Io(e) => write!(f, "{e}"),
			RunError::Cancelled => f.write_str("cancelled"),
		}
	}
}

/// Reads `reader` and sends each line (split on `\n` or `\r`, so progress bars without `--newline` work too).
async fn pump<R: AsyncRead + Unpin>(reader: R, stream: Stream, tx: mpsc::Sender<(Stream, String)>) {
	let mut reader = BufReader::new(reader);
	let mut line: Vec<u8> = Vec::new();
	loop {
		let chunk = match reader.fill_buf().await {
			Ok([]) | Err(_) => break,
			Ok(chunk) => chunk,
		};
		let len = chunk.len();
		let mut complete: Vec<String> = Vec::new();
		for &b in chunk {
			if b == b'\n' || b == b'\r' {
				if !line.is_empty() {
					complete.push(String::from_utf8_lossy(&line).into_owned());
					line.clear();
				}
			} else if line.len() < MAX_LINE {
				line.push(b);
			}
		}
		reader.consume(len);
		for l in complete {
			if tx.send((stream, l)).await.is_err() {
				return;
			}
		}
	}
	if !line.is_empty() {
		let _ = tx.send((stream, String::from_utf8_lossy(&line).into_owned())).await;
	}
}

/// Resolves when `cancel` becomes true; never resolves without a receiver (or once its sender is gone).
async fn cancelled(cancel: &mut Option<watch::Receiver<bool>>) {
	if let Some(rx) = cancel
		&& rx.wait_for(|c| *c).await.is_ok()
	{
		return;
	}
	std::future::pending::<()>().await;
}

/// Kills `child` and, on Windows, everything it started (yt-dlp runs ffmpeg to merge video and audio).
async fn kill_tree(child: &mut Child) {
	#[cfg(windows)]
	{
		if let Some(pid) = child.id() {
			let taskkill = std::env::var_os("SystemRoot")
				.map(|root| std::path::PathBuf::from(root).join("System32").join("taskkill.exe"))
				.filter(|p| p.is_file())
				.unwrap_or_else(|| "taskkill".into());
			let mut cmd = crate::tools::tokio_command(&taskkill);
			cmd.args(["/PID", &pid.to_string(), "/T", "/F"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
			let _ = tokio::time::timeout(std::time::Duration::from_secs(10), cmd.status()).await;
		}
	}
	let _ = child.kill().await;
}

/// Appends `line` unless that would exceed `max` bytes; with `keep_tail` the oldest text is dropped instead.
fn push_capped(buf: &mut String, line: &str, max: usize, keep_tail: bool) {
	if line.len() + 1 > max {
		return;
	}
	if buf.len() + line.len() + 1 > max {
		if !keep_tail {
			return;
		}
		// Drop at least half (at a char boundary), so trimming doesn't happen on every line.
		let need = buf.len() + line.len() + 1 - max;
		let mut cut = need.max(buf.len() / 2).min(buf.len());
		while !buf.is_char_boundary(cut) {
			cut += 1;
		}
		buf.drain(..cut);
	}
	buf.push_str(line);
	buf.push('\n');
}

/// Runs `cmd` to completion, calling `on_line` for every output line. stderr is always captured (its tail),
/// stdout only when `capture_stdout`. When `cancel` turns true the process tree is killed and `Cancelled` returned.
/// Dropping the returned future also kills the process (`kill_on_drop`).
pub async fn run(
	mut cmd: Command,
	mut cancel: Option<watch::Receiver<bool>>,
	capture_stdout: bool,
	mut on_line: impl FnMut(Stream, &str),
) -> Result<Finished, RunError> {
	cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
	let mut child = cmd.spawn().map_err(RunError::Spawn)?;
	let (tx, mut rx) = mpsc::channel::<(Stream, String)>(256);
	if let Some(out) = child.stdout.take() {
		tokio::spawn(pump(out, Stream::Stdout, tx.clone()));
	}
	if let Some(err) = child.stderr.take() {
		tokio::spawn(pump(err, Stream::Stderr, tx.clone()));
	}
	drop(tx);

	let (mut stdout, mut stderr) = (String::new(), String::new());
	loop {
		tokio::select! {
			msg = rx.recv() => match msg {
				Some((stream, line)) => {
					match stream {
						Stream::Stdout if capture_stdout => push_capped(&mut stdout, &line, MAX_STDOUT, false),
						Stream::Stdout => {}
						Stream::Stderr => push_capped(&mut stderr, &line, MAX_STDERR, true),
					}
					on_line(stream, &line);
				}
				None => break,
			},
			_ = cancelled(&mut cancel) => {
				kill_tree(&mut child).await;
				return Err(RunError::Cancelled);
			}
		}
	}
	let status = tokio::select! {
		status = child.wait() => status.map_err(RunError::Io)?,
		_ = cancelled(&mut cancel) => {
			kill_tree(&mut child).await;
			return Err(RunError::Cancelled);
		}
	};
	Ok(Finished { status, stdout, stderr })
}

/// Running downloads by key: (registration id, cancel signal).
type Registry = HashMap<String, (u64, watch::Sender<bool>)>;

/// Downloads that can be cancelled, keyed by video ID (or URL for pasted-URL downloads).
static ACTIVE: LazyLock<Mutex<Registry>> = LazyLock::new(Default::default);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn active() -> std::sync::MutexGuard<'static, Registry> {
	ACTIVE.lock().unwrap_or_else(|p| p.into_inner())
}

/// A registered download. Dropping it unregisters (so cancelling afterwards returns false).
pub struct ActiveJob {
	key: String,
	id: u64,
	rx: watch::Receiver<bool>,
}

impl ActiveJob {
	/// Registers `key`, or returns `None` if a download with that key is already running.
	pub fn register(key: &str) -> Option<ActiveJob> {
		let mut map = active();
		if map.contains_key(key) {
			return None;
		}
		let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
		let (tx, rx) = watch::channel(false);
		map.insert(key.to_string(), (id, tx));
		Some(ActiveJob { key: key.to_string(), id, rx })
	}

	/// A receiver for [`run`] that turns true when the job is cancelled.
	pub fn cancel_signal(&self) -> watch::Receiver<bool> {
		self.rx.clone()
	}

	pub fn is_cancelled(&self) -> bool {
		*self.rx.borrow()
	}
}

impl Drop for ActiveJob {
	fn drop(&mut self) {
		let mut map = active();
		if map.get(&self.key).is_some_and(|(id, _)| *id == self.id) {
			map.remove(&self.key);
		}
	}
}

/// Signals the download registered under `key` to stop. Returns whether one was running.
pub fn cancel(key: &str) -> bool {
	match active().get(key) {
		Some((_, tx)) => {
			tx.send_replace(true);
			true
		}
		None => false,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn registry_register_cancel_and_unregister() {
		let key = "registry-test-key";
		let job = ActiveJob::register(key).unwrap();
		assert!(ActiveJob::register(key).is_none(), "one download per key");
		assert!(!job.is_cancelled());
		let signal = job.cancel_signal();
		assert!(cancel(key));
		assert!(job.is_cancelled());
		assert!(*signal.borrow());
		drop(job);
		assert!(!cancel(key), "dropping the job unregisters it");
		assert!(ActiveJob::register(key).is_some());
	}

	#[test]
	fn capped_buffers() {
		let mut tail = String::new();
		for i in 0..100 {
			push_capped(&mut tail, &format!("line {i}"), 64, true);
		}
		assert!(tail.len() <= 64);
		assert!(tail.ends_with("line 99\n"));
		let mut head = String::new();
		for i in 0..100 {
			push_capped(&mut head, &format!("line {i}"), 32, false);
		}
		assert!(head.starts_with("line 0\n"));
		assert!(head.len() <= 32);
		let mut multibyte = "ééééé".to_string();
		push_capped(&mut multibyte, "x", 11, true);
		assert!(multibyte.ends_with("x\n"));
	}

	#[tokio::test]
	async fn pump_splits_on_cr_and_lf_and_is_lossy() {
		let data: &[u8] = b"a\r\n[download]  1.0%\r[download]  2.0%\n\xff\xfebad\nlast";
		let (tx, mut rx) = mpsc::channel(16);
		pump(data, Stream::Stdout, tx).await;
		let mut lines = Vec::new();
		while let Some((_, l)) = rx.recv().await {
			lines.push(l);
		}
		assert_eq!(lines, ["a", "[download]  1.0%", "[download]  2.0%", "\u{fffd}\u{fffd}bad", "last"]);
	}

	/// A harmless command that runs for ~30 s and prints lines along the way.
	fn long_running() -> Command {
		let mut cmd = if cfg!(windows) { Command::new("ping") } else { Command::new("sleep") };
		if cfg!(windows) {
			cmd.args(["-n", "30", "127.0.0.1"]);
		} else {
			cmd.arg("30");
		}
		cmd
	}

	#[tokio::test]
	async fn cancelling_kills_a_running_process() {
		let key = "cancel-running-test-key";
		let job = ActiveJob::register(key).unwrap();
		let started = std::time::Instant::now();
		let canceller = tokio::spawn(async move {
			tokio::time::sleep(std::time::Duration::from_millis(300)).await;
			cancel(key)
		});
		let result = tokio::time::timeout(std::time::Duration::from_secs(20), run(long_running(), Some(job.cancel_signal()), true, |_, _| {}))
			.await
			.expect("cancelling ends the run");
		assert!(matches!(result, Err(RunError::Cancelled)));
		assert!(canceller.await.unwrap());
		assert!(started.elapsed() < std::time::Duration::from_secs(15));
	}

	#[tokio::test]
	async fn captures_output_of_a_finished_process() {
		let mut cmd = if cfg!(windows) { Command::new("ping") } else { Command::new("echo") };
		cmd.args(if cfg!(windows) { &["-n", "1", "127.0.0.1"][..] } else { &["127.0.0.1"][..] });
		let mut lines = 0;
		let out = run(cmd, None, true, |stream, _| lines += usize::from(stream == Stream::Stdout)).await.unwrap();
		assert!(out.status.success());
		assert!(out.stdout.contains("127.0.0.1"));
		assert!(lines > 0);
	}

	#[tokio::test]
	async fn reports_a_missing_program_as_spawn_error() {
		let cmd = Command::new("bridge-hero-definitely-not-a-real-program");
		assert!(matches!(run(cmd, None, true, |_, _| {}).await, Err(RunError::Spawn(_))));
	}
}
