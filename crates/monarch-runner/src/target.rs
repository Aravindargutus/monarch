//! The host side of target execution (TOR §26): starts the runner command
//! once per start of the target and talks to the target agent through the
//! runner's stdin and stdout.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::child::Outcome;
use crate::cli::{Options, TIMEOUT_MAX_MS};
use crate::exec::{self, Captured, Execution, OUTPUT_LIMIT};
use crate::groups::{self, Group};
use crate::ident;
use crate::registry::TestDef;
use crate::types::{Capture, CheckEntry, Executable, Status, Stream, TestMethod, TestType};

/// Protocol the host speaks (TOR-MON-261, 275).
const PROTOCOL: &str = "monarch-target/1";
/// Starts a line from the target (TOR-MON-268).
const SEPARATOR: u8 = 0x1e;
const PREFIX: &[u8] = b"@monarch ";
/// Ends a line the target abandoned (TOR-MON-268).
const CANCEL: u8 = 0x18;
/// The longest line accepted from the target (TOR-MON-280).
pub const LINE_LIMIT: usize = 1 << 20;
/// The protocol bytes accepted from one start of the runner (TOR-MON-287).
pub const PROTOCOL_LIMIT: usize = 64 << 20;
/// Protocol lines read ahead of Monarch; the reader waits while it is full.
const QUEUE: usize = 1024;
pub const DEFAULT_BOOT_TIMEOUT_MS: u64 = 10_000;
/// How long the runner may take to end after the target's last line, and how
/// long output is read after the runner ends (TOR-MON-278).
const END_GRACE: Duration = Duration::from_secs(1);
const POLL: Duration = Duration::from_millis(5);

pub(crate) struct Target {
    /// The runner command as given, before `{image}` is replaced.
    pub command: String,
    /// The command split at spaces, before `{image}` is replaced.
    words: Vec<String>,
    /// The image as given.
    pub image: PathBuf,
    /// The copy that every start of the runner receives (TOR-MON-283).
    staged: PathBuf,
    /// The identity of the image file read (TOR-MON-259).
    pub image_id: ident::FileId,
    boot_timeout_ms: u64,
    /// With `--evidence`: the directory, and this run's identifier.
    pub evidence: Option<(PathBuf, String)>,
}

