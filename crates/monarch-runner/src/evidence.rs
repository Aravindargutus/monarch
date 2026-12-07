//! The evidence manifest of a run on a target with `--evidence`
//! (TOR-MON-308).
//!
//! The runner command records what it observes of each start of the target
//! (a trace, say) in the evidence directory, under names it makes from
//! `{invocation}` and `{ordinal}`. Whatever else the observation rests on
//! (a trace plan) is put there before the run. After the run Monarch writes
//! `monarch-evidence.json` there:
//!
//! - `schema`: `monarch-evidence/1`;
//! - `invocation`: this run's identifier, as in the results header;
//! - `results_sha256`: the digest of the results file, when one was written;
//! - `tests`: each executed test's ordinal and identity, in order;
//! - `files`: every other regular file in the directory, by name, with its
//!   SHA-256 digest and length;
//! - `seal`: the SHA-256 digest of the manifest with `seal` empty.
//!
//! Monarch does not interpret the files: it states which bytes were there
//! when the run ended, bound to the run and to its results. Every other
//! entry is to be a regular file; any other kind makes writing the manifest
//! fail (TOR-MON-308, 109).

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

pub const NAME: &str = "monarch-evidence.json";

#[derive(Serialize)]
struct Manifest<'a> {
    schema: &'a str,
    invocation: &'a str,
    results_sha256: Option<&'a str>,
    tests: Vec<Test<'a>>,
    files: Vec<File>,
    seal: String,
}

#[derive(Serialize)]
struct Test<'a> {
    ordinal: u64,
    id: &'a str,
}

#[derive(Serialize)]
struct File {
    name: String,
    sha256: String,
    bytes: u64,
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The length and SHA-256 digest of the regular file at `path`, read in
/// pieces (TOR-MON-308). The file is opened without following a link and
/// without waiting, then checked to be a regular file, so that a named pipe
/// or device put in its place is reported, not waited on. An error starts
/// with what follows the file's name in a message.
fn digest(path: &Path) -> Result<(u64, String), String> {
    let mut options = std::fs::File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let mut file = options.open(path).map_err(|e| format!(": {e}"))?;
    let meta = file.metadata().map_err(|e| format!(": {e}"))?;
    if !meta.is_file() {
        return Err(" is not a regular file".to_owned());
    }
    crate::ident::digest_stream(&mut file).map_err(|e| format!(": {e}"))
}

/// Writes the manifest into `file`, the manifest output opened (and
/// emptied) with the other outputs before the run (TOR-MON-308).
pub(crate) fn write(
    dir: &Path,
    file: &mut std::fs::File,
    invocation: &str,
    results_sha256: Option<&str>,
    tests: &[&str],
) -> Result<(), String> {
    let mut files = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|n| format!("the file name {n:?} is not UTF-8"))?;
        let kind = entry.file_type().map_err(|e| format!("{name}: {e}"))?;
        if name == NAME {
            continue;
        }
        if !kind.is_file() {
            return Err(format!("{name} is not a regular file"));
        }
        let (bytes, sha256) = digest(&entry.path()).map_err(|e| format!("{name}{e}"))?;
        files.push(File {
            name,
            sha256,
            bytes,
        });
    }
    files.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    let mut manifest = Manifest {
        schema: "monarch-evidence/1",
        invocation,
        results_sha256,
        tests: tests
            .iter()
            .enumerate()
            .map(|(n, id)| Test {
                ordinal: n as u64 + 1,
                id,
            })
            .collect(),
        files,
        seal: String::new(),
    };
    let unsealed = serde_json::to_vec(&manifest).map_err(|e| e.to_string())?;
    manifest.seal = hex(&unsealed);
    let text = serde_json::to_vec(&manifest).map_err(|e| e.to_string())?;
    publish(dir, file, &text, || {})
}

/// TOR-MON-310: publishes `text` as the manifest through `file`, the file
/// opened when the run started. Publication is complete when the text has
/// been written as the whole file and synced to storage, and the file at
/// the manifest's path is then still that file. The path is checked
/// twice: before writing, and after the write and sync. A file other than
/// the one opened at either check (replaced or removed during the run, or
/// while the manifest was being written) makes publication fail, and the
/// replacement is never written to. A replacement undone before both
/// checks is not seen, and does not change what is published. The file at
/// the path is identified without opening it, so a named pipe put there is
/// not waited on.
///
/// `during` runs after the text is written and synced and before the final
/// check: it does nothing in a run, and lets a verification case replace
/// the path at exactly that point. It is not part of Monarch's interface.
#[doc(hidden)]
pub fn publish(
    dir: &Path,
    file: &mut std::fs::File,
    text: &[u8],
    during: impl FnOnce(),
) -> Result<(), String> {
    let opened = crate::ident::file_id(file).map_err(|e| e.to_string())?;
    let still_there = || -> Result<(), String> {
        let current = crate::ident::path_id(&dir.join(NAME)).map_err(|e| format!("{NAME}: {e}"))?;
        if opened.is_none() || opened != current {
            return Err(format!(
                "{NAME} is no longer the file opened when the run started; the manifest was not published"
            ));
        }
        Ok(())
    };
    // Before writing: a replacement during the run.
    still_there()?;
    use std::io::{Seek, Write};
    file.set_len(0)
        .and_then(|()| file.rewind())
        .and_then(|()| file.write_all(text))
        .and_then(|()| file.flush())
        .and_then(|()| file.sync_all())
        .map_err(|e| e.to_string())?;
    during();
    // After writing: a replacement while the manifest was being written.
    still_there()
}
