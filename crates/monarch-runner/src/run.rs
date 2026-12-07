//! Entry point of a Monarch test binary (TOR §5, §7–§15).

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, mpsc};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::child::{self, CHILD_ENV, REPORT_ENV};
use crate::cli::{self, Options};
use crate::clock;
use crate::dispositions;
use crate::exec::{self, Execution};
use crate::ident;
use crate::junit;
use crate::profiles;
use crate::registry::{TestDef, registered};
use crate::reqfile::{self, IdFile};
use crate::target::{self, Ready, Target};
use crate::types::{
    CouplingRecord, CoverageRecord, Disposition, Executable, ExecutionContext, Header,
    INVENTORY_SCHEMA, Input, InputRole, InventoryHeader, InventoryRecord, Record, RegisteredRecord,
    RunMode, SCHEMA, Status, StatusCounts, SummaryRecord, TestCaseRecord, TestRecord, Verdict,
};
use crate::types::{CoverageDirectory, ProfileCounts};

pub const DEFAULT_TIMEOUT_MS: u64 = 60_000;
const CONFIG_ERROR: i32 = 2;
const RESULTS_WRITE_FAILURE: i32 = 3;
/// TOR-MON-048, 276: the test environment failed during the run.
const ENVIRONMENT_FAILURE: i32 = 4;

/// Call from the `main` function of a `harness = false` test target.
pub fn main() -> ! {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // A child only when Monarch started this process for one test: a
    // MONARCH_CHILD_TEST left in a caller's environment does not bypass the
    // command line (TOR-MON-040).
    if let [arg] = args.as_slice()
        && arg == child::CHILD_ARG
        && let Ok(id) = std::env::var(CHILD_ENV)
    {
        let report = std::env::var_os(REPORT_ENV).unwrap_or_default();
        child::run_child(&id, Path::new(&report));
    }
    std::process::exit(run(args));
}

/// The next test to start, and whether the run has stopped.
struct Admission {
    next: usize,
    stopped: bool,
}

/// A test whose process has started.
enum Launched {
    /// With `--coverage-profiles`, the identity of the test's directory.
    Host(exec::Launched, Option<profiles::DirId>),
    Target(target::Session),
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A JSON Lines file, and the SHA-256 of the bytes written to it: the digest
/// the JUnit view cites is of what Monarch wrote, never of whatever the path
/// names when read back, and is taken without reading a FIFO or device
/// (TOR-MON-172).
struct JsonLines(BufWriter<File>, Sha256);

impl JsonLines {
    fn new(file: File) -> Self {
        JsonLines(BufWriter::new(file), Sha256::new())
    }

    fn write(&mut self, record: &impl Serialize) -> io::Result<()> {
        let mut line = serde_json::to_vec(record)?;
        line.push(b'\n');
        self.0.write_all(&line)?;
        self.1.update(&line);
        self.0.flush()
    }

