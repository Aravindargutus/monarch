//! The target agent (TOR §26): runs on the target, without the standard
//! library or an allocator, and talks to Monarch on the host through a byte
//! channel the board support package provides.
//!
//! Each line the agent writes is the record separator (U+001E), `@monarch `,
//! one JSON object, and a line feed. The separator keeps a line distinct from
//! output of the code under test that does not end in a line feed. A line
//! that a panic or crash interrupts ends with the cancel character (U+0018)
//! instead, and the host discards it. The host sends one command line:
//! `list`, or `run` and a test identity. Each start of the target runs at
//! most one test, then ends.

#![no_std]

use core::cell::UnsafeCell;
use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, Ordering, compiler_fence};

use monarch_core::{TESTS, TestDef};

pub mod record;

/// Protocol of the lines between the agent and the host (TOR-MON-261).
pub const PROTOCOL: &str = "monarch-target/1";
/// Starts every line (TOR-MON-268).
const START: &[u8] = b"\x1e@monarch ";
/// Ends a line that a panic or crash interrupted (TOR-MON-268).
const CANCEL: &[u8] = b"\x18\n";
/// The longest command accepted, stated in the ready line (TOR-MON-269).
pub const COMMAND_MAX: usize = 1024;

/// The byte channel to the host, provided by the board support package.
pub trait Transport {
    /// Sends bytes to the host, in order.
    fn write(&mut self, bytes: &[u8]);
    /// Waits for and returns the next byte from the host.
    fn read_byte(&mut self) -> u8;
    /// Ends this start of the target, for example by powering it off or
    /// resetting it. Called after the agent's last line.
    fn end(&mut self) -> !;
}

struct State {
    transport: Option<*mut dyn Transport>,
}

/// The target runs the agent on one core with no other thread of execution
/// touching it (OC-12), so this state needs no lock. `run` sets it once,
/// before any test, and nothing changes it after.
struct Global(UnsafeCell<State>);

// SAFETY: accessed from one thread of execution only (OC-12).
unsafe impl Sync for Global {}

static STATE: Global = Global(UnsafeCell::new(State { transport: None }));

fn state() -> *mut State {
    STATE.0.get()
}

// The flags an exception handler reads, through `report_crash`, while the
// code it interrupted had them set. Atomic, so the compiler neither
// drops nor moves their stores past the calls and fences around them; read
// and written only by plain loads and stores, which a core running with its
// MMU off can perform where exclusive accesses fault.
/// A panic or crash is being reported.
static ENDING: AtomicBool = AtomicBool::new(false);
/// A line has been started and not yet ended.
static OPEN: AtomicBool = AtomicBool::new(false);
/// A call into the channel is in progress.
static BUSY: AtomicBool = AtomicBool::new(false);

fn set(flag: &AtomicBool, value: bool) {
    compiler_fence(Ordering::SeqCst);
    flag.store(value, Ordering::Relaxed);
    compiler_fence(Ordering::SeqCst);
}

fn get(flag: &AtomicBool) -> bool {
    compiler_fence(Ordering::SeqCst);
    flag.load(Ordering::Relaxed)
}

/// Calls `f` with the channel, if `run` has installed it and no call into
/// it is in progress.
///
/// No reference to the channel outlives one call. Formatting a value of the
/// code under test runs between calls, so a panic or crash in that code can
/// report through the channel without a second live mutable reference. A
/// panic or fault inside the channel's own functions is not reported through
/// it: the channel is not entered again (OC-12).
fn with_transport<R>(f: impl FnOnce(&mut dyn Transport) -> R) -> Option<R> {
    // SAFETY: single thread of execution (OC-12); the pointer was made from a
    // `&'static mut` in `run`, `busy` refuses a second entry while a call is
    // in progress, and the reference made here ends with `f`.
    unsafe {
        let t = (*state()).transport.filter(|_| !get(&BUSY))?;
        set(&BUSY, true);
        let r = f(&mut *t);
        set(&BUSY, false);
        Some(r)
    }
}

fn emit(bytes: &[u8]) {
    with_transport(|t| t.write(bytes));
}