impl Drop for Target {
    fn drop(&mut self) {
        // The staged image is read-only, which on Windows keeps it from
        // being removed.
        #[cfg(not(unix))]
        if let Ok(m) = std::fs::metadata(&self.staged) {
            let mut writable = m.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            writable.set_readonly(false);
            let _ = std::fs::set_permissions(&self.staged, writable);
        }
        if let Some(dir) = self.staged.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// TOR-MON-270, 271, 277, 283, 286: the target options, and the image staged
/// for every start of the runner.
pub(crate) fn config(opts: &Options) -> Result<Option<(Target, Executable)>, Vec<String>> {
    let (command, image) = match (&opts.target_runner, &opts.target_image) {
        (None, None) if opts.evidence.is_some() => {
            return Err(vec![
                "--evidence requires --target-runner: it records starts of a target (TOR-MON-309)"
                    .to_owned(),
            ]);
        }
        (None, None) => return Ok(None),
        (Some(_), None) => {
            return Err(vec![
                "--target-runner requires --target-image (TOR-MON-271)".to_owned(),
            ]);
        }
        (None, Some(_)) => {
            return Err(vec![
                "--target-image requires --target-runner (TOR-MON-271)".to_owned(),
            ]);
        }
        (Some(c), Some(i)) => (c, i),
    };
    let mut errors = Vec::new();
    if !command.contains("{image}") {
        errors.push(format!(
            "the --target-runner command `{command}` does not contain {{image}} (TOR-MON-271)"
        ));
    }
    let words: Vec<String> = command
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    if words.is_empty() {
        errors.push("the --target-runner command is empty (TOR-MON-271)".to_owned());
    }
    if !opts
        .environment
        .as_deref()
        .is_some_and(|e| !e.trim().is_empty())
    {
        errors.push(
            "--target-runner requires a non-blank --environment naming the target computer or emulator (TOR-MON-286)"
                .to_owned(),
        );
    }
    if let Some(dir) = &opts.evidence
        && !dir.is_dir()
    {
        errors.push(format!(
            "the --evidence directory {} does not exist or is not a directory (TOR-MON-309)",
            dir.display()
        ));
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let (staged, identity, image_id) = stage(image).map_err(|e| vec![e])?;
    Ok(Some((
        Target {
            command: command.clone(),
            words,
            image: image.clone(),
            staged,
            image_id,
            boot_timeout_ms: opts
                .target_boot_timeout_ms
                .unwrap_or(DEFAULT_BOOT_TIMEOUT_MS),
            evidence: opts.evidence.clone().map(|dir| (dir, ident::invocation())),
        },
        identity,
    )))
}

/// TOR-MON-283: reads the image once, and writes the bytes it identifies to
/// a private read-only copy, so a later change to the given file cannot
/// change what the target runs.
fn stage(image: &Path) -> Result<(PathBuf, Executable, ident::FileId), String> {
    let fail = |e: std::io::Error| {
        format!(
            "cannot read the target image {}: {e} (TOR-MON-283)",
            image.display()
        )
    };
    let (bytes, image_id) = (|| {
        let mut file = std::fs::File::open(image)?;
        let id = ident::file_id(&file)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok((bytes, id))
    })()
    .map_err(fail)?;
    let dir = crate::private::dir("monarch-image").map_err(|e| {
        format!("cannot create a private directory for the target image: {e} (TOR-MON-283)")
    })?;
    let staged = dir.join(image.file_name().unwrap_or("image".as_ref()));
    if let Err(e) = crate::private::write_new(&staged, &bytes) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(format!(
            "cannot copy the target image to {}: {e} (TOR-MON-283)",
            dir.display()
        ));
    }
    let absolute = image.canonicalize().unwrap_or_else(|_| image.to_path_buf());
    Ok((
        staged,
        Executable {
            path: absolute.display().to_string(),
            sha256: ident::digest(&bytes),
        },
        image_id,
    ))
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Ready {
    pub protocol: String,
    pub version: String,
    pub target: String,
    pub rustc: String,
    /// The longest command, in bytes, the agent accepts (TOR-MON-269).
    pub command_max: usize,
}

#[derive(Debug, Deserialize)]
struct Listed {
    id: String,
    file: String,
    line: u32,
    requirements: Vec<String>,
    test_type: TestType,
    method: TestMethod,
    coupling: Vec<String>,
    test_cases: Vec<String>,
    tags: Vec<String>,
    expect_crash: bool,
    expect_stderr: Option<String>,
    timeout_ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum End {
    Returned,
    VerifyFailed,
}

#[derive(Debug, Deserialize)]
struct Panicked {
    message: String,
    location: Option<String>,
}

/// One protocol line from the target agent.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Message {
    Ready(Ready),
    Test(Listed),
    Listed(u64),
    Start(String),
    /// Kept as sent, so it is checked against the results format before
    /// deserializing drops an unknown field or reads `null` as absent; a
    /// field given twice, at any depth, already fails to decode, as a
    /// `serde_json::Value` would keep the last.
    Check(Strict),
    Capture(Capture),
    Panic(Panicked),
    Crash(String),
    End(End),
    Error(String),
}

enum Line {
    Protocol(Box<Message>),
    /// A protocol line that is not a valid message.
    Malformed(String),
}

enum Event {
    /// A protocol line, and when it arrived.
    Line(Instant, Line),
    /// The runner's stdout closed, or the runner ended and its stdout stayed
    /// open for `END_GRACE`.
    Closed,
    Timeout,
}

/// Output of the code under test, bounded as it arrives (TOR-MON-280).
#[derive(Default)]
struct Output {
    bytes: Vec<u8>,
    truncated: bool,
    done: bool,
}

impl Output {
    fn push(&mut self, bytes: &[u8]) {
        let room = OUTPUT_LIMIT - self.bytes.len();
        if bytes.len() > room {
            self.truncated = true;
        }
        self.bytes
            .extend_from_slice(&bytes[..bytes.len().min(room)]);
    }
}

/// Separates protocol lines from output (TOR-MON-268, 280). A line is the
/// separator, the prefix, and the bytes up to a line feed. Bytes after a
/// separator that do not continue with the prefix are output.
struct Framer {
    /// The bytes after a separator, while a line may be in progress.
    line: Option<Vec<u8>>,
    /// Discarding the rest of a line longer than `LINE_LIMIT`.
    skipping: bool,
    /// Protocol bytes still accepted, counted as the bytes are classified
    /// (TOR-MON-287).
    budget: usize,
    /// The budget is spent: nothing more is read or delivered.
    spent: bool,
}

impl Framer {
    fn new(budget: usize) -> Framer {
        Framer {
            line: None,
            skipping: false,
            budget,
            spent: false,
        }
    }

    /// Takes `n` protocol bytes from the budget. When it does not cover
    /// them, reports that instead of the line they belong to and stops.
    fn spend(&mut self, n: usize, lines: &mut Vec<Line>) -> bool {
        if n <= self.budget {
            self.budget -= n;
            return true;
        }
        self.spent = true;
        self.line = None;
        lines.push(Line::Malformed(format!(
            "more than {} MiB of protocol lines in one start of the runner",
            PROTOCOL_LIMIT >> 20
        )));
        false
    }

    fn feed(&mut self, data: &[u8], output: &mut Vec<u8>, lines: &mut Vec<Line>) {
        for &b in data {
            if self.spent {
                return;
            }
            if self.skipping {
                self.skipping = b != b'\n';
                self.spend(1, lines);
                continue;
            }
            let Some(line) = &mut self.line else {
                if b == SEPARATOR {
                    self.line = Some(Vec::new());
                } else {
                    output.push(b);
                }
                continue;
            };
            if b == SEPARATOR {
                // A protocol line not ended before the next separator is
                // abandoned; a separator not yet followed by the prefix is
                // output.
                if !line.starts_with(PREFIX) {
                    output.push(SEPARATOR);
                    output.extend_from_slice(line);
                } else {
                    let n = line.len() + 1;
                    if !self.spend(n, lines) {
                        return;
                    }
                }
                if let Some(line) = &mut self.line {
                    line.clear();
                }
            } else if b == b'\n' {
                let line = self.line.take().expect("in a line");
                if line.starts_with(PREFIX) {
                    // Separator, line, and line feed.
                    if !self.spend(line.len() + 2, lines) {
                        return;
                    }
                    lines.extend(Self::finish(line));
                } else {
                    output.push(SEPARATOR);
                    output.extend_from_slice(&line);
                    output.push(b);
                }
            } else if line.len() >= LINE_LIMIT {
                let n = line.len() + 1;
                self.line = None;
                if !self.spend(n, lines) {
                    return;
                }
                self.skipping = true;
                lines.push(Line::Malformed(format!(
                    "a protocol line longer than {LINE_LIMIT} bytes"
                )));
            } else {
                line.push(b);
                if line.len() <= PREFIX.len() && !PREFIX.starts_with(line) {
                    output.push(SEPARATOR);
                    output.extend_from_slice(line);
                    self.line = None;
                }
            }
        }
    }

    /// At the end of the stream: a protocol line in progress is abandoned,
    /// and a separator not followed by the prefix is output.
    fn end(&mut self, output: &mut Vec<u8>) {
        if let Some(line) = self.line.take()
            && !line.starts_with(PREFIX)
        {
            output.push(SEPARATOR);
            output.extend_from_slice(&line);
        }
    }

    fn finish(mut line: Vec<u8>) -> Option<Line> {
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        if line.last() == Some(&CANCEL) {
            return None;
        }
        let json = &line[PREFIX.len()..];
        Some(match serde_json::from_slice::<Message>(json) {
            Ok(m) => Line::Protocol(Box::new(m)),
            Err(e) => Line::Malformed(format!("{} ({e})", String::from_utf8_lossy(&line))),
        })
    }
}

pub(crate) struct Session {
    child: Child,
    /// The runner's process group, until the runner has been waited for.
    group: Option<Group>,
    stdin: Option<ChildStdin>,
    lines: mpsc::Receiver<(Instant, Line)>,
    stderr: Arc<Mutex<Captured>>,
    stdout: Arc<Mutex<Output>>,
    /// When the runner was seen to have ended, and how.
    exited: Option<(Instant, ExitStatus)>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The runner command's word `word` with each placeholder replaced by its
/// value, in one pass: a value that itself contains a placeholder's text
/// (a directory named `{ordinal}`) is passed on as it is (TOR-MON-305).
fn expand(word: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(word.len());
    let mut rest = word;
    'scan: while !rest.is_empty() {
        for (key, value) in values {
            if let Some(after) = rest.strip_prefix(key) {
                out.push_str(value);
                rest = after;
                continue 'scan;
            }
        }
        let c = rest.chars().next().expect("not empty");
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// Starts the runner process, the event that starts a test (TOR-MON-041).
///
/// `ordinal` is the place in the run of the test this start is for, from 1,
/// or 0 for the start that lists the tests. With `--evidence` the runner
/// command also receives it, the directory and the run's identifier.
pub(crate) fn launch(target: &Target, ordinal: u64) -> Result<Session, String> {
    let staged = target.staged.display().to_string();
    let mut values = vec![("{image}", staged)];
    if let Some((dir, invocation)) = &target.evidence {
        values.push(("{evidence}", dir.display().to_string()));
        values.push(("{invocation}", invocation.clone()));
        values.push(("{ordinal}", ordinal.to_string()));
    }
    let mut words = target.words.iter().map(|w| expand(w, &values));
    let program = words.next().expect("checked non-empty");
    let mut command = Command::new(&program);
    command
        .args(words)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, group) = groups::spawn(&mut command)
        .map_err(|e| format!("cannot start the target runner `{program}`: {e}"))?;
    let mut source = child.stdout.take().expect("stdout is piped");
    let stderr = exec::capture(child.stderr.take().expect("stderr is piped"));
    let stdout = Arc::new(Mutex::new(Output::default()));
    let sink = Arc::clone(&stdout);
    let (tx, lines) = mpsc::sync_channel(QUEUE);
    thread::spawn(move || {
        let mut framer = Framer::new(PROTOCOL_LIMIT);
        let mut buf = [0u8; 8192];
        let (mut output, mut found) = (Vec::new(), Vec::new());
        loop {
            let n = match source.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            framer.feed(&buf[..n], &mut output, &mut found);
            let at = Instant::now();
            lock(&sink).push(&output);
            output.clear();
            if found.drain(..).any(|line| tx.send((at, line)).is_err()) || framer.spent {
                break;
            }
        }
        framer.end(&mut output);
        let mut out = lock(&sink);
        out.push(&output);
        out.done = true;
    });
    Ok(Session {
        stdin: child.stdin.take(),
        child,
        group: Some(group),
        lines,
        stderr,
        stdout,
        exited: None,
    })
}

impl Session {
    /// The next protocol line that arrives by `deadline` (TOR-MON-279).
    fn next(&mut self, deadline: Instant) -> Event {
        loop {
            let now = Instant::now();
            if now >= deadline {
                // A runner seen to end before the deadline ended; it did not
                // time out (TOR-MON-278).
                return match self.exited {
                    Some((at, _)) if at < deadline => Event::Closed,
                    _ => Event::Timeout,
                };
            }
            if let Some((at, _)) = self.exited
                && now >= at + END_GRACE
            {
                return Event::Closed;
            }
            match self.lines.recv_timeout((deadline - now).min(POLL)) {
                Ok((at, _)) if at > deadline => return Event::Timeout,
                Ok((at, line)) => return Event::Line(at, line),
                Err(RecvTimeoutError::Disconnected) => return Event::Closed,
                Err(RecvTimeoutError::Timeout) => {
                    if self.exited.is_none()
                        && let Ok(Some(status)) = self.child.try_wait()
                    {
                        self.reaped(status);
                    }
                }
            }
        }
    }

    /// TOR-MON-261, 275: the ready line, within the boot timeout of the
    /// runner's start, equal to `listed` when that is given.
    fn ready(&mut self, target: &Target, listed: Option<&Ready>) -> Result<Ready, String> {
        let deadline = Instant::now() + Duration::from_millis(target.boot_timeout_ms);
        let ready = match self.next(deadline) {
            Event::Line(_, Line::Protocol(m)) => match *m {
                Message::Ready(r) => r,
                other => {
                    return Err(format!(
                        "the target wrote {other:?} before its ready line (TOR-MON-261)"
                    ));
                }
            },
            Event::Line(_, Line::Malformed(text)) => {
                return Err(format!(
                    "the target wrote a protocol line that cannot be interpreted before its ready line: {text}"
                ));
            }
            Event::Closed => {
                let status = self.wait_end();
                return Err(format!(
                    "the runner ended ({status}) before the target wrote its ready line"
                ));
            }
            Event::Timeout => {
                return Err(format!(
                    "the target did not write its ready line within {} ms",
                    target.boot_timeout_ms
                ));
            }
        };
        if ready.protocol != PROTOCOL || ready.version != env!("CARGO_PKG_VERSION") {
            return Err(format!(
                "the target speaks {} at Monarch {}; this host speaks {PROTOCOL} at Monarch {} (TOR-MON-275)",
                ready.protocol,
                ready.version,
                env!("CARGO_PKG_VERSION")
            ));
        }
        if ready.target.trim().is_empty() || ready.rustc.trim().is_empty() {
            return Err(
                "the target's ready line has a blank target triple or compiler version (TOR-MON-275)"
                    .to_owned(),
            );
        }
        if let Some(listed) = listed
            && *listed != ready
        {
            return Err(format!(
                "the target's ready line {ready:?} differs from the one when the tests were listed, {listed:?}"
            ));
        }
        Ok(ready)
    }

    /// Sends one command line by `deadline` (TOR-MON-277). The write blocks
    /// while the runner does not read, so it runs on its own thread; a write
    /// still blocked at the deadline ends when the runner is terminated.
    fn send(&mut self, command: &str, deadline: Instant) -> Result<(), String> {
        let shown: String = command.chars().take(80).collect();
        let shown = if shown.len() < command.len() {
            format!("{shown}...")
        } else {
            shown
        };
        let mut stdin = self.stdin.take().expect("stdin is piped");
        let line = [command.as_bytes(), b"\n"].concat();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result = stdin.write_all(&line).and_then(|()| stdin.flush());
            let _ = tx.send((stdin, result));
        });
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok((stdin, result)) => {
                self.stdin = Some(stdin);
                result.map_err(|e| format!("cannot send `{shown}` to the runner: {e}"))
            }
            Err(_) => Err(format!(
                "the runner did not accept `{shown}` by the boot timeout; it is not reading its stdin"
            )),
        }
    }

    /// Waits until `until` for the runner to end. `None` if it has not.
    fn ended_by(&mut self, until: Instant) -> Option<String> {
        self.stdin = None;
        loop {
            if let Some((_, status)) = self.exited {
                return Some(describe(status));
            }
            match self.child.try_wait() {
                Ok(Some(status)) => self.reaped(status),
                Ok(None) if Instant::now() < until => thread::sleep(POLL),
                _ => return None,
            }
        }
    }

    /// Waits for the runner to end, at most `END_GRACE`, then ends it.
    fn wait_end(&mut self) -> String {
        match self.ended_by(Instant::now() + END_GRACE) {
            Some(status) => status,
            None => {
                self.kill();
                "ended by Monarch".to_owned()
            }
        }
    }

    /// The runner has been waited for: its identity may be reused, so its
    /// group is no longer ended through it.
    fn reaped(&mut self, status: ExitStatus) {
        self.exited = Some((Instant::now(), status));
        self.group = None;
    }

    /// Ends the runner and the processes it started (TOR-MON-279).
    fn kill(&mut self) {
        self.stdin = None;
        if let Some(group) = self.group.take() {
            group.kill();
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// The streams, once the runner has ended, keeping late output.
    fn streams(self) -> (Stream, Stream) {
        let until = Instant::now() + END_GRACE;
        while !lock(&self.stdout).done && Instant::now() < until {
            thread::sleep(POLL);
        }
        let stderr = exec::finish(&self.stderr, until);
        let out = lock(&self.stdout);
        let stdout = Stream {
            text: String::from_utf8_lossy(&out.bytes).into_owned(),
            truncated: out.truncated,
        };
        (stdout, stderr)
    }
}

fn describe(status: ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("exit status {code}"),
        None => status.to_string(),
    }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn leak_all(v: Vec<String>) -> &'static [&'static str] {
    Box::leak(
        v.into_iter()
            .map(leak)
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    )
}

fn on_target() {
    unreachable!("a test listed by the target runs on the target");
}

/// What `#[monarch_test]` enforces as it compiles a test, and the results
/// format requires of its record (TOR-MON-273): the target's registry was
/// compiled by the same macro, so a `test` line that breaks it was not.
fn listed_errors(tests: &[Listed]) -> Vec<String> {
    let mut errors = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for t in tests {
        let shown = t.id.escape_debug();
        if t.id.trim().is_empty() || t.id.chars().any(char::is_control) {
            errors.push(format!(
                "the target listed a test identity `{shown}` that is blank or has a control character"
            ));
        } else if !ids.insert(t.id.as_str()) {
            errors.push(format!("the target listed test `{shown}` more than once"));
        }
        if t.requirements.is_empty() {
            errors.push(format!(
                "the target listed test `{shown}` with no requirements"
            ));
        }
        for (what, list) in [
            ("requirement", &t.requirements),
            ("test case", &t.test_cases),
            ("tag", &t.tags),
        ] {
            let mut seen = std::collections::HashSet::new();
            for id in list {
                if id.is_empty()
                    || id
                        .chars()
                        .any(|c| c.is_whitespace() || c == ',' || c.is_control())
                {
                    errors.push(format!(
                        "the target listed test `{shown}` with {what} `{}`, which is empty or has whitespace, a comma, or a control character",
                        id.escape_debug()
                    ));
                } else if !seen.insert(id) {
                    errors.push(format!(
                        "the target listed test `{shown}` with {what} `{id}` more than once"
                    ));
                }
            }
        }
        if t.coupling.iter().any(|c| c.trim().is_empty()) {
            errors.push(format!(
                "the target listed test `{shown}` with a blank coupling identifier"
            ));
        }
        match &t.expect_stderr {
            Some(text) if text.trim().is_empty() => errors.push(format!(
                "the target listed test `{shown}` with a blank `expect_stderr`"
            )),
            Some(_) if !t.expect_crash => errors.push(format!(
                "the target listed test `{shown}` with `expect_stderr` but not `expect_crash`"
            )),
            _ => {}
        }
        if let Some(ms) = t.timeout_ms
            && !(1..=TIMEOUT_MAX_MS).contains(&ms)
        {
            errors.push(format!(
                "the target listed test `{shown}` with `timeout_ms` {ms}, outside 1 to {TIMEOUT_MAX_MS}"
            ));
        }
    }
    errors
}

/// A JSON value decoded so that an object giving a field twice is an error,
/// where `serde_json::Value` keeps the last of them.
#[derive(Debug)]
struct Strict(serde_json::Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::{Error, MapAccess, SeqAccess, Visitor};
        use serde_json::Value;

        struct Walk;
        impl<'de> Visitor<'de> for Walk {
            type Value = Value;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a JSON value")
            }
            fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
                Ok(Value::Bool(v))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
                Ok(Value::from(v))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
                Ok(Value::from(v))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
                Ok(Value::from(v))
            }
            fn visit_str<E>(self, v: &str) -> Result<Value, E> {
                Ok(Value::String(v.to_owned()))
            }
            fn visit_string<E>(self, v: String) -> Result<Value, E> {
                Ok(Value::String(v))
            }
            fn visit_unit<E>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_none<E>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
                let mut items = Vec::new();
                while let Some(Strict(v)) = seq.next_element()? {
                    items.push(v);
                }
                Ok(Value::Array(items))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
                let mut fields = serde_json::Map::new();
                while let Some(key) = map.next_key::<String>()? {
                    let Strict(value) = map.next_value()?;
                    if fields.insert(key.clone(), value).is_some() {
                        return Err(A::Error::custom(format!("field `{key}` is given twice")));
                    }
                }
                Ok(Value::Object(fields))
            }
        }
        d.deserialize_any(Walk).map(Strict)
    }
}