    fn sha256(&self) -> String {
        self.1
            .clone()
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

struct Plan {
    selected: Vec<&'static TestDef>,
    requirements: Option<Vec<String>>,
    test_cases: Option<Vec<String>>,
    couplings: Option<Vec<String>>,
    dispositions: BTreeMap<String, Disposition>,
    /// TOR-MON-313: the versions of the trace records, as read.
    trace_versions: Option<crate::types::TraceVersions>,
    results: Option<(PathBuf, JsonLines)>,
    junit: Option<(PathBuf, File)>,
    /// TOR-MON-308: the evidence manifest, opened with the other outputs.
    evidence: Option<File>,
    executable: Executable,
    inputs: Vec<Input>,
    revision: crate::types::Revision,
    /// The coverage directory, created and held open (TOR-MON-288).
    coverage: Option<profiles::Root>,
}

type Cited = fn(&TestDef) -> &'static [&'static str];

fn config_error(errors: &[String]) -> i32 {
    for e in errors {
        eprintln!("monarch: error: {e}");
    }
    eprintln!("monarch: configuration error; no test was executed (TOR-MON-102)");
    CONFIG_ERROR
}

fn non_blank(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|v| !v.trim().is_empty())
}

/// Reads an identifier file and reports every test citing an identifier not in it.
fn id_file(
    path: Option<&PathBuf>,
    kind: IdFile,
    all: &[&'static TestDef],
    cited: Cited,
    unknown_req: &str,
    loaded: &mut Vec<(InputRole, PathBuf, ident::Loaded)>,
    errors: &mut Vec<String>,
) -> Option<Vec<String>> {
    let path = path?;
    match reqfile::read(path, kind) {
        Ok((ids, file)) => {
            loaded.push((kind.role, path.clone(), file));
            let known: HashSet<&str> = ids.iter().map(String::as_str).collect();
            for test in all {
                for id in cited(test) {
                    if !known.contains(id) {
                        errors.push(format!(
                            "test {} cites {id}, which is not in the {} ({unknown_req})",
                            test.id, kind.name
                        ));
                    }
                }
            }
            Some(ids)
        }
        Err(mut e) => {
            errors.append(&mut e);
            None
        }
    }
}

/// Every check that can fail before a test runs (TOR-MON-102).
fn plan(
    opts: &Options,
    all: &[&'static TestDef],
    target: Option<(&Target, &Executable, &Ready)>,
) -> Result<Plan, Vec<String>> {
    let mut errors = Vec::new();
    let revision = ident::revision();
    if opts.formal {
        for (given, msg) in [
            (
                opts.requirements.is_some(),
                "--formal requires --requirements (TOR-MON-090)",
            ),
            (
                non_blank(&opts.config_id),
                "--formal requires a non-blank --config-id (TOR-MON-091)",
            ),
            (
                non_blank(&opts.environment),
                "--formal requires a non-blank --environment (TOR-MON-092)",
            ),
            (
                opts.results.is_some(),
                "--formal requires --results (TOR-MON-093)",
            ),
            (
                opts.filters.is_empty()
                    && opts.skips.is_empty()
                    && opts.tags.is_empty()
                    && opts.skip_tags.is_empty()
                    && !opts.ignored,
                "--formal forbids --filter, --skip, --tag, --skip-tag, and --ignored (TOR-MON-094)",
            ),
            (
                opts.test_cases.is_some(),
                "--formal requires --test-cases (TOR-MON-124)",
            ),
        ] {
            if !given {
                errors.push(msg.to_owned());
            }
        }
        if !revision.available {
            errors.push(
                "--formal requires a source revision; none is available (TOR-MON-096)".to_owned(),
            );
        } else if revision.modified == Some(true) {
            errors.push(
                "--formal requires a working tree without uncommitted changes (TOR-MON-096)"
                    .to_owned(),
            );
        }
        for test in all.iter().filter(|t| t.test_cases.is_empty()) {
            errors.push(format!(
                "--formal requires every test to cite a test case; {} cites none (TOR-MON-125)",
                test.id
            ));
        }
    }

    // TOR-MON-161: each input file is read once; what governs the run is
    // what its digest and identity describe.
    let mut loaded: Vec<(InputRole, PathBuf, ident::Loaded)> = Vec::new();
    let requirements = id_file(
        opts.requirements.as_ref(),
        reqfile::REQUIREMENTS,
        all,
        |t| t.requirements,
        "TOR-MON-085",
        &mut loaded,
        &mut errors,
    );
    let test_cases = id_file(
        opts.test_cases.as_ref(),
        reqfile::TEST_CASES,
        all,
        |t| t.test_cases,
        "TOR-MON-122",
        &mut loaded,
        &mut errors,
    );
    let couplings = id_file(
        opts.couplings.as_ref(),
        reqfile::COUPLINGS,
        all,
        |t| t.coupling,
        "TOR-MON-131",
        &mut loaded,
        &mut errors,
    );

    let dispositions = match &opts.dispositions {
        None => BTreeMap::new(),
        Some(path) => {
            let ids: HashSet<&str> = all.iter().map(|t| t.id).collect();
            match dispositions::read(path, &ids) {
                Ok((d, file)) => {
                    loaded.push((InputRole::Dispositions, path.clone(), file));
                    d
                }
                Err(mut e) => {
                    errors.append(&mut e);
                    BTreeMap::new()
                }
            }
        }
    };

    // TOR-MON-312 to 314: the versions of the trace records, read once and
    // copied as given.
    let trace_versions = match &opts.trace_versions {
        None => None,
        Some(path) => match crate::trace_versions::read(path) {
            Ok((versions, file)) => {
                loaded.push((InputRole::TraceVersions, path.clone(), file));
                Some(versions)
            }
            Err(mut e) => {
                errors.append(&mut e);
                None
            }
        },
    };

    // TOR-MON-160, 161, 163, 283: identify the executable and every input file.
    // TOR-MON-259: the identity of every file read, to compare the outputs
    // with once they are open.
    let mut read: Vec<(String, PathBuf, ident::FileId)> = Vec::new();
    let executable = match target {
        Some((t, image, _)) => {
            read.push(("the target image".to_owned(), t.image.clone(), t.image_id));
            Ok(image.clone())
        }
        None => ident::executable_read().map(|(e, id)| {
            read.push(("the test executable".to_owned(), PathBuf::from(&e.path), id));
            e
        }),
    }
    .unwrap_or_else(|e| {
        errors.push(e);
        Executable {
            path: String::new(),
            sha256: String::new(),
        }
    });
    let mut inputs = Vec::new();
    for (role, path, file) in &loaded {
        read.push((format!("the {role:?} input"), path.clone(), file.id));
        inputs.push(ident::input_loaded(*role, path, file));
    }
    if let Some(manifest) = &opts.artifacts {
        match ident::manifest(manifest) {
            Ok((files, id)) => {
                read.push(("the --artifacts file".to_owned(), manifest.clone(), id));
                for f in files {
                    match ident::input(InputRole::Artifact, &f) {
                        Ok((i, id)) => {
                            read.push(("an artifact".to_owned(), f.clone(), id));
                            inputs.push(i);
                        }
                        Err(e) => errors.push(e),
                    }
                }
            }
            Err(mut e) => errors.append(&mut e),
        }
    }

    let selected: Vec<&'static TestDef> = all
        .iter()
        .copied()
        .filter(|t| crate::select::selected(t, opts))
        .collect();
    if let Some((_, _, ready)) = target {
        for test in selected.iter().filter(|t| t.expect_stderr.is_some()) {
            errors.push(format!(
                "test {} sets expect_stderr, which a target cannot meet: it has no stderr (TOR-MON-285)",
                test.id
            ));
        }
        // TOR-MON-306: an ordinal is at most 4294967295.
        if opts.evidence.is_some() && selected.len() as u64 > u64::from(u32::MAX) {
            errors.push(format!(
                "{} tests are selected; with --evidence a run has at most {} (TOR-MON-306)",
                selected.len(),
                u32::MAX
            ));
        }
        for (n, test) in selected.iter().enumerate() {
            // The command as it will be sent: with --evidence, with the
            // test's own ordinal (TOR-MON-269).
            let ordinal = opts.evidence.as_ref().map(|_| n as u64 + 1);
            let length = target::run_command(test, ordinal).len();
            if length > ready.command_max {
                errors.push(format!(
                    "the command to run test {} is {length} bytes; the target accepts at most {} (TOR-MON-269)",
                    test.id, ready.command_max
                ));
            }
        }
    }
    if selected.is_empty() {
        errors.push(if all.is_empty() {
            "no test is registered (TOR-MON-103)".to_owned()
        } else {
            "no registered test is selected by the given selection options (TOR-MON-103)".to_owned()
        });
    }

    // TOR-MON-308: the evidence manifest is an output like the others, so
    // it is checked against them and the inputs, and opened, before any
    // test runs (it must never replace the results).
    let manifest = opts
        .evidence
        .as_ref()
        .map(|dir| dir.join(crate::evidence::NAME));
    let outputs = [
        ("--results", &opts.results),
        ("--junit", &opts.junit),
        ("the evidence manifest", &manifest),
    ];
    errors.append(&mut aliases(opts, target.map(|(t, _, _)| t), &outputs));
    let coverage = opts
        .coverage_profiles
        .as_deref()
        .and_then(|value| profiles::absolute(value).map_err(|e| errors.push(e)).ok());

    if !errors.is_empty() {
        return Err(errors);
    }
    // TOR-MON-258, 310: no two outputs are one file, by any path or link,
    // each pair checked before any output is opened. Where files have no
    // identity, this check by path is the only one.
    let named: Vec<(&str, &PathBuf)> = outputs
        .iter()
        .filter_map(|(option, path)| path.as_ref().map(|p| (*option, p)))
        .collect();
    let mut same = Vec::new();
    for (k, (option, path)) in named.iter().enumerate() {
        for (other, earlier) in &named[..k] {
            if same_file(earlier, path) {
                same.push(format!(
                    "{other} and {option} name the same file {} (TOR-MON-258)",
                    path.display()
                ));
            }
        }
    }
    if !same.is_empty() {
        return Err(same);
    }

    // TOR-MON-288, 289: created before any output is opened, so failing to
    // create it leaves every output untouched; it is removed again, empty,
    // when a later check fails.
    let root = match &coverage {
        Some(dir) => Some(profiles::create(dir).map_err(|e| vec![e])?),
        None => None,
    };
    // The outputs this run created, one inside the directory included, are
    // removed first; the directory goes only when it is still the one
    // created and is empty.
    let discard = || {
        if let Some(root) = &root {
            root.discard();
        }
    };
    // Open every output before emptying any, so a configuration error leaves
    // existing files untouched and removes only files this run created.
    let mut opened: Vec<(PathBuf, File, Option<PathBuf>)> = Vec::new();
    for (path, requirement, what) in [
        (opts.results.as_ref(), "TOR-MON-104", "results file"),
        (opts.junit.as_ref(), "TOR-MON-177", "JUnit file"),
        (manifest.as_ref(), "TOR-MON-308", "evidence manifest"),
    ] {
        let Some(path) = path else { continue };
        match open_output(path) {
            Ok((f, created)) => opened.push((path.clone(), f, created)),
            Err(e) => {
                let mut errors = vec![format!(
                    "cannot create {what} {}: {e} ({requirement})",
                    path.display()
                )];
                errors.extend(remove_created(&opened));
                discard();
                return Err(errors);
            }
        }
    }
    // Labelled by position: two outputs can share a path, and each must be
    // named for what it is (TOR-MON-258, 310).
    let labels: Vec<&str> = [
        ("--results", &opts.results),
        ("--junit", &opts.junit),
        ("the evidence manifest", &manifest),
    ]
    .into_iter()
    .filter(|(_, o)| o.is_some())
    .map(|(n, _)| n)
    .collect();
    let handles: Vec<(&str, &Path, &File)> = opened
        .iter()
        .zip(labels)
        .map(|((p, f, _), option)| (option, p.as_path(), f))
        .collect();
    let mut errors = opened_aliases(&handles, &read);
    if let Some(dir) = &coverage {
        errors.extend(inside_coverage(dir, &handles));
    }
    if !errors.is_empty() {
        errors.extend(remove_created(&opened));
        discard();
        return Err(errors);
    }
    // Only a regular file can be truncated; on Linux a FIFO or device
    // rejects it. Every output is emptied before any is used, and a failure
    // removes the files this run created, as a configuration error does.
    // An existing output emptied before another fails to empty stays empty:
    // its contents cannot be restored, and the run, refused, writes nothing
    // in it (accepted; DO-330 assessment §4).
    for (path, file, _) in &opened {
        let regular = file.metadata().map(|m| m.is_file()).unwrap_or(false);
        if regular && let Err(e) = file.set_len(0) {
            let mut errors = vec![format!("cannot empty {}: {e}", path.display())];
            errors.extend(remove_created(&opened));
            discard();
            return Err(errors);
        }
    }
    // By position, as the labels: the outputs were opened in this order.
    let mut results = None;
    let mut junit = None;
    let mut evidence = None;
    let kinds = [
        opts.results.is_some(),
        opts.junit.is_some(),
        manifest.is_some(),
    ];
    let present = kinds
        .iter()
        .enumerate()
        .filter(|(_, p)| **p)
        .map(|(k, _)| k);
    for (k, (path, file, _)) in present.zip(opened) {
        match k {
            0 => results = Some((path, JsonLines::new(file))),
            1 => junit = Some((path, file)),
            _ => evidence = Some(file),
        }
    }
    Ok(Plan {
        selected,
        requirements,
        test_cases,
        couplings,
        dispositions,
        trace_versions,
        results,
        junit,
        evidence,
        executable,
        inputs,
        revision,
        coverage: root,
    })
}

/// TOR-MON-259: an output file that is the test executable, the target
/// image, or an input file, by any path, before any output is opened.
/// The files an output must not be: the test executable or target image and
/// every input named on the command line or in the artifacts manifest. A
/// file already read carries the identity it had then: the target image as
/// staged, and the manifest as read here, once.
#[allow(clippy::type_complexity)]
fn protected(
    opts: &Options,
    target: Option<&Target>,
) -> (Vec<(String, PathBuf, Option<ident::FileId>)>, Vec<String>) {
    let mut inputs: Vec<(String, PathBuf, Option<ident::FileId>)> = Vec::new();
    match target {
        Some(t) => inputs.push((
            "the target image".to_owned(),
            t.image.clone(),
            Some(t.image_id),
        )),
        None => {
            if let Ok(exe) = std::env::current_exe() {
                inputs.push(("the test executable".to_owned(), exe, None));
            }
        }
    }
    for (option, path) in [
        ("--requirements", &opts.requirements),
        ("--test-cases", &opts.test_cases),
        ("--couplings", &opts.couplings),
        ("--dispositions", &opts.dispositions),
        ("--trace-versions", &opts.trace_versions),
    ] {
        if let Some(p) = path {
            inputs.push((format!("the {option} file"), p.clone(), None));
        }
    }
    let mut errors = Vec::new();
    if let Some(manifest) = &opts.artifacts {
        match ident::manifest_paths(manifest) {
            Ok((files, id)) => {
                inputs.push((
                    "the --artifacts file".to_owned(),
                    manifest.clone(),
                    Some(id),
                ));
                inputs.extend(
                    files
                        .into_iter()
                        .map(|f| ("an artifact".to_owned(), f, None)),
                );
            }
            Err(e) => {
                inputs.push(("the --artifacts file".to_owned(), manifest.clone(), None));
                errors.push(e);
            }
        }
    }
    (inputs, errors)
}

/// TOR-MON-259, before any output is opened, by path.
fn aliases(
    opts: &Options,
    target: Option<&Target>,
    outputs: &[(&str, &Option<PathBuf>)],
) -> Vec<String> {
    if outputs.iter().all(|(_, o)| o.is_none()) {
        return Vec::new();
    }
    let (inputs, mut errors) = protected(opts, target);
    errors.append(&mut path_aliases(&inputs, outputs));
    errors
}

/// TOR-MON-259 by path, against files already listed.
fn path_aliases(
    inputs: &[(String, PathBuf, Option<ident::FileId>)],
    outputs: &[(&str, &Option<PathBuf>)],
) -> Vec<String> {
    let mut errors = Vec::new();
    for (option, output) in outputs {
        let Some(output) = output else { continue };
        for (what, input, _) in inputs {
            if same_file(output, input) {
                errors.push(format!(
                    "{option} {} is {what}, {}; Monarch would overwrite it (TOR-MON-259)",
                    output.display(),
                    input.display()
                ));
            }
        }
    }
    errors
}

/// TOR-MON-258, 259, on the files as opened and before any is emptied: a
/// path checked earlier may name another file by the time it is opened.
/// Outputs are compared with each other and with the identities of the
/// inputs as they were read. On Unix an output whose identity cannot be read
/// is rejected; elsewhere files have no identity and only the path check
/// before opening applies.
/// Opens an output for writing without emptying it, and the file this run
/// created to do so. A file is this run's only when an
/// exclusive create made it, so neither a file that appeared meanwhile nor
/// any of the caller's symbolic links is ever removed. A link, which an
/// exclusive create refuses even when it names nothing yet, is followed one
/// step at a time, as the kernel would follow it, and the file at its end is
/// created exclusively, which is then this run's; the links stay the
/// caller's.
fn open_output(path: &Path) -> io::Result<(File, Option<PathBuf>)> {
    let exclusive = |p: &Path| File::options().write(true).create_new(true).open(p);
    for at in link_chain(path) {
        match exclusive(&at) {
            Ok(f) => return Ok((f, Some(at))),
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
            Err(_) => {}
        }
    }
    // Something is at the end: opened as it is, and not this run's.
    File::options()
        .write(true)
        .truncate(false)
        .open(path)
        .map(|f| (f, None))
}

/// Removes the files this run created; files and links that were there are
/// kept, and so is a file put in place of one this run created.
/// Returns what could not be cleaned up, which the configuration
/// error reports.
fn remove_created(opened: &[(PathBuf, File, Option<PathBuf>)]) -> Vec<String> {
    opened
        .iter()
        .filter_map(|(_, file, created)| remove_own(created.as_deref()?, file).err())
        .collect()
}

/// TOR-MON-304: removes `path` only while it still names `file`, the file
/// this run created there. A name cannot be removed on condition of what it
/// names, so the entry is first moved, without replacing anything, into a
/// directory Monarch creates for the purpose beside it, with access for its
/// owner only, and holds open; only there is it examined and removed, by
/// that directory's handle, where no other user can replace it.
/// Processes of Monarch's own account are trusted to leave it
/// alone (OC-19). When the entry is not this run's file it is moved back,
/// without replacing anything, or left in that directory, and either way
/// reported. When the directory cannot be made so, nothing is moved: the
/// entry is left and reported. A file no longer at its path is reported
/// unless the handle shows it has no name left.
#[cfg(any(target_os = "linux", target_vendor = "apple"))]
fn remove_own(path: &Path, file: &File) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    let ours = file.metadata().map(|m| (m.dev(), m.ino())).map_err(|e| {
        format!(
            "{} is left in place: the file this run created there cannot be examined: {e}",
            path.display()
        )
    })?;
    // Not ours already: left alone, untouched.
    match std::fs::symlink_metadata(path).map(|m| (m.dev(), m.ino())) {
        Ok(here) if here == ours => {}
        Ok(_) => {
            return Err(rollback::replaced(path, file));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return rollback::unlinked(path, file),
        Err(e) => {
            return Err(format!(
                "{} is left in place: it cannot be examined: {e}",
                path.display()
            ));
        }
    }
    rollback::remove_taken(path, file)
}

/// Elsewhere a file's identity cannot be compared with what a name holds,
/// so nothing is removed: the file this run created is left and reported
/// (TOR-MON-304).
#[cfg(not(any(target_os = "linux", target_vendor = "apple")))]
fn remove_own(path: &Path, _: &File) -> Result<(), String> {
    Err(format!(
        "{} is left in place: on this platform Monarch cannot establish that it is still the file this run created",
        path.display()
    ))
}

/// The removal of an output, done in a directory of Monarch's own (TOR-MON-304).
#[cfg(any(target_os = "linux", target_vendor = "apple"))]
mod rollback {
    use std::ffi::{CString, OsStr};
    use std::fs::File;
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    /// The name of the one entry Monarch moves into its directory.
    const TAKEN: &str = "output";

    fn c(name: &OsStr) -> io::Result<CString> {
        Ok(CString::new(name.as_bytes())?)
    }

    fn check(r: libc::c_int) -> io::Result<()> {
        if r < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    fn open_dir(at: libc::c_int, name: &OsStr) -> io::Result<OwnedFd> {
        let name = c(name)?;
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        // SAFETY: a valid directory descriptor (or AT_FDCWD) and C string.
        let fd = unsafe { libc::openat(at, name.as_ptr(), flags) };
        check(fd)?;
        // SAFETY: fd is a descriptor just opened and owned by nothing else.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    fn stat_at(at: &OwnedFd, name: &OsStr) -> io::Result<libc::stat> {
        let name = c(name)?;
        // SAFETY: a zeroed stat is valid for fstatat to fill.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: a valid descriptor, C string and stat buffer.
        check(unsafe {
            libc::fstatat(
                at.as_raw_fd(),
                name.as_ptr(),
                &mut st,
                libc::AT_SYMLINK_NOFOLLOW,
            )
        })?;
        Ok(st)
    }

    fn stat(fd: &OwnedFd) -> io::Result<libc::stat> {
        // SAFETY: a zeroed stat is valid for fstat to fill.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: a valid descriptor and stat buffer.
        check(unsafe { libc::fstat(fd.as_raw_fd(), &mut st) })?;
        Ok(st)
    }

    #[allow(clippy::unnecessary_cast)]
    fn id(st: &libc::stat) -> (u64, u64) {
        (st.st_dev as u64, st.st_ino as u64)
    }

    /// Renames `from` in `from_dir` to `to` in `to_dir`, failing rather than
    /// replacing anything at `to`.
    pub(super) fn rename_exclusive(
        from_dir: &OwnedFd,
        from: &OsStr,
        to_dir: &OwnedFd,
        to: &OsStr,
    ) -> io::Result<()> {
        let (from, to) = (c(from)?, c(to)?);
        let (f, t) = (from_dir.as_raw_fd(), to_dir.as_raw_fd());
        // SAFETY: valid directory descriptors and C strings.
        #[cfg(target_vendor = "apple")]
        let r = unsafe { libc::renameatx_np(f, from.as_ptr(), t, to.as_ptr(), libc::RENAME_EXCL) };
        // SAFETY: valid directory descriptors and C strings.
        #[cfg(target_os = "linux")]
        let r =
            unsafe { libc::renameat2(f, from.as_ptr(), t, to.as_ptr(), libc::RENAME_NOREPLACE) };
        check(r)
    }

    /// A directory beside the output, made new for this rollback, accessible
    /// to its owner only, and held open: its name, and its handle.
    fn own_dir(parent: &OwnedFd) -> io::Result<(String, OwnedFd)> {
        // Bounded, whatever the output is called.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!(".monarch-rollback-{}-{nanos}", std::process::id());
        let cname = c(OsStr::new(&name))?;
        // SAFETY: a valid directory descriptor and C string.
        check(unsafe { libc::mkdirat(parent.as_raw_fd(), cname.as_ptr(), 0o700) })?;
        let dir = open_dir(parent.as_raw_fd(), OsStr::new(&name))?;
        // What was opened must be what was made: a directory of this user,
        // which no one else can enter. Otherwise it is not used.
        let st = stat(&dir)?;
        // SAFETY: geteuid cannot fail.
        let me = unsafe { libc::geteuid() };
        if st.st_mode & libc::S_IFMT != libc::S_IFDIR || st.st_uid != me || st.st_mode & 0o077 != 0
        {
            return Err(io::Error::other(format!(
                "{name} is not the directory Monarch made for the rollback"
            )));
        }
        Ok((name, dir))
    }

    /// Removes the directory `name` in `parent`, empty, when it is still `dir`.
    fn remove_own_dir(parent: &OwnedFd, name: &str, dir: &OwnedFd) {
        if let (Ok(here), Ok(ours)) = (stat_at(parent, OsStr::new(name)), stat(dir))
            && id(&here) == id(&ours)
            && let Ok(cname) = c(OsStr::new(name))
        {
            // SAFETY: a valid directory descriptor and C string; only an
            // empty directory is removed.
            unsafe { libc::unlinkat(parent.as_raw_fd(), cname.as_ptr(), libc::AT_REMOVEDIR) };
        }
    }

    /// Whether the file this run created, open as `file`, has no name left:
    /// one that was renamed, or linked elsewhere, still exists, and where is
    /// not known.
    pub(super) fn unlinked(path: &Path, file: &File) -> Result<(), String> {
        match file.metadata().map(|m| m.nlink()) {
            Ok(0) => Ok(()),
            Ok(_) => Err(format!(
                "{}, the file this run created, is no longer there but still exists elsewhere; its current location is unknown",
                path.display()
            )),
            Err(e) => Err(format!(
                "{}, the file this run created, is no longer there, and whether it still exists cannot be established: {e}",
                path.display()
            )),
        }
    }

    /// The report of an entry put in place of the file this run created at
    /// `path`: the entry is left, and the file this run created, when it
    /// still has a name, is reported too, its location unknown.
    pub(super) fn replaced(path: &Path, file: &File) -> String {
        let kept = format!(
            "{} is left in place: it is no longer the file this run created",
            path.display()
        );
        match unlinked(path, file) {
            Ok(()) => kept,
            Err(original) => format!("{kept}; {original}"),
        }
    }

    /// Moves the entry at `path` into a directory of Monarch's own and
    /// removes it there when it is the file `file` is open on; otherwise
    /// puts it back.
    pub(super) fn remove_taken(path: &Path, file: &File) -> Result<(), String> {
        let shown = path.display();
        let ours = file.metadata().map(|m| (m.dev(), m.ino())).map_err(|e| {
            format!(
                "{shown} is left in place: the file this run created there cannot be examined: {e}"
            )
        })?;
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return Err(format!(
                "{shown} is left in place: it names no file in a directory"
            ));
        };
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        let parent = open_dir(libc::AT_FDCWD, dir.as_os_str()).map_err(|e| {
            format!("{shown} is left in place: its directory cannot be opened: {e}")
        })?;
        let (own_name, own) = own_dir(&parent).map_err(|e| {
            format!("{shown} is left in place: Monarch cannot make a directory of its own to remove it in: {e}")
        })?;
        let taken = OsStr::new(TAKEN);
        let result = match rename_exclusive(&parent, name, &own, taken) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => unlinked(path, file),
            Err(e) => Err(format!("{shown} is left in place: it could not be moved to be removed: {e}")),
            Ok(()) => match stat_at(&own, taken) {
                Ok(st) if id(&st) == ours => c(taken)
                    // SAFETY: a valid directory descriptor and C string.
                    .and_then(|n| check(unsafe { libc::unlinkat(own.as_raw_fd(), n.as_ptr(), 0) }))
                    .map_err(|e| {
                        format!(
                            "{shown}, the file this run created, is left at {}/{own_name}/{TAKEN}: it could not be removed: {e}",
                            dir.display()
                        )
                    })
                    // A name linked to it elsewhere keeps it.
                    .and_then(|()| unlinked(path, file)),
                // Replaced before it was moved: put back what was taken.
                _ => match rename_exclusive(&own, taken, &parent, name) {
                    Ok(()) => Err(replaced(path, file)),
                    Err(e) => {
                        let left = format!(
                            "{shown} is no longer the file this run created; what was there is left at {}/{own_name}/{TAKEN}, as it could not be put back: {e}",
                            dir.display()
                        );
                        Err(match unlinked(path, file) {
                            Ok(()) => left,
                            Err(original) => format!("{left}; {original}"),
                        })
                    }
                },
            },
        };
        remove_own_dir(&parent, &own_name, &own);
        result
    }
}

/// TOR-MON-289: an output inside the coverage directory, which holds
/// only the tests' directories. Compared once both exist, by the output's
/// complete resolved path, so neither `..` nor a symbolic link, the last
/// component included, hides it.
fn inside_coverage(dir: &Path, outputs: &[(&str, &Path, &File)]) -> Vec<String> {
    let Ok(root) = std::fs::canonicalize(dir) else {
        return Vec::new();
    };
    outputs
        .iter()
        .filter(|(_, path, _)| std::fs::canonicalize(path).is_ok_and(|p| p.starts_with(&root)))
        .map(|(option, path, _)| {
            format!(
                "{option} {} is inside --coverage-profiles {}, which holds only the tests' directories (TOR-MON-289)",
                path.display(),
                dir.display()
            )
        })
        .collect()
}

fn opened_aliases(
    opened: &[(&str, &Path, &File)],
    inputs: &[(String, PathBuf, ident::FileId)],
) -> Vec<String> {
    let mut errors = Vec::new();
    let mut ids: Vec<(&str, &Path, ident::FileId)> = Vec::new();
    for (option, path, file) in opened {
        match ident::file_id(file) {
            Ok(id) => ids.push((option, path, id)),
            Err(e) => errors.push(format!(
                "{option} {}: cannot identify the opened file: {e} (TOR-MON-259)",
                path.display()
            )),
        }
    }
    for (k, (option, path, id)) in ids.iter().enumerate() {
        let Some(id) = id else { continue };
        for (other, _, other_id) in &ids[..k] {
            if other_id.as_ref() == Some(id) {
                errors.push(format!(
                    "{other} and {option} are the same file {} (TOR-MON-258)",
                    path.display()
                ));
            }
        }
        for (what, input, input_id) in inputs {
            if input_id.as_ref() == Some(id) {
                errors.push(format!(
                    "{option} {} is {what}, {}; Monarch would overwrite it (TOR-MON-259)",
                    path.display(),
                    input.display()
                ));
            }
        }
    }
    errors
}

/// Whether two paths name the same file, existing or not, through any
/// symbolic or hard link. Files that both exist are compared by identity;
/// otherwise each path by the file it names or would create
/// ([`destination`]), so a symbolic link whose destination does not exist
/// yet counts as that destination. Names that one file system takes as one
/// file but are spelled differently, such as names that differ only in case
/// where case is ignored, are not seen here; the check of the opened files
/// finds them.
fn same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(x), Ok(y)) = (std::fs::metadata(a), std::fs::metadata(b)) {
            return x.dev() == y.dev() && x.ino() == y.ino();
        }
    }
    destination(a) == destination(b)
}