/// Starts the agent: writes the ready line, reads one command, and carries
/// it out. Call it from the board support package once the channel works.
pub fn run(transport: &'static mut dyn Transport) -> ! {
    // SAFETY: single thread of execution (OC-12).
    unsafe { (*state()).transport = Some(transport as *mut dyn Transport) };
    line(|o| {
        o.raw("{\"ready\":{\"protocol\":");
        o.str(PROTOCOL);
        o.raw(",\"version\":");
        o.str(env!("CARGO_PKG_VERSION"));
        o.raw(",\"target\":");
        o.str(env!("MONARCH_TARGET"));
        o.raw(",\"rustc\":");
        o.str(env!("MONARCH_RUSTC_VERSION"));
        o.raw(",\"command_max\":");
        o.display(&COMMAND_MAX);
        o.raw("}}");
    });
    let mut buf = [0u8; COMMAND_MAX];
    let command = read_line(&mut buf);
    match command {
        Some("list") => list(),
        Some(c) if c.starts_with("run ") => run_test(&c[4..]),
        Some(c) => error(format_args!("unknown command `{c}`")),
        None => error(format_args!(
            "the command is longer than {COMMAND_MAX} bytes or is not UTF-8"
        )),
    }
    end()
}

fn read_line(buf: &mut [u8]) -> Option<&str> {
    let mut n = 0;
    let mut overflow = false;
    loop {
        match with_transport(|t| t.read_byte())? {
            b'\n' => break,
            b'\r' => {}
            b if n < buf.len() => {
                buf[n] = b;
                n += 1;
            }
            _ => overflow = true,
        }
    }
    if overflow {
        return None;
    }
    core::str::from_utf8(&buf[..n]).ok()
}

/// TOR-MON-262: every registered test in identity order, without allocating:
/// each pass finds the next identity, so listing N tests takes N passes,
/// which for the tests of one image is little. Every entry with an identity
/// is listed, so one given twice, which only an entry made outside
/// `#[monarch_test]` can be, reaches the host, which refuses it.
fn list() {
    let mut previous: Option<&str> = None;
    let mut count = 0u64;
    loop {
        let next = TESTS
            .iter()
            .filter(|t| previous.is_none_or(|p| t.id.as_bytes() > p.as_bytes()))
            .min_by(|a, b| a.id.as_bytes().cmp(b.id.as_bytes()));
        let Some(first) = next else { break };
        for t in TESTS.iter().filter(|t| t.id == first.id) {
            list_one(t);
            count += 1;
        }
        previous = Some(first.id);
    }
    line(|o| {
        o.raw("{\"listed\":");
        o.display(&count);
        o.raw("}");
    });
}

fn list_one(t: &TestDef) {
    line(|o| {
        o.raw("{\"test\":{\"id\":");
        o.str(t.id);
        o.raw(",\"file\":");
        o.str(t.file);
        o.raw(",\"line\":");
        o.display(&t.line);
        o.raw(",\"requirements\":");
        o.strs(t.requirements);
        o.raw(",\"test_type\":");
        o.str(t.test_type.name());
        o.raw(",\"method\":");
        o.str(t.method.name());
        o.raw(",\"coupling\":");
        o.strs(t.coupling);
        o.raw(",\"test_cases\":");
        o.strs(t.test_cases);
        o.raw(",\"tags\":");
        o.strs(t.tags);
        o.raw(",\"expect_crash\":");
        o.raw(if t.expect_crash { "true" } else { "false" });
        o.raw(",\"expect_stderr\":");
        match t.expect_stderr {
            Some(s) => o.str(s),
            None => o.raw("null"),
        }
        o.raw(",\"timeout_ms\":");
        match t.timeout_ms {
            Some(ms) => o.display(&ms),
            None => o.raw("null"),
        }
        o.raw("}}");
    });
}

/// TOR-MON-263.
fn run_test(id: &str) {
    let Some(test) = TESTS.iter().find(|t| t.id == id) else {
        error(format_args!("no registered test `{id}`"));
        return;
    };
    line(|o| {
        o.raw("{\"start\":");
        o.str(test.id);
        o.raw("}");
    });
    (test.run)();
    end_line("returned");
}

fn error(message: fmt::Arguments<'_>) {
    line(|o| {
        o.raw("{\"error\":");
        o.fmt_str(message);
        o.raw("}");
    });
}

pub(crate) fn end_line(how: &str) {
    line(|o| {
        o.raw("{\"end\":");
        o.str(how);
        o.raw("}");
    });
}

/// Ends this start of the target. Without a transport there is nothing to
/// end through, so the target waits for the host's timeout.
pub(crate) fn end() -> ! {
    // SAFETY: single thread of execution (OC-12); no call into the channel
    // is in progress, so this reference is the only one, and it is not given
    // up.
    unsafe {
        if let Some(t) = (*state()).transport.filter(|_| !get(&BUSY)) {
            set(&BUSY, true);
            (*t).end()
        }
    }
    loop {
        core::hint::spin_loop();
    }
}

