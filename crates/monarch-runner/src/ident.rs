//! Run identification (TOR §16).

use std::collections::HashSet;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use crate::types::{
    Executable, GithubContext, Input, InputRole, Operator, OperatorSource, Revision,
};

/// What identifies a file through any path: its device and inode on Unix.
/// Elsewhere there is none, and outputs are compared with inputs by path only
/// (TOR-MON-259).
pub(crate) type FileId = Option<(u64, u64)>;

/// The identity of an open file. On Unix a file whose identity cannot be
/// read is an error, so that checks relying on it fail closed.
pub(crate) fn file_id(file: &std::fs::File) -> io::Result<FileId> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = file.metadata()?;
        Ok(Some((m.dev(), m.ino())))
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        Ok(None)
    }
}

/// The identity of the file a path names, without opening it, so a named
/// pipe or device is not waited on.
pub(crate) fn path_id(path: &Path) -> io::Result<FileId> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::metadata(path)?;
        Ok(Some((m.dev(), m.ino())))
    }
    #[cfg(not(unix))]
    {
        std::fs::metadata(path).map(|_| None)
    }
}

/// An input file read once: its bytes and the identity of the file read.
/// Parsing, the digest, and the output check all use this one read
/// (TOR-MON-161, 259).
pub(crate) struct Loaded {
    pub bytes: Vec<u8>,
    pub id: FileId,
}

pub(crate) fn load(path: &Path) -> io::Result<Loaded> {
    let mut file = std::fs::File::open(path)?;
    let id = file_id(&file)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(Loaded { bytes, id })
}

impl Loaded {
    pub(crate) fn text(&self) -> io::Result<&str> {
        std::str::from_utf8(&self.bytes).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "stream did not contain valid UTF-8",
            )
        })
    }
}

/// The identification of an input from the bytes already read.
pub(crate) fn input_loaded(role: InputRole, path: &Path, loaded: &Loaded) -> Input {
    let absolute = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    Input {
        role,
        path: absolute.display().to_string(),
        bytes: loaded.bytes.len() as u64,
        sha256: digest(&loaded.bytes),
    }
}

/// Size in bytes and lowercase hexadecimal SHA-256 digest of a file, and the
/// identity of the file read.
fn digest_read(path: &Path) -> io::Result<(u64, String, FileId)> {
    let mut file = std::fs::File::open(path)?;
    let id = file_id(&file)?;
    let (bytes, hex) = digest_stream(&mut file)?;
    Ok((bytes, hex, id))
}

/// Size in bytes and lowercase hexadecimal SHA-256 digest of what is read
/// from `file` to its end, read in pieces, so that a file of any size is
/// never held whole.
pub(crate) fn digest_stream(file: &mut std::fs::File) -> io::Result<(u64, String)> {
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut bytes = 0u64;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        hasher.update(&buf[..n]);
    }
    let hex = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok((bytes, hex))
}

pub(crate) fn executable() -> Result<Executable, String> {
    executable_read().map(|(e, _)| e)
}

/// As [`executable`], and the identity of the file read (TOR-MON-259).
pub(crate) fn executable_read() -> Result<(Executable, FileId), String> {
    let path = std::env::current_exe()
        .map_err(|e| format!("cannot locate the test executable: {e} (TOR-MON-160)"))?;
    let (_, sha256, id) = digest_read(&path).map_err(|e| {
        format!(
            "cannot read the test executable {}: {e} (TOR-MON-160)",
            path.display()
        )
    })?;
    Ok((
        Executable {
            path: path.display().to_string(),
            sha256,
        },
        id,
    ))
}

/// Lowercase hexadecimal SHA-256 digest of `bytes`.
pub(crate) fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// An input file's identification, and the identity of the file read.
pub(crate) fn input(role: InputRole, path: &Path) -> Result<(Input, FileId), String> {
    let (bytes, sha256, id) = digest_read(path).map_err(|e| {
        let cite = match role {
            InputRole::Artifact => "TOR-MON-163",
            _ => "TOR-MON-161",
        };
        format!(
            "cannot read {} for its digest: {e} ({cite})",
            path.display()
        )
    })?;
    let absolute = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    Ok((
        Input {
            role,
            path: absolute.display().to_string(),
            bytes,
            sha256,
        },
        id,
    ))
}

/// The files listed in an artifacts manifest (TOR-MON-162, 163), resolved and canonical.
/// Every path the artifacts manifest at `path` names, existing or not, with
/// its line number and text, and the identity of the manifest read.
#[allow(clippy::type_complexity)]
fn manifest_read(path: &Path) -> io::Result<(Vec<(usize, String, PathBuf)>, FileId)> {
    let mut file = std::fs::File::open(path)?;
    let id = file_id(&file)?;
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text); // TOR-MON-257
    let base = path.parent().unwrap_or(Path::new("."));
    let lines = text
        .lines()
        .enumerate()
        .map(|(i, line)| (i, line.trim()))
        .filter(|(_, entry)| !entry.is_empty() && !entry.starts_with('#'))
        .map(|(i, entry)| (i, entry.to_owned(), base.join(entry)))
        .collect();
    Ok((lines, id))
}