/// How many symbolic links Monarch follows from an output's path to the
/// file it opens or creates: as many as a Linux kernel follows in one
/// lookup before it reports a loop.
const LINK_STEPS: usize = 40;

/// The paths met in following `path` one symbolic link at a time, as
/// [`open_output`] follows it: `path`, then each link's destination, a
/// relative one taken from the link's directory, ending at a path that is
/// not a link, or after [`LINK_STEPS`] links.
fn link_chain(path: &Path) -> impl Iterator<Item = PathBuf> {
    std::iter::successors(Some(path.to_path_buf()), |at| {
        let next = std::fs::read_link(at).ok()?;
        Some(match at.parent() {
            Some(dir) if next.is_relative() => dir.join(next),
            _ => next,
        })
    })
    .take(LINK_STEPS + 1)
}

/// The complete resolved path of the file `path` names or, when there is
/// none yet, of the file [`open_output`] would create for it: the first
/// path on its [`link_chain`] that resolves, or else, where the chain ends,
/// that path with its directory resolved.
fn destination(path: &Path) -> PathBuf {
    let mut end = path.to_path_buf();
    for at in link_chain(path) {
        if let Ok(resolved) = at.canonicalize() {
            return resolved;
        }
        end = at;
    }
    let dir = end
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    dir.canonicalize()
        .map(|d| d.join(end.file_name().unwrap_or_default()))
        .unwrap_or(end)
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| (*s).to_owned()).collect()
}