/// One field of an object in the results format: its name, whether it is
/// required, and whether a value is of its type.
type Field = (&'static str, bool, fn(&serde_json::Value) -> bool);

const COMPARISON: [Field; 3] = [
    ("operator", true, serde_json::Value::is_string),
    ("lhs", true, serde_json::Value::is_string),
    ("rhs", true, serde_json::Value::is_string),
];
const NEAR: [Field; 4] = [
    ("a", true, serde_json::Value::is_string),
    ("b", true, serde_json::Value::is_string),
    ("tolerance", true, serde_json::Value::is_string),
    ("difference", true, serde_json::Value::is_string),
];
const CHECK: [Field; 9] = [
    ("kind", true, serde_json::Value::is_string),
    ("file", true, serde_json::Value::is_string),
    ("line", true, |v| {
        v.as_u64().is_some_and(|n| u32::try_from(n).is_ok())
    }),
    ("expression", true, serde_json::Value::is_string),
    ("passed", true, serde_json::Value::is_boolean),
    ("comparison", false, serde_json::Value::is_object),
    ("near", false, serde_json::Value::is_object),
    ("panic_message", false, serde_json::Value::is_string),
    ("message", false, serde_json::Value::is_string),
];

/// Whether `v` is an object with exactly the fields `fields` allows.
fn exact(v: &serde_json::Value, what: &str, fields: &[Field]) -> Result<(), String> {
    let Some(map) = v.as_object() else {
        return Err(format!("{what} is not an object"));
    };
    if let Some(key) = map
        .keys()
        .find(|k| !fields.iter().any(|(name, _, _)| name == k))
    {
        return Err(format!(
            "{what} has a field `{}` the format does not have",
            key.escape_debug()
        ));
    }
    for (name, required, valid) in fields {
        match map.get(*name) {
            None if *required => return Err(format!("{what} has no `{name}`")),
            None => {}
            Some(serde_json::Value::Null) => return Err(format!("{what} has `{name}` null")),
            Some(v) if !valid(v) => return Err(format!("{what} has `{name}` of the wrong type")),
            Some(_) => {}
        }
    }
    Ok(())
}

/// A check line's entry, when it is one the results format admits
/// (Appendix A, TOR-MON-276): checked as sent, before deserializing would
/// drop an unknown field or read `null` as absent, then as an entry the
/// host's own recorder could make.
fn check_entry(sent: serde_json::Value) -> Result<CheckEntry, String> {
    exact(&sent, "the check", &CHECK)?;
    if let Some(c) = sent.get("comparison") {
        exact(c, "its comparison", &COMPARISON)?;
    }
    if let Some(n) = sent.get("near") {
        exact(n, "its tolerance details", &NEAR)?;
    }
    let entry: CheckEntry = serde_json::from_value(sent).map_err(|e| e.to_string())?;
    match check_error(&entry) {
        Some(e) => Err(e),
        None => Ok(entry),
    }
}

/// What the results format requires of a check entry beyond its fields'
/// types (TOR-MON-276): a check the host's own recorder could not make.
fn check_error(c: &CheckEntry) -> Option<String> {
    use crate::types::CheckKind;
    const OPERATORS: [&str; 9] = [
        "==",
        "!=",
        "<",
        "<=",
        ">",
        ">=",
        "contains",
        "str_contains",
        "matches",
    ];
    let kind = c.kind.name();
    let measured = matches!(c.kind, CheckKind::Near | CheckKind::Rel | CheckKind::Ulps);
    if let Some(cmp) = &c.comparison
        && !OPERATORS.contains(&cmp.operator.as_str())
    {
        return Some(format!(
            "operator `{}` is not one Monarch records",
            cmp.operator.escape_debug()
        ));
    }
    if measured != c.near.is_some() {
        return Some(format!(
            "a `{kind}` check {} tolerance details",
            if measured { "without" } else { "with" }
        ));
    }
    if (c.kind == CheckKind::Fail) != c.message.is_some() {
        return Some(format!(
            "a `{kind}` check {} a message",
            if c.message.is_some() {
                "with"
            } else {
                "without"
            }
        ));
    }
    if c.kind == CheckKind::Fail && c.passed {
        return Some("a `fail` check that passed".to_owned());
    }
    if c.kind != CheckKind::Panics && c.panic_message.is_some() {
        return Some(format!("a `{kind}` check with a panic message"));
    }
    None
}

/// TOR-MON-272, 273: the registered tests, from a start of the target that
/// lists them. The process ends after one run, so the tests are leaked.
pub(crate) fn list(target: &Target) -> Result<(Ready, Vec<&'static TestDef>), Vec<String>> {
    let fail = |m: String| vec![format!("{m} (TOR-MON-273)")];
    let mut session = launch(target, 0).map_err(fail)?;
    let ready = match session.ready(target, None) {
        Ok(r) => r,
        Err(e) => {
            session.kill();
            return Err(fail(e));
        }
    };
    let deadline = Instant::now() + Duration::from_millis(target.boot_timeout_ms);
    if let Err(e) = session.send("list", deadline) {
        session.kill();
        return Err(fail(e));
    }
    let mut tests = Vec::new();
    let result = loop {
        match session.next(deadline) {
            Event::Line(_, Line::Protocol(m)) => match *m {
                Message::Test(t) => tests.push(t),
                Message::Listed(n) if n == tests.len() as u64 => break Ok(()),
                Message::Listed(n) => {
                    break Err(format!(
                        "the target listed {} tests but stated {n}",
                        tests.len()
                    ));
                }
                Message::Error(e) => break Err(format!("the target reported: {e}")),
                other => break Err(format!("the target wrote {other:?} while listing")),
            },
            Event::Line(_, Line::Malformed(text)) => {
                break Err(format!(
                    "the target wrote a protocol line that cannot be interpreted: {text}"
                ));
            }
            Event::Closed => break Err("the runner ended before the list was complete".to_owned()),
            Event::Timeout => {
                break Err(format!(
                    "the list was not complete within {} ms of sending `list`",
                    target.boot_timeout_ms
                ));
            }
        }
    };
    match &result {
        Ok(()) => {
            session.wait_end();
        }
        Err(_) => session.kill(),
    }
    result.map_err(fail)?;
    let errors = listed_errors(&tests);
    if !errors.is_empty() {
        return Err(errors
            .into_iter()
            .map(|e| format!("{e} (TOR-MON-273)"))
            .collect());
    }
    let mut defs: Vec<&'static TestDef> = tests
        .into_iter()
        .map(|t| {
            &*Box::leak(Box::new(TestDef {
                id: leak(t.id),
                file: leak(t.file),
                line: t.line,
                requirements: leak_all(t.requirements),
                test_type: t.test_type,
                method: t.method,
                coupling: leak_all(t.coupling),
                test_cases: leak_all(t.test_cases),
                tags: leak_all(t.tags),
                expect_crash: t.expect_crash,
                expect_stderr: t.expect_stderr.map(leak),
                timeout_ms: t.timeout_ms,
                run: on_target,
            }))
        })
        .collect();
    defs.sort_by(|a, b| a.id.as_bytes().cmp(b.id.as_bytes()));
    Ok((ready, defs))
}

/// TOR-MON-269: the command that runs `test`.
///
/// With `ordinal`, the command that also tells the target the test's place
/// in the run, which it passes to its observation boundary.
pub(crate) fn run_command(test: &TestDef, ordinal: Option<u64>) -> String {
    match ordinal {
        Some(n) => format!("run-at {n} {}", test.id),
        None => format!("run {}", test.id),
    }
}

/// How a test executed on the target ended.
enum Ending {
    Outcome(Outcome),
    Crash(String),
    Timeout,
}

/// TOR-MON-274, 276, 278, 279: executes one test in the start of the target
/// that `launch` began. An error means the test environment failed: before
/// the test started, or by a protocol failure during it.
pub(crate) fn execute(
    target: &Target,
    mut session: Session,
    test: &TestDef,
    timeout_ms: u64,
    listed: &Ready,
    ordinal: u64,
) -> Result<Execution, String> {
    let started = session.ready(target, Some(listed)).and_then(|_| {
        let deadline = Instant::now() + Duration::from_millis(target.boot_timeout_ms);
        let ordinal = target.evidence.as_ref().map(|_| ordinal);
        session.send(&run_command(test, ordinal), deadline)?;
        match session.next(deadline) {
            Event::Line(at, Line::Protocol(m)) => match *m {
                Message::Start(id) if id == test.id => Ok(at),
                Message::Error(e) => Err(format!("the target reported: {e}")),
                other => Err(format!(
                    "the target wrote {other:?} instead of starting the test"
                )),
            },
            Event::Line(_, Line::Malformed(text)) => Err(format!(
                "the target wrote a protocol line that cannot be interpreted: {text}"
            )),
            Event::Closed => Err("the runner ended before the test started".to_owned()),
            Event::Timeout => Err(format!(
                "the target did not start the test within {} ms of sending `run`",
                target.boot_timeout_ms
            )),
        }
    });
    let start = match started {
        Ok(at) => at,
        Err(e) => {
            session.kill();
            return Err(format!("{e}; test {} did not start", test.id));
        }
    };

    let deadline = start + Duration::from_millis(timeout_ms);
    let mut checks = Vec::new();
    let mut captures = Vec::new();
    let protocol_failure = |session: &mut Session, what: String| {
        session.kill();
        Err(format!(
            "{what} during test {}; no record is written for it",
            test.id
        ))
    };
    let (ending, end) = loop {
        match session.next(deadline) {
            Event::Line(at, Line::Protocol(m)) => match *m {
                Message::Check(Strict(c)) => match check_entry(c) {
                    Ok(c) => checks.push(c),
                    Err(e) => {
                        return protocol_failure(
                            &mut session,
                            format!("the target wrote a check that breaks the results format: {e}"),
                        );
                    }
                },
                Message::Capture(c) => captures.push(c),
                Message::End(End::Returned) => break (Ending::Outcome(Outcome::Completed), at),
                Message::End(End::VerifyFailed) => {
                    break (Ending::Outcome(Outcome::VerifyFailed), at);
                }
                Message::Panic(p) => {
                    let message = match p.location {
                        Some(at) => format!("panicked at {at}: {}", p.message),
                        None => format!("panicked: {}", p.message),
                    };
                    break (Ending::Outcome(Outcome::Panicked { message }), at);
                }
                Message::Crash(reason) => {
                    break (
                        Ending::Crash(format!("the target reported a crash: {reason}")),
                        at,
                    );
                }
                other => {
                    return protocol_failure(&mut session, format!("the target wrote {other:?}"));
                }
            },
            Event::Line(_, Line::Malformed(text)) => {
                return protocol_failure(
                    &mut session,
                    format!("the target wrote a protocol line that cannot be interpreted: {text}"),
                );
            }
            // Without an end line the runner's own end decides: before the
            // deadline a crash, otherwise a timeout.
            Event::Closed => match session.ended_by(deadline) {
                Some(status) => {
                    break (
                        Ending::Crash(format!(
                            "the runner ended ({status}) without delivering a complete result"
                        )),
                        Instant::now().min(deadline),
                    );
                }
                None => break (Ending::Timeout, Instant::now()),
            },
            Event::Timeout => break (Ending::Timeout, Instant::now()),
        }
    };
    let duration_ms = u64::try_from(end.duration_since(start).as_millis()).unwrap_or(u64::MAX);
    match ending {
        Ending::Timeout => session.kill(),
        _ => {
            session.wait_end();
        }
    }
    let (stdout, stderr) = session.streams();
    let mut execution = Execution {
        status: Status::Pass,
        duration_ms,
        message: None,
        checks,
        captures,
        stdout,
        stderr,
        child: None,
        fork_free: false,
        coverage_profile: None,
    };
    let (status, message) = match ending {
        Ending::Timeout => (
            Status::Timeout,
            Some(format!(
                "did not complete within its timeout of {timeout_ms} ms"
            )),
        ),
        Ending::Crash(reason) => (Status::Crash, Some(reason)),
        Ending::Outcome(outcome) => exec::status_of(outcome, &execution.checks),
    };
    let (status, message) = if test.expect_crash {
        exec::expected_crash(status, message, test.expect_stderr, &execution)
    } else {
        (status, message)
    };
    execution.status = status;
    execution.message = message;
    Ok(execution)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(chunks: &[&[u8]]) -> (Vec<u8>, Vec<String>) {
        let mut framer = Framer::new(PROTOCOL_LIMIT);
        let (mut output, mut lines) = (Vec::new(), Vec::new());
        for c in chunks {
            framer.feed(c, &mut output, &mut lines);
        }
        let lines = lines
            .into_iter()
            .map(|l| match l {
                Line::Protocol(m) => format!("{m:?}"),
                Line::Malformed(t) => format!("malformed {t}"),
            })
            .collect();
        (output, lines)
    }

    #[test]
    fn output_around_a_line_is_kept_exactly() {
        let (out, lines) = frame(&[b"abc\x1e@monarch {\"listed\":0}\ndef\r\n"]);
        assert_eq!(out, b"abcdef\r\n");
        assert_eq!(lines, ["Listed(0)"]);
    }

    #[test]
    fn a_line_split_across_reads() {
        let (out, lines) = frame(&[b"\x1e@mon", b"arch {\"list", b"ed\":2}\r\n"]);
        assert!(out.is_empty());
        assert_eq!(lines, ["Listed(2)"]);
    }

    #[test]
    fn cancelled_and_abandoned_lines_are_discarded() {
        let (out, lines) = frame(&[
            b"\x1e@monarch {\"check\":{\"x\x18\n",
            b"\x1e@monarch {\"cap\x1e@monarch {\"listed\":1}\n",
        ]);
        assert!(out.is_empty());
        assert_eq!(lines, ["Listed(1)"]);
    }

    #[test]
    fn a_separator_without_the_prefix_is_output() {
        let (out, lines) = frame(&[b"a\x1eb@monarch {\"listed\":1}\n@monarch {\"listed\":1}\n"]);
        assert_eq!(
            out,
            b"a\x1eb@monarch {\"listed\":1}\n@monarch {\"listed\":1}\n"
        );
        assert!(lines.is_empty());
    }

    #[test]
    fn a_separator_before_a_line_is_output() {
        let (out, lines) =
            frame(&[b"x\x1e\x1e@monarch {\"listed\":3}\ny\x1e@mo\x1e@monarch {\"listed\":4}\n"]);
        assert_eq!(out, b"x\x1ey\x1e@mo");
        assert_eq!(lines, ["Listed(3)", "Listed(4)"]);
        let mut framer = Framer::new(PROTOCOL_LIMIT);
        let (mut out, mut lines) = (Vec::new(), Vec::new());
        framer.feed(b"z\x1e@mon", &mut out, &mut lines);
        framer.end(&mut out);
        assert_eq!(out, b"z\x1e@mon", "kept at the end of the stream");
    }

    #[test]
    fn a_separator_before_a_short_line_is_output() {
        let (out, lines) = frame(&[b"\x1e\n\x1e@mon\n"]);
        assert_eq!(out, b"\x1e\n\x1e@mon\n");
        assert!(lines.is_empty());
    }

    /// TOR-MON-287: the line that would exceed the budget is not delivered,
    /// even when an earlier line in the same read is.
    #[test]
    fn protocol_budget_stops_before_the_line_that_exceeds_it() {
        let check = b"\x1e@monarch {\"listed\":1}\n";
        let end = b"\x1e@monarch {\"end\":\"returned\"}\n";
        let mut framer = Framer::new(check.len() + 5);
        let (mut out, mut lines) = (Vec::new(), Vec::new());
        framer.feed(
            &[&check[..], &end[..], b"after"].concat(),
            &mut out,
            &mut lines,
        );
        let lines: Vec<String> = lines
            .into_iter()
            .map(|l| match l {
                Line::Protocol(m) => format!("{m:?}"),
                Line::Malformed(t) => format!("malformed {t}"),
            })
            .collect();
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0], "Listed(1)");
        assert!(lines[1].contains("more than"), "{lines:?}");
        assert!(framer.spent);
        assert!(out.is_empty(), "nothing after the budget is read: {out:?}");
    }

    #[test]
    fn malformed_and_overlong_lines() {
        let (_, lines) = frame(&[b"\x1e@monarch {\"nope\":1}\n"]);
        // the line, and why it cannot be interpreted
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].starts_with("malformed @monarch {\"nope\":1} (")
                && lines[0].contains("unknown variant `nope`"),
            "{lines:?}"
        );
        let mut long = b"\x1e@monarch ".to_vec();
        long.resize(LINE_LIMIT + 100, b'x');
        long.extend_from_slice(b"\nafter\n");
        let (out, lines) = frame(&[&long]);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("longer than"), "{lines:?}");
        assert_eq!(out, b"after\n", "the rest of the long line is discarded");
    }
}