/// TOR-MON-259: every path the manifest names, also when other entries are
/// missing. A manifest that cannot be read or decoded is an error, since its
/// entries cannot be known.
pub(crate) fn manifest_paths(path: &Path) -> Result<(Vec<PathBuf>, FileId), String> {
    manifest_read(path)
        .map(|(lines, id)| (lines.into_iter().map(|(_, _, p)| p).collect(), id))
        .map_err(|e| {
            format!(
                "cannot read artifacts manifest {}: {e}; the outputs cannot be checked against its entries (TOR-MON-259)",
                path.display()
            )
        })
}

/// The artifacts the manifest lists, and the identity of the manifest read.
pub(crate) fn manifest(path: &Path) -> Result<(Vec<PathBuf>, FileId), Vec<String>> {
    let (lines, id) = manifest_read(path).map_err(|e| {
        vec![format!(
            "cannot read artifacts manifest {}: {e} (TOR-MON-163)",
            path.display()
        )]
    })?;
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    let mut errors = Vec::new();
    for (i, entry, resolved) in lines {
        let at = format!("{}:{}", path.display(), i + 1);
        match resolved.canonicalize() {
            Err(e) => errors.push(format!(
                "{at}: cannot read artifact `{entry}`: {e} (TOR-MON-163)"
            )),
            Ok(canonical) if !canonical.is_file() => errors.push(format!(
                "{at}: artifact `{entry}` is not a file (TOR-MON-163)"
            )),
            Ok(canonical) if !seen.insert(canonical.clone()) => errors.push(format!(
                "{at}: artifact `{entry}` is listed more than once (TOR-MON-163)"
            )),
            Ok(canonical) => files.push(canonical),
        }
    }
    if files.is_empty() && errors.is_empty() {
        errors.push(format!(
            "artifacts manifest {} lists no path (TOR-MON-163)",
            path.display()
        ));
    }
    if errors.is_empty() {
        Ok((files, id))
    } else {
        Err(errors)
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// TOR-MON-164.
pub(crate) fn operator(option: Option<&str>) -> Operator {
    if let Some(name) = option {
        return Operator {
            name: name.to_owned(),
            source: OperatorSource::Option,
        };
    }
    if let Some(name) = non_empty_env("GITHUB_ACTOR") {
        return Operator {
            name,
            source: OperatorSource::GithubActor,
        };
    }
    let name = ["USER", "LOGNAME", "USERNAME"]
        .iter()
        .find_map(|v| non_empty_env(v))
        .unwrap_or_else(|| "unknown".to_owned());
    Operator {
        name,
        source: OperatorSource::OsUser,
    }
}

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// TOR-MON-165.
pub(crate) fn revision() -> Revision {
    let commit = git(&["rev-parse", "--verify", "HEAD"]);
    let status = git(&["status", "--porcelain"]);
    match (commit, status) {
        (Some(commit), Some(status)) if !commit.is_empty() => Revision {
            available: true,
            commit: Some(commit),
            modified: Some(!status.is_empty()),
        },
        _ => Revision {
            available: false,
            commit: None,
            modified: None,
        },
    }
}

/// TOR-MON-305. This run's identifier: 32 hexadecimal digits that no other run of
/// Monarch has, on this computer or another. It is issued once, when the
/// run starts, from the time, the process and the operating system's
/// per-process random hashing keys.
pub(crate) fn invocation() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = Sha256::new();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    hasher.update(now.to_le_bytes());
    hasher.update(std::process::id().to_le_bytes());
    for _ in 0..4 {
        let mut keyed = std::collections::hash_map::RandomState::new().build_hasher();
        keyed.write_u128(now);
        hasher.update(keyed.finish().to_le_bytes());
    }
    hasher
        .finalize()
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// TOR-MON-166.
pub(crate) fn github() -> Option<GithubContext> {
    if std::env::var("GITHUB_ACTIONS").ok().as_deref() != Some("true") {
        return None;
    }
    let v = |name: &str| std::env::var(name).unwrap_or_default();
    Some(GithubContext {
        repository: v("GITHUB_REPOSITORY"),
        workflow: v("GITHUB_WORKFLOW"),
        run_id: v("GITHUB_RUN_ID"),
        run_attempt: v("GITHUB_RUN_ATTEMPT"),
        git_ref: v("GITHUB_REF"),
        sha: v("GITHUB_SHA"),
        actor: v("GITHUB_ACTOR"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_matches_known_vectors() {
        let dir = std::env::temp_dir().join(format!("monarch-digest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (content, expected) in [
            (
                "",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                "abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
        ] {
            let f = dir.join("v");
            std::fs::write(&f, content).unwrap();
            assert_eq!(
                digest_read(&f).map(|(n, hex, _)| (n, hex)).unwrap(),
                (content.len() as u64, expected.to_owned())
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