/// TOR-MON-126, 127.
fn inventory(
    path: &Path,
    all: &[&'static TestDef],
    ready: Option<&Ready>,
    inputs: &[(String, PathBuf, ident::FileId)],
) -> i32 {
    // Opened without emptying, checked, then emptied (TOR-MON-259).
    let file = match File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
    {
        Ok(f) => f,
        Err(e) => {
            eprintln!(
                "monarch: error: cannot write inventory {}: {e}",
                path.display()
            );
            return CONFIG_ERROR;
        }
    };
    let errors = opened_aliases(&[("--inventory", path, &file)], inputs);
    if !errors.is_empty() {
        return config_error(&errors);
    }
    let write = || -> io::Result<()> {
        if file.metadata()?.is_file() {
            file.set_len(0)?;
        }
        let mut out = JsonLines::new(file.try_clone()?);
        out.write(&InventoryRecord::Header(InventoryHeader {
            schema: INVENTORY_SCHEMA.to_owned(),
            monarch_version: env!("CARGO_PKG_VERSION").to_owned(),
            rustc_version: ready.map_or_else(
                || env!("MONARCH_RUSTC_VERSION").to_owned(),
                |r| r.rustc.clone(),
            ),
            target: ready.map_or_else(|| env!("MONARCH_TARGET").to_owned(), |r| r.target.clone()),
            host_os: std::env::consts::OS.to_owned(),
            registered_tests: all.len() as u64,
        }))?;
        for t in all {
            out.write(&InventoryRecord::Registered(RegisteredRecord {
                id: t.id.to_owned(),
                file: t.file.to_owned(),
                line: t.line,
                requirements: owned(t.requirements),
                test_type: t.test_type,
                method: t.method,
                coupling: owned(t.coupling),
                test_cases: owned(t.test_cases),
                tags: owned(t.tags),
                expect_crash: t.expect_crash,
                expect_stderr: t.expect_stderr.map(str::to_owned),
                timeout_ms: t.timeout_ms,
            }))?;
        }
        Ok(())
    };
    match write() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!(
                "monarch: error: cannot write inventory {}: {e}",
                path.display()
            );
            CONFIG_ERROR
        }
    }
}