/// Ends a line that a panic or crash interrupted, and reports whether this is
/// the first panic or crash. A second one, from reporting the first, ends the
/// target without another line.
fn ending() -> bool {
    let (open, again) = (get(&OPEN), get(&ENDING));
    set(&OPEN, false);
    set(&ENDING, true);
    if open {
        emit(CANCEL);
    }
    !again
}

/// Reports a panic and ends the test (TOR-MON-264). The agent's own
/// `#[panic_handler]` calls this; a board support package with its own
/// handler calls it from there.
pub fn panicked(info: &core::panic::PanicInfo<'_>) -> ! {
    if ending() {
        line(|o| {
            o.raw("{\"panic\":{\"message\":");
            o.fmt_str(format_args!("{}", info.message()));
            o.raw(",\"location\":");
            match info.location() {
                Some(l) => o.fmt_str(format_args!("{}:{}:{}", l.file(), l.line(), l.column())),
                None => o.raw("null"),
            }
            o.raw("}}");
        });
    }
    end()
}

/// Reports that the test ended abnormally, for example from an exception
/// handler, and ends the test (TOR-MON-265).
pub fn report_crash(reason: fmt::Arguments<'_>) -> ! {
    if ending() {
        line(|o| {
            o.raw("{\"crash\":");
            o.fmt_str(reason);
            o.raw("}");
        });
    }
    end()
}

#[cfg(feature = "panic-handler")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    panicked(info)
}

/// Writes one protocol line. Does nothing before `run` installs the channel.
pub(crate) fn line(f: impl FnOnce(&mut Out)) {
    // SAFETY: single thread of execution (OC-12).
    if unsafe { (*state()).transport.is_none() } {
        return;
    }
    set(&OPEN, true);
    emit(START);
    f(&mut Out(()));
    emit(b"\n");
    // Cleared after the line feed: a crash just after it cancels a
    // complete line, which the host reads as output, where clearing it first
    // would leave the line unended and the host discard it.
    set(&OPEN, false);
}

/// Writes JSON to the channel as it is produced, with nothing buffered.
pub(crate) struct Out(());

impl Out {
    pub(crate) fn raw(&mut self, s: &str) {
        emit(s.as_bytes());
    }

    /// A JSON string (TOR-MON-267).
    pub(crate) fn str(&mut self, s: &str) {
        self.fmt_str(format_args!("{s}"));
    }

    pub(crate) fn fmt_str(&mut self, args: fmt::Arguments<'_>) {
        self.raw("\"");
        let _ = Escaped.write_fmt(args);
        self.raw("\"");
    }

    /// The `Debug` form of a value, as a JSON string.
    pub(crate) fn debug(&mut self, value: &dyn fmt::Debug) {
        self.fmt_str(format_args!("{value:?}"));
    }

    pub(crate) fn display(&mut self, value: &dyn fmt::Display) {
        let _ = write!(Escaped, "{value}");
    }

    pub(crate) fn strs(&mut self, items: &[&str]) {
        self.raw("[");
        for (i, s) in items.iter().enumerate() {
            if i > 0 {
                self.raw(",");
            }
            self.str(s);
        }
        self.raw("]");
    }
}

/// Escapes text for the inside of a JSON string.
struct Escaped;

impl Write for Escaped {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let mut start = 0;
        for (i, c) in s.char_indices() {
            let escape: Option<&[u8]> = match c {
                '"' => Some(b"\\\""),
                '\\' => Some(b"\\\\"),
                '\n' => Some(b"\\n"),
                '\r' => Some(b"\\r"),
                '\t' => Some(b"\\t"),
                _ => None,
            };
            if escape.is_none() && (c as u32) >= 0x20 {
                continue;
            }
            emit(&s.as_bytes()[start..i]);
            match escape {
                Some(e) => emit(e),
                None => {
                    const HEX: &[u8; 16] = b"0123456789abcdef";
                    let b = c as u8;
                    emit(&[
                        b'\\',
                        b'u',
                        b'0',
                        b'0',
                        HEX[(b >> 4) as usize],
                        HEX[(b & 15) as usize],
                    ]);
                }
            }
            start = i + c.len_utf8();
        }
        emit(&s.as_bytes()[start..]);
        Ok(())
    }
}