/// TOR-MON-049: where child processes write their reports.
fn scratch_dir() -> io::Result<PathBuf> {
    crate::private::dir("monarch")
}

fn console(test: &TestDef, e: &Execution) {
    let status = format!("{:?}", e.status).to_lowercase();
    println!("{status:<8} {} ({} ms)", test.id, e.duration_ms);
    if let Some(m) = &e.message {
        println!("         {m}");
    }
    for c in e.checks.iter().filter(|c| !c.passed) {
        let detail = c
            .comparison
            .as_ref()
            .map(|cmp| format!(" [{} {} {}]", cmp.lhs, cmp.operator, cmp.rhs))
            .or_else(|| c.message.as_ref().map(|m| format!(" [{m}]")))
            .unwrap_or_default();
        println!(
            "         failed {}:{}: {}{detail}",
            c.file, c.line, c.expression
        );
    }
}

fn record_of(
    test: &TestDef,
    timeout_ms: u64,
    e: Execution,
    disposition: Option<Disposition>,
) -> TestRecord {
    let coverage_profile = e.coverage_profile;
    TestRecord {
        id: test.id.to_owned(),
        file: test.file.to_owned(),
        line: test.line,
        requirements: owned(test.requirements),
        test_type: test.test_type,
        method: test.method,
        coupling: owned(test.coupling),
        test_cases: owned(test.test_cases),
        tags: owned(test.tags),
        expect_crash: test.expect_crash,
        expect_stderr: test.expect_stderr.map(str::to_owned),
        timeout_ms,
        status: e.status,
        duration_ms: e.duration_ms,
        message: e.message,
        checks: e.checks,
        captures: e.captures,
        stdout: e.stdout,
        stderr: e.stderr,
        disposition,
        coverage_profile,
        ordinal: None,
    }
}

/// For each identifier, the executed tests citing it and their status counts.
fn listing(
    ids: &[String],
    executed: &[(&TestDef, Status)],
    cited: Cited,
) -> Vec<(String, Vec<String>, StatusCounts)> {
    ids.iter()
        .map(|id| {
            let mut tests = Vec::new();
            let mut counts = StatusCounts::default();
            for (test, status) in executed {
                if cited(test).contains(&id.as_str()) {
                    tests.push(test.id.to_owned());
                    counts.add(*status);
                }
            }
            (id.clone(), tests, counts)
        })
        .collect()
}

pub(crate) fn run(args: impl IntoIterator<Item = OsString>) -> i32 {
    let opts = match cli::parse(args) {
        Ok(o) => o,
        Err(errors) => return config_error(&errors),
    };
    if opts.help {
        print!("{}", cli::HELP);
        return 0;
    }
    if opts.version {
        println!("monarch {}", env!("CARGO_PKG_VERSION"));
        return 0;
    }
    // TOR-MON-094: also before listing or writing an inventory, which return
    // before the other formal-run checks.
    if opts.formal && opts.ignored {
        return config_error(&[
            "--formal forbids --filter, --skip, --tag, --skip-tag, and --ignored (TOR-MON-094)"
                .to_owned(),
        ]);
    }
    let target = match target::config(&opts) {
        Ok(t) => t,
        Err(errors) => return config_error(&errors),
    };
    // TOR-MON-272: with a target, the registry is the target image's.
    let (all, ready): (Vec<&'static TestDef>, Option<Ready>) = match &target {
        Some((t, _)) => match target::list(t) {
            Ok((ready, tests)) => (tests, Some(ready)),
            Err(errors) => return config_error(&errors),
        },
        None => (registered(), None),
    };
    if opts.list {
        // TOR-MON-243: Monarch has no ignored tests.
        if opts.ignored {
            return 0;
        }
        for t in &all {
            if opts.terse {
                println!("{}: test", t.id); // TOR-MON-242
            } else {
                println!("{}", t.id);
            }
        }
        return 0;
    }
    // TOR-MON-247: `--ignored` selects only ignored tests, and there are none.
    // A formal run rejects it with the other selection options (TOR-MON-094).
    if opts.ignored && !opts.formal && opts.inventory.is_none() {
        println!(
            "monarch: 0 executed; --ignored selects only ignored tests, and Monarch has none (TOR-MON-247)"
        );
        return 0;
    }
    if let Some(path) = &opts.inventory {
        // The files to protect are listed once, reading the artifacts
        // manifest once, and that list serves both checks. A file already
        // read keeps the identity it had then: the target image as staged
        // and the manifest as read. The others are not read for an
        // inventory, so they are identified now, without opening them; one
        // that does not exist cannot be overwritten, and any other failure
        // to identify one is an error.
        let (paths, mut errors) = protected(&opts, target.as_ref().map(|(t, _)| t));
        errors.append(&mut path_aliases(
            &paths,
            &[("--inventory", &opts.inventory)],
        ));
        if !errors.is_empty() {
            return config_error(&errors);
        }
        let mut inputs: Vec<(String, PathBuf, ident::FileId)> = Vec::new();
        for (what, p, known) in paths {
            if let Some(id) = known {
                inputs.push((what, p, id));
                continue;
            }
            match ident::path_id(&p) {
                Ok(id) => inputs.push((what, p, id)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => errors.push(format!(
                    "cannot identify {what} {}: {e}; the inventory could overwrite it (TOR-MON-259)",
                    p.display()
                )),
            }
        }
        if !errors.is_empty() {
            return config_error(&errors);
        }
        return inventory(path, &all, ready.as_ref(), &inputs);
    }
    // TOR-MON-282, 284.
    let execution = match (&target, &ready) {
        (Some((t, _)), Some(r)) => match ident::executable() {
            Ok(host_executable) => ExecutionContext::Target {
                runner: t.command.clone(),
                target: r.target.clone(),
                host_executable,
            },
            Err(e) => return config_error(&[e]),
        },
        _ => ExecutionContext::Host,
    };

    // Made before the plan creates the coverage directory and opens the
    // outputs, so no configuration error can follow them (TOR-MON-288).
    let scratch = match scratch_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("monarch: error: cannot create scratch directory: {e} (TOR-MON-102)");
            return CONFIG_ERROR;
        }
    };
    let Plan {
        selected,
        requirements,
        test_cases,
        couplings,
        dispositions,
        trace_versions,
        mut results,
        junit: junit_file,
        evidence: evidence_file,
        executable,
        inputs,
        revision,
        coverage,
    } = match plan(
        &opts,
        &all,
        target
            .as_ref()
            .zip(ready.as_ref())
            .map(|((t, image), r)| (t, image, r)),
    ) {
        Ok(p) => p,
        Err(errors) => {
            let _ = std::fs::remove_dir_all(&scratch);
            return config_error(&errors);
        }
    };

    // TOR-MON-109: a failure to record results ends the run with status 3.
    let mut write = |record: &Record| -> Result<(), i32> {
        let Some((path, file)) = &mut results else {
            return Ok(());
        };
        file.write(record).map_err(|e| {
            eprintln!(
                "monarch: error: cannot write results file {}: {e}; no further test is executed (TOR-MON-109)",
                path.display()
            );
            RESULTS_WRITE_FAILURE
        })
    };

    let header = Header {
        schema: SCHEMA.to_owned(),
        monarch_version: env!("CARGO_PKG_VERSION").to_owned(),
        rustc_version: ready.as_ref().map_or_else(
            || env!("MONARCH_RUSTC_VERSION").to_owned(),
            |r| r.rustc.clone(),
        ),
        target: ready
            .as_ref()
            .map_or_else(|| env!("MONARCH_TARGET").to_owned(), |r| r.target.clone()),
        host_os: std::env::consts::OS.to_owned(),
        mode: if opts.formal {
            RunMode::Formal
        } else {
            RunMode::Development
        },
        config_id: opts.config_id.clone(),
        environment: opts.environment.clone(),
        started_utc: clock::utc_now(),
        registered_tests: all.len() as u64,
        executable,
        inputs,
        operator: ident::operator(opts.operator.as_deref()),
        revision,
        github: ident::github(),
        execution,
        coverage_profiles: coverage.as_ref().map(|d| CoverageDirectory {
            directory: d
                .path()
                .to_str()
                .expect("checked UTF-8 (TOR-MON-300)")
                .to_owned(),
        }),
        invocation: target
            .as_ref()
            .and_then(|(t, _)| t.evidence.as_ref())
            .map(|(_, id)| id.clone()),
        // TOR-MON-311: no test is executed more than once in a run.
        retries: Some(0),
        trace_versions,
    };
    if let Err(code) = write(&Record::Header(header.clone())) {
        let _ = std::fs::remove_dir_all(&scratch);
        return code;
    }
    let mut kept: std::collections::HashMap<&str, TestRecord> = std::collections::HashMap::new();

    let mut counts = StatusCounts::default();
    let mut profile_counts = ProfileCounts::default();
    let mut executed: Vec<(&TestDef, Status)> = Vec::new();
    let mut unexplained = 0u64;
    let jobs = opts.jobs.unwrap_or(1);
    let timeout_of = |test: &TestDef| {
        test.timeout_ms
            .or(opts.default_timeout_ms)
            .unwrap_or(DEFAULT_TIMEOUT_MS)
    };
    // Taking the next test, starting its process, and stopping the run share
    // one lock, so processes start in execution order (TOR-MON-041) and no
    // test starts once a failure has stopped the run (TOR-MON-048, 109, 276).
    let admission = Mutex::new(Admission {
        next: 0,
        stopped: false,
    });
    let stop = || lock(&admission).stopped = true;
    let mut abort: Option<i32> = None;
    let mut environment_failed = false;
    // TOR-MON-190, 191: up to `jobs` workers take tests in execution order;
    // TOR-MON-072: records are written in that order as soon as possible.
    std::thread::scope(|scope| {
        let (tx, rx) = mpsc::channel::<(usize, Result<Execution, String>)>();
        for _ in 0..jobs.min(selected.len()) {
            let tx = tx.clone();
            let (admission, stop, selected, scratch, timeout_of, target, ready, coverage) = (
                &admission,
                &stop,
                &selected,
                &scratch,
                &timeout_of,
                &target,
                &ready,
                &coverage,
            );
            scope.spawn(move || {
                loop {
                    let (n, test, launched) = {
                        let mut a = lock(admission);
                        if a.stopped {
                            break;
                        }
                        let Some(&test) = selected.get(a.next) else {
                            break;
                        };
                        let n = a.next;
                        a.next += 1;
                        let launched = match target {
                            Some((t, _)) => target::launch(t, n as u64 + 1).map(Launched::Target),
                            // TOR-MON-292: the test's directory exists
                            // before its process starts; failing to make it
                            // is failing to start the test (TOR-MON-048).
                            None => coverage
                                .as_ref()
                                .map(|root| {
                                    root.create_test_dir(test.id).map_err(|e| {
                                        format!("cannot create its coverage directory: {e}")
                                    })
                                })
                                .transpose()
                                .and_then(|test_dir| {
                                    let profile = test_dir
                                        .as_ref()
                                        .map(|(dir, _)| profiles::profile_file(dir));
                                    exec::launch(
                                        test,
                                        &scratch.join(format!("{n}.json")),
                                        profile.as_deref(),
                                    )
                                    .map(|l| Launched::Host(l, test_dir.map(|(_, made)| made)))
                                    .map_err(|e| e.to_string())
                                }),
                        };
                        if launched.is_err() {
                            a.stopped = true;
                        }
                        (n, test, launched)
                    };
                    let result = match (launched, target, ready) {
                        (Err(e), Some(_), _) => Err(format!(
                            "{e}; test {} did not start; no further test is started (TOR-MON-276)",
                            test.id
                        )),
                        (Err(e), None, _) => Err(format!(
                            "cannot start test {}: {e}; no further test is started (TOR-MON-048)",
                            test.id
                        )),
                        (Ok(Launched::Target(session)), Some((t, _)), Some(r)) => {
                            target::execute(t, session, test, timeout_of(test), r, n as u64 + 1)
                                .map_err(|e| {
                                    format!("{e}; no further test is started (TOR-MON-276)")
                                })
                        }
                        (Ok(Launched::Host(l, made)), None, _) => {
                            exec::execute(l, test, timeout_of(test))
                                .map(|mut e| {
                                    // TOR-MON-294: collected once the child has
                                    // ended, by the worker that ran it.
                                    if let (Some(dir), Some(made), Some((pid, exited))) =
                                        (coverage, made, e.child)
                                    {
                                        e.coverage_profile = Some(profiles::collect(
                                            dir,
                                            test.id,
                                            &made,
                                            pid,
                                            exited,
                                            e.fork_free,
                                        ));
                                    }
                                    e
                                })
                                .map_err(|e| {
                                    format!(
                                        "test {}: {e}; no further test is started (TOR-MON-048)",
                                        test.id
                                    )
                                })
                        }
                        _ => unreachable!("a target run launches runner sessions only"),
                    };
                    if result.is_err() {
                        stop();
                    }
                    if tx.send((n, result)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        // Every test that started is recorded in execution order, also after
        // an environment failure; a test that did not start has no record.
        let mut pending: BTreeMap<usize, Result<Execution, String>> = BTreeMap::new();
        let mut written = 0usize;
        'receive: for (n, result) in rx {
            pending.insert(n, result);
            while let Some(result) = pending.remove(&written) {
                let test = selected[written];
                written += 1;
                let execution = match result {
                    Ok(e) => e,
                    Err(e) => {
                        eprintln!("monarch: error: {e}");
                        environment_failed = true;
                        continue;
                    }
                };
                console(test, &execution);
                if let Some(p) = &execution.coverage_profile {
                    profile_counts.add(p.state);
                }
                let status = execution.status;
                counts.add(status);
                executed.push((test, status));
                let disposition = if status == Status::Pass {
                    None
                } else {
                    dispositions.get(test.id).cloned()
                };
                if status != Status::Pass && disposition.is_none() {
                    unexplained += 1;
                }
                let mut test_record = record_of(test, timeout_of(test), execution, disposition);
                test_record.ordinal = opts.evidence.as_ref().map(|_| written as u64);
                if junit_file.is_some() {
                    kept.insert(test.id, test_record.clone());
                }
                if let Err(code) = write(&Record::Test(test_record)) {
                    // TOR-MON-109: after a failed write, no further test starts.
                    stop();
                    abort = Some(code);
                    break 'receive;
                }
            }
        }
    });
    if abort.is_none() && environment_failed {
        abort = Some(ENVIRONMENT_FAILURE);
    }
    if let Some(code) = abort {
        let _ = std::fs::remove_dir_all(&scratch);
        return code;
    }
    let _ = std::fs::remove_dir_all(&scratch);

    let mut trailer = Vec::new();
    if let Some(ids) = &requirements {
        for (requirement, tests, counts) in listing(ids, &executed, |t| t.requirements) {
            trailer.push(Record::Coverage(CoverageRecord {
                requirement,
                tests,
                counts,
            }));
        }
    }
    let test_case_listing = test_cases
        .as_ref()
        .map(|ids| listing(ids, &executed, |t| t.test_cases));
    if let Some(rows) = &test_case_listing {
        for (test_case, tests, counts) in rows.clone() {
            trailer.push(Record::TestCase(TestCaseRecord {
                test_case,
                tests,
                counts,
            }));
        }
    }
    if let Some(ids) = &couplings {
        for (coupling, tests, counts) in listing(ids, &executed, |t| t.coupling) {
            trailer.push(Record::Coupling(CouplingRecord {
                coupling,
                tests,
                counts,
            }));
        }
    }
    let ran: HashSet<&str> = executed.iter().map(|(t, _)| t.id).collect();
    let failed: HashSet<&str> = executed
        .iter()
        .filter(|(_, s)| *s != Status::Pass)
        .map(|(t, _)| t.id)
        .collect();
    let not_executed: Vec<String> = all
        .iter()
        .filter(|t| !ran.contains(t.id))
        .map(|t| t.id.to_owned())
        .collect();
    let unused_dispositions: Vec<String> = all
        .iter()
        .filter(|t| dispositions.contains_key(t.id) && !failed.contains(t.id))
        .map(|t| t.id.to_owned())
        .collect();
    let all_passed = !executed.is_empty() && counts.pass == executed.len() as u64;
    let summary = SummaryRecord {
        executed: executed.len() as u64,
        counts,
        complete: not_executed.is_empty(),
        not_executed,
        unexplained,
        unused_dispositions,
        verdict: if all_passed {
            Verdict::Pass
        } else {
            Verdict::Fail
        },
        finished_utc: clock::utc_now(),
        coverage_profiles: coverage.as_ref().map(|_| profile_counts),
    };
    trailer.push(Record::Summary(summary.clone()));
    for record in &trailer {
        if let Err(code) = write(record) {
            return code;
        }
    }

    // TOR-MON-170: the JUnit view, written after the results file is complete.
    if let Some((path, mut file)) = junit_file {
        let results_sha256 = results.as_ref().map(|(_, out)| out.sha256());
        let xml = junit::render(
            &header,
            &summary,
            &all,
            &kept,
            test_case_listing.as_deref(),
            results_sha256.as_deref(),
        );
        if let Err(e) = file.write_all(xml.as_bytes()).and_then(|()| file.flush()) {
            eprintln!(
                "monarch: error: cannot write JUnit file {}: {e} (TOR-MON-109)",
                path.display()
            );
            return RESULTS_WRITE_FAILURE;
        }
    }

    // The evidence manifest, written after the results file is complete.
    if let (Some((dir, invocation)), Some(mut file)) = (
        target.as_ref().and_then(|(t, _)| t.evidence.as_ref()),
        evidence_file,
    ) {
        let results_sha256 = results.as_ref().map(|(_, out)| out.sha256());
        let tests: Vec<&str> = executed.iter().map(|(t, _)| t.id).collect();
        if let Err(e) = crate::evidence::write(
            dir,
            &mut file,
            invocation,
            results_sha256.as_deref(),
            &tests,
        ) {
            eprintln!(
                "monarch: error: cannot write the evidence manifest in {}: {e}",
                dir.display()
            );
            return RESULTS_WRITE_FAILURE;
        }
    }

    println!(
        "monarch: {} executed: {} pass, {} fail, {} panic, {} timeout, {} crash; {} unexplained",
        executed.len(),
        counts.pass,
        counts.fail,
        counts.panic,
        counts.timeout,
        counts.crash,
        unexplained
    );
    if all_passed { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// rollback removes the file this run created, and keeps a
    /// file another writer put in its place, reporting it.
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    #[test]
    fn rollback_keeps_a_replaced_output() {
        let dir = crate::private::dir("monarch-rollback-test").unwrap();
        let own = dir.join("results.jsonl");
        let (f, created) = open_output(&own).unwrap();
        assert_eq!(created.as_deref(), Some(own.as_path()));
        let opened = vec![(own.clone(), f, created)];
        assert!(remove_created(&opened).is_empty());
        assert!(!own.exists(), "the file this run created is removed");

        let path = dir.join("junit.xml");
        let (f, created) = open_output(&path).unwrap();
        let other = dir.join("other");
        std::fs::write(&other, b"another writer's").unwrap();
        std::fs::rename(&other, &path).unwrap();
        let failures = remove_created(&[(path.clone(), f, created)]);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(
            failures[0].contains("no longer the file this run created"),
            "{failures:?}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"another writer's");
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(
            left,
            [std::ffi::OsString::from("junit.xml")],
            "nothing set aside is left"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TOR-MON-304: the exclusive rename never replaces what is at its
    /// destination.
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    #[test]
    fn rename_never_replaces() {
        let dir = crate::private::dir("monarch-putback-test").unwrap();
        let fd = std::os::fd::OwnedFd::from(File::open(&dir).unwrap());
        std::fs::write(dir.join("a"), b"a").unwrap();
        std::fs::write(dir.join("b"), b"b").unwrap();
        let name = |n: &str| std::ffi::OsString::from(n);
        let e = rollback::rename_exclusive(&fd, &name("a"), &fd, &name("b")).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists, "{e}");
        assert_eq!(std::fs::read(dir.join("b")).unwrap(), b"b");
        rollback::rename_exclusive(&fd, &name("a"), &fd, &name("c")).unwrap();
        assert!(!dir.join("a").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TOR-MON-304: an entry found, once moved into Monarch's
    /// own directory, not to be this run's file is put back, reported, and
    /// nothing of the rollback is left.
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    #[test]
    fn a_taken_entry_not_ours_is_put_back() {
        let dir = crate::private::dir("monarch-taken-test").unwrap();
        let path = dir.join("results.jsonl");
        std::fs::write(&path, b"another writer's").unwrap();
        let ours = dir.join("ours");
        let file = File::create(&ours).unwrap();
        std::fs::remove_file(&ours).unwrap();
        let e = rollback::remove_taken(&path, &file).unwrap_err();
        assert!(e.contains("no longer the file this run created"), "{e}");
        assert_eq!(std::fs::read(&path).unwrap(), b"another writer's");
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, [std::ffi::OsString::from("results.jsonl")]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TOR-MON-304: a created output that is no longer at its
    /// path is reported when it still exists elsewhere, and not when it has
    /// no name left.
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    #[test]
    fn a_moved_output_is_reported() {
        let dir = crate::private::dir("monarch-moved-test").unwrap();
        let path = dir.join("results.jsonl");
        let (f, created) = open_output(&path).unwrap();
        std::fs::rename(&path, dir.join("elsewhere")).unwrap();
        let failures = remove_created(&[(path.clone(), f, created)]);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(
            failures[0].contains(&path.display().to_string())
                && failures[0].contains("current location is unknown"),
            "{failures:?}"
        );
        assert!(
            dir.join("elsewhere").exists(),
            "it is not looked for or removed"
        );

        let gone = dir.join("junit.xml");
        let (f, created) = open_output(&gone).unwrap();
        std::fs::remove_file(&gone).unwrap();
        assert!(remove_created(&[(gone, f, created)]).is_empty());

        let linked = dir.join("linked.xml");
        let (f, created) = open_output(&linked).unwrap();
        std::fs::hard_link(&linked, dir.join("second-name")).unwrap();
        let failures = remove_created(&[(linked, f, created)]);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(
            failures[0].contains("still exists elsewhere"),
            "{failures:?}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TOR-MON-304: when the file this run created was renamed
    /// and another put at its path, both are kept, and the report names the
    /// replacement left in place and the original's unknown location; so
    /// does the report when the replacement is found only once moved.
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    #[test]
    fn a_renamed_and_replaced_output_reports_both() {
        let dir = crate::private::dir("monarch-renamed-test").unwrap();
        let path = dir.join("results.jsonl");
        let (f, created) = open_output(&path).unwrap();
        std::fs::rename(&path, dir.join("moved")).unwrap();
        std::fs::write(&path, b"replacement").unwrap();
        let failures = remove_created(&[(path.clone(), f, created)]);
        assert_eq!(failures.len(), 1, "{failures:?}");
        let report = &failures[0];
        assert!(
            report.contains("is left in place: it is no longer the file this run created")
                && report.contains("still exists elsewhere; its current location is unknown"),
            "{report}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"replacement");
        assert!(dir.join("moved").is_file(), "the original is kept");

        // found only once moved into Monarch's directory
        let other = dir.join("junit.xml");
        std::fs::write(&other, b"another writer's").unwrap();
        let ours = dir.join("ours");
        let file = File::create(&ours).unwrap();
        let e = rollback::remove_taken(&other, &file).unwrap_err();
        assert!(
            e.contains("no longer the file this run created")
                && e.contains("current location is unknown"),
            "{e}"
        );
        assert_eq!(std::fs::read(&other).unwrap(), b"another writer's");
        assert!(ours.is_file());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TOR-MON-304: an output with the longest name a
    /// directory entry can have is removed; the rollback's own names do not
    /// depend on it.
    #[cfg(any(target_os = "linux", target_vendor = "apple"))]
    #[test]
    fn a_long_named_output_is_removed() {
        let dir = crate::private::dir("monarch-long-test").unwrap();
        let path = dir.join(format!("{}.jsonl", "r".repeat(249)));
        assert_eq!(path.file_name().unwrap().len(), 255);
        let (f, created) = open_output(&path).unwrap();
        assert!(remove_created(&[(path.clone(), f, created)]).is_empty());
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            0,
            "nothing is left"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TOR-MON-258, 259 on opened files: what an output path names when it
    /// is opened decides, whatever it named when the paths were checked.
    #[test]
    fn opened_outputs_are_checked_by_identity() {
        let dir = crate::private::dir("monarch-alias-test").unwrap();
        let input = dir.join("requirements.txt");
        std::fs::write(&input, "R-1\n").unwrap();
        let link = dir.join("results.jsonl");
        std::fs::hard_link(&input, &link).unwrap();
        let other = dir.join("junit.xml");
        let open = |p: &Path| {
            File::options()
                .write(true)
                .create(true)
                .truncate(false)
                .open(p)
                .unwrap()
        };
        let (a, b, c) = (open(&link), open(&other), open(&other));
        let id = ident::file_id(&File::open(&input).unwrap()).unwrap();
        let inputs = vec![("the --requirements file".to_owned(), input.clone(), id)];

        let errors = opened_aliases(&[("--results", &link, &a)], &inputs);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("TOR-MON-259"), "{errors:?}");

        let errors = opened_aliases(
            &[("--results", &other, &b), ("--junit", &other, &c)],
            &inputs,
        );
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("TOR-MON-258"), "{errors:?}");

        assert!(opened_aliases(&[("--junit", &other, &b)], &inputs).is_empty());
        assert_eq!(
            std::fs::read_to_string(&input).unwrap(),
            "R-1\n",
            "nothing emptied"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TOR-MON-259: the manifest's entry carries the identity of the
    /// manifest as read, so a file put at its path afterwards is not taken
    /// for it.
    #[cfg(unix)]
    #[test]
    fn manifest_keeps_its_identity_as_read() {
        let dir = crate::private::dir("monarch-manifest-test").unwrap();
        let artifact = dir.join("artifact.bin");
        std::fs::write(&artifact, "a").unwrap();
        let manifest = dir.join("artifacts.txt");
        std::fs::write(&manifest, "artifact.bin\n").unwrap();
        let opts = Options {
            artifacts: Some(manifest.clone()),
            ..Options::default()
        };
        let read = ident::path_id(&manifest).unwrap();
        let (inputs, errors) = protected(&opts, None);
        assert!(errors.is_empty(), "{errors:?}");
        std::fs::rename(&manifest, dir.join("moved.txt")).unwrap();
        std::fs::write(&manifest, "another file\n").unwrap();
        let entry = inputs
            .iter()
            .find(|(what, _, _)| what == "the --artifacts file")
            .unwrap();
        assert_eq!(entry.2, Some(read), "the identity as read");
        assert_ne!(Some(ident::path_id(&manifest).unwrap()), entry.2);
        assert!(inputs.iter().any(|(_, p, _)| p.ends_with("artifact.bin")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// TOR-MON-049, 283: a private directory is new and owner-only.
    #[cfg(unix)]
    #[test]
    fn private_directories_are_new_and_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let a = crate::private::dir("monarch-private-test").unwrap();
        let b = crate::private::dir("monarch-private-test").unwrap();
        assert_ne!(a, b, "never the same directory");
        let mode = std::fs::metadata(&a).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        let file = a.join("image");
        crate::private::write_new(&file, b"x").unwrap();
        assert!(
            crate::private::write_new(&file, b"y").is_err(),
            "an existing file is not reused"
        );
        assert_eq!(std::fs::read(&file).unwrap(), b"x");
        for d in [a, b] {
            let _ =
                std::fs::set_permissions(d.join("image"), std::fs::Permissions::from_mode(0o600));
            std::fs::remove_dir_all(d).unwrap();
        }
    }
}
