//! Per-test coverage profiles (TOR §28).

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::ident;
use crate::types::{CoverageProfile, ProfileState};

/// The variable the LLVM profiling runtime reads (TOR-MON-293).
pub(crate) const PROFILE_ENV: &str = "LLVM_PROFILE_FILE";

/// The absolute path of the coverage directory: `value` when it is
/// absolute, otherwise `value` joined to the working directory
/// (TOR-MON-290). It is refused when it contains `%`, which the profiling
/// runtime would expand.
pub(crate) fn absolute(value: &Path) -> Result<PathBuf, String> {
    let path = if value.is_absolute() {
        value.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| {
                format!(
                    "cannot determine the working directory to make --coverage-profiles {} absolute: {e} (TOR-MON-290)",
                    value.display()
                )
            })?
            .join(value)
    };
    let Some(text) = path.to_str() else {
        return Err(format!(
            "the absolute path of --coverage-profiles, {}, is not valid UTF-8 and cannot be recorded (TOR-MON-300)",
            path.display()
        ));
    };
    if text.contains('%') {
        return Err(format!(
            "the absolute path of --coverage-profiles, {text}, contains `%`, which LLVM_PROFILE_FILE would expand (TOR-MON-290)"
        ));
    }
    Ok(path)
}

/// Creates the coverage directory as a new directory, without creating its
/// parents (TOR-MON-288, 289).
pub(crate) fn create(dir: &Path) -> Result<Root, String> {
    std::fs::create_dir(dir).map_err(|e| {
        format!(
            "cannot create --coverage-profiles {} as a new directory: {e} (TOR-MON-289)",
            dir.display()
        )
    })?;
    Root::open(dir).map_err(|e| {
        let _ = std::fs::remove_dir(dir);
        format!(
            "cannot open --coverage-profiles {} once created: {e} (TOR-MON-289)",
            dir.display()
        )
    })
}

/// The coverage directory, held open from its creation: each
/// test's directory is made and read relative to it, so replacing the
/// directory, or a directory above it, after the run started redirects
/// nothing. On Unix a descriptor; elsewhere the path.
pub(crate) struct Root {
    path: PathBuf,
    #[cfg(unix)]
    fd: std::os::fd::OwnedFd,
}

impl Root {
    #[cfg(unix)]
    fn open(path: &Path) -> io::Result<Self> {
        Ok(Root {
            path: path.to_path_buf(),
            fd: unix::open_dir(None, path.as_os_str())?,
        })
    }

    #[cfg(not(unix))]
    fn open(path: &Path) -> io::Result<Self> {
        Ok(Root {
            path: path.to_path_buf(),
        })
    }

    /// The absolute path given, as recorded (TOR-MON-300).
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Removes the coverage directory again after a configuration error
    /// (TOR-MON-288): only when its path still names the directory Monarch
    /// created and it is empty, so nothing put there, or put in its place,
    /// is removed.
    pub(crate) fn discard(&self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let here = std::fs::symlink_metadata(&self.path);
            let ours = unix::identity(&self.fd);
            if let (Ok(here), Ok(ours)) = (here, ours)
                && here.is_dir()
                && (here.dev(), here.ino()) == ours
            {
                let _ = std::fs::remove_dir(&self.path);
            }
        }
        #[cfg(not(unix))]
        let _ = std::fs::remove_dir(&self.path);
    }

    /// Creates the directory of test `id` and returns its path, which the
    /// test's `LLVM_PROFILE_FILE` names (TOR-MON-292, 293), and the
    /// directory itself, held open until its profile is collected.
    pub(crate) fn create_test_dir(&self, id: &str) -> io::Result<(PathBuf, DirId)> {
        let name = test_dir_name(id);
        #[cfg(unix)]
        let made = {
            unix::make_dir_at(&self.fd, &name)?;
            DirId(unix::open_dir(Some(&self.fd), std::ffi::OsStr::new(&name))?)
        };
        #[cfg(not(unix))]
        let made = {
            std::fs::create_dir(self.path.join(&name))?;
            DirId(())
        };
        Ok((self.path.join(name), made))
    }
}

/// A test's directory as Monarch created it. On Unix it is held open from
/// its creation, before the child starts, until its profile is collected:
/// while it is open its device and inode cannot be given to another file,
/// so a directory put in its place, even after this one is removed, never
/// has its identity. It is opened with `O_CLOEXEC`, so no
/// child inherits it.
pub(crate) struct DirId(#[cfg(unix)] std::os::fd::OwnedFd, #[cfg(not(unix))] ());

/// The name of a test's directory: the SHA-256 of its identity (TOR-MON-292).
pub(crate) fn test_dir_name(id: &str) -> String {
    ident::digest(id.as_bytes())
}

/// The value of `LLVM_PROFILE_FILE` for a test whose directory is `test_dir`
/// (TOR-MON-293).
pub(crate) fn profile_file(test_dir: &Path) -> PathBuf {
    test_dir.join("%p.profraw")
}

/// Collects the profile of the child process `pid` of test `id` after it
/// ended (TOR-MON-294 to 298).
pub(crate) fn collect(
    root: &Root,
    id: &str,
    made: &DirId,
    pid: u32,
    exited: bool,
    fork_free: bool,
) -> CoverageProfile {
    let name = test_dir_name(id);
    let own = format!("{pid}.profraw");
    let test_dir = root.path.join(&name);
    let mut profile = CoverageProfile {
        file: format!("{name}/{own}"),
        state: ProfileState::Absent,
        exited,
        other_files: 0,
        fork_free,
        bytes: None,
        sha256: None,
        reason: None,
    };
    // The test's directory is opened again, from the coverage directory and
    // without following a link put in its place, so that one the test made
    // unlistable stays unlistable (TOR-MON-298), and is taken only when it
    // is the directory Monarch created and has held open since; the profile
    // is read and the entries
    // counted through that handle, so nothing swapped in at the name is read
    //. One that is not that directory is treated as one
    // that cannot be listed (TOR-MON-298).
    let handle = match TestDir::open(root, &name) {
        Ok(h) if h.is(made) => h,
        Ok(_) => {
            unlisted(
                &mut profile,
                &test_dir,
                "it is not the directory Monarch created but another put in its place".to_owned(),
            );
            return profile;
        }
        Err((e, found)) => {
            let why = match found {
                Some(kind) => format!("it is not a directory but {kind}"),
                None => format!("it cannot be listed: {e}"),
            };
            unlisted(&mut profile, &test_dir, why);
            return profile;
        }
    };
    match read(&handle, &own) {
        Ok(None) => {}
        Ok(Some((bytes, sha256))) => {
            profile.state = ProfileState::Collected;
            profile.bytes = Some(bytes);
            profile.sha256 = Some(sha256);
        }
        Err(reason) => {
            profile.state = ProfileState::Unreadable;
            profile.reason = Some(reason);
        }
    }
    match handle.names() {
        Ok(names) => {
            profile.other_files = names.iter().filter(|n| *n != own.as_str()).count() as u64;
        }
        // An entry that could not be read leaves the count unknown.
        Err(e) => unlisted(&mut profile, &test_dir, format!("it cannot be listed: {e}")),
    }
    profile
}

/// TOR-MON-298: the test's directory could not be listed, or is not the
/// directory Monarch created.
fn unlisted(profile: &mut CoverageProfile, test_dir: &Path, why: String) {
    // The count is not known, so the profile is not taken either.
    profile.state = ProfileState::Unreadable;
    profile.other_files = 0;
    profile.bytes = None;
    profile.sha256 = None;
    profile.reason = Some(format!(
        "the test's directory {}: {why}",
        test_dir.display()
    ));
}

/// The size and digest of the regular file `name` in the test's directory,
/// read to its end without following a symbolic link; `None` when nothing
/// is there.
fn read(dir: &TestDir, name: &str) -> Result<Option<(u64, String)>, String> {
    let mut file = match dir.file(name) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) if is_link_refused(&e) => {
            return Err(format!(
                "it is not a regular file but {}",
                "a symbolic link, which Monarch does not follow"
            ));
        }
        Err(e) => return Err(format!("it cannot be opened: {e}")),
    };
    // What was opened is what is read: its kind is that of the open file.
    let opened = file
        .metadata()
        .map_err(|e| format!("it cannot be examined once opened: {e}"))?;
    if !opened.is_file() {
        return Err(format!(
            "it is not a regular file but {}",
            kind(&opened.file_type())
        ));
    }
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut bytes = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("reading it failed after {bytes} bytes: {e}"))?;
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
    Ok(Some((bytes, hex)))
}

/// An open failed because the final component is a symbolic link.
fn is_link_refused(e: &io::Error) -> bool {
    #[cfg(unix)]
    return e.raw_os_error() == Some(libc::ELOOP);
    #[cfg(not(unix))]
    return {
        let _ = e;
        false
    };
}

/// A test's directory, opened once, relative to the coverage directory and
/// without following a symbolic link; the profile is opened and the entries
/// listed through it. Off Unix, its path.
#[cfg(unix)]
struct TestDir(std::os::fd::OwnedFd);

#[cfg(unix)]
impl TestDir {
    /// The directory `name` in `root`, or the error and, when something
    /// other than a directory is there, what it is.
    fn open(root: &Root, name: &str) -> Result<Self, (io::Error, Option<&'static str>)> {
        unix::open_dir(Some(&root.fd), std::ffi::OsStr::new(name))
            .map(TestDir)
            .map_err(|e| {
                (
                    e,
                    unix::kind_at(&root.fd, name).filter(|k| *k != "a directory"),
                )
            })
    }

    /// Whether this is the directory Monarch created and holds open.
    fn is(&self, made: &DirId) -> bool {
        match (unix::identity(&self.0), unix::identity(&made.0)) {
            (Ok(here), Ok(ours)) => here == ours,
            _ => false,
        }
    }

    /// Opens `name` in the directory for reading, not following a symbolic
    /// link, and not waiting on a FIFO.
    fn file(&self, name: &str) -> io::Result<std::fs::File> {
        unix::open_file_at(&self.0, name)
    }

    /// The names of the directory's entries, other than `.` and `..`.
    fn names(&self) -> io::Result<Vec<std::ffi::OsString>> {
        unix::names(&self.0)
    }
}

#[cfg(unix)]
mod unix {
    use std::ffi::{CStr, CString, OsStr, OsString};
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;

    fn c(name: &OsStr) -> io::Result<CString> {
        Ok(CString::new(name.as_bytes())?)
    }

    fn owned(fd: libc::c_int) -> io::Result<OwnedFd> {
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: fd is a descriptor just opened and owned by nothing else.
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }

    /// Opens the directory `name`, relative to `at` when given, without
    /// following a symbolic link in its last component.
    pub fn open_dir(at: Option<&OwnedFd>, name: &OsStr) -> io::Result<OwnedFd> {
        let name = c(name)?;
        let flags = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
        let dir = at.map_or(libc::AT_FDCWD, |d| d.as_raw_fd());
        // SAFETY: a valid directory descriptor (or AT_FDCWD) and C string.
        owned(unsafe { libc::openat(dir, name.as_ptr(), flags) })
    }

    fn stat_id(st: &libc::stat) -> (u64, u64) {
        #[allow(clippy::unnecessary_cast)]
        (st.st_dev as u64, st.st_ino as u64)
    }

    /// The device and inode of the open file.
    pub fn identity(fd: &OwnedFd) -> io::Result<(u64, u64)> {
        // SAFETY: a zeroed stat is valid for fstat to fill.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: a valid descriptor and stat buffer.
        if unsafe { libc::fstat(fd.as_raw_fd(), &mut st) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(stat_id(&st))
    }

    pub fn make_dir_at(at: &OwnedFd, name: &str) -> io::Result<()> {
        let name = c(OsStr::new(name))?;
        // SAFETY: a valid directory descriptor and C string.
        if unsafe { libc::mkdirat(at.as_raw_fd(), name.as_ptr(), 0o777) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn open_file_at(at: &OwnedFd, name: &str) -> io::Result<std::fs::File> {
        let name = c(OsStr::new(name))?;
        let flags = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC;
        // SAFETY: a valid directory descriptor and C string.
        owned(unsafe { libc::openat(at.as_raw_fd(), name.as_ptr(), flags) })
            .map(std::fs::File::from)
    }

    /// What `name` in `at` is, not following a symbolic link; `None` when
    /// it cannot be examined.
    pub fn kind_at(at: &OwnedFd, name: &str) -> Option<&'static str> {
        let name = c(OsStr::new(name)).ok()?;
        // SAFETY: a zeroed stat is valid for fstatat to fill.
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: a valid descriptor, C string and stat buffer.
        if unsafe {
            libc::fstatat(
                at.as_raw_fd(),
                name.as_ptr(),
                &mut st,
                libc::AT_SYMLINK_NOFOLLOW,
            )
        } < 0
        {
            return None;
        }
        Some(match st.st_mode & libc::S_IFMT {
            libc::S_IFDIR => "a directory",
            libc::S_IFLNK => "a symbolic link, which Monarch does not follow",
            libc::S_IFREG => "a regular file",
            _ => "a special file",
        })
    }

    pub fn names(dir: &OwnedFd) -> io::Result<Vec<OsString>> {
        // SAFETY: duplicating a valid descriptor; fdopendir takes the copy,
        // and closedir closes it.
        let fd = unsafe { libc::dup(dir.as_raw_fd()) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let stream = unsafe { libc::fdopendir(fd) };
        if stream.is_null() {
            let e = io::Error::last_os_error();
            unsafe { libc::close(fd) };
            return Err(e);
        }
        let mut names = Vec::new();
        let result = loop {
            set_errno(0);
            // SAFETY: an open directory stream, used by this thread only.
            let entry = unsafe { libc::readdir(stream) };
            if entry.is_null() {
                let e = io::Error::last_os_error();
                break if e.raw_os_error() == Some(0) {
                    Ok(())
                } else {
                    Err(e)
                };
            }
            // SAFETY: d_name is a NUL-terminated name in the entry readdir gave.
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) }.to_bytes();
            if name != b"." && name != b".." {
                names.push(OsStr::from_bytes(name).to_owned());
            }
        };
        // SAFETY: closes the stream and the duplicated descriptor.
        unsafe { libc::closedir(stream) };
        result.map(|()| names)
    }

    fn set_errno(value: i32) {
        // SAFETY: the calling thread's errno.
        #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
        unsafe {
            *libc::__error() = value;
        }
        #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "freebsd")))]
        unsafe {
            *libc::__errno_location() = value;
        }
    }
}

#[cfg(not(unix))]
struct TestDir(PathBuf);

#[cfg(not(unix))]
impl TestDir {
    fn open(root: &Root, name: &str) -> Result<Self, (io::Error, Option<&'static str>)> {
        let path = root.path.join(name);
        match std::fs::symlink_metadata(&path) {
            Ok(m) if m.is_dir() => Ok(TestDir(path)),
            Ok(m) => Err((
                io::Error::other("not a directory"),
                Some(kind(&m.file_type())),
            )),
            Err(e) => Err((e, None)),
        }
    }

    fn is(&self, _: &DirId) -> bool {
        true
    }

    fn file(&self, name: &str) -> io::Result<std::fs::File> {
        std::fs::File::open(self.0.join(name))
    }

    fn names(&self) -> io::Result<Vec<std::ffi::OsString>> {
        std::fs::read_dir(&self.0)?
            .map(|e| e.map(|e| e.file_name()))
            .collect()
    }
}

fn kind(t: &std::fs::FileType) -> &'static str {
    if t.is_dir() {
        "a directory"
    } else if t.is_symlink() {
        "a symbolic link, which Monarch does not follow"
    } else if t.is_file() {
        "a regular file"
    } else {
        "a special file"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new coverage directory, held open as a run holds it.
    fn scratch(name: &str) -> (PathBuf, Root) {
        let d =
            std::env::temp_dir().join(format!("monarch-profiles-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let root = create(&d).unwrap();
        (d, root)
    }

    #[test]
    fn states() {
        let (dir, root) = scratch("states");
        let (td, made) = root.create_test_dir("m::t").unwrap();
        assert_eq!(td.file_name().unwrap().len(), 64);
        let p = collect(&root, "m::t", &made, 7, true, false);
        assert_eq!((p.state, p.other_files), (ProfileState::Absent, 0));
        std::fs::write(td.join("7.profraw"), b"abc").unwrap();
        std::fs::write(td.join("8.profraw"), b"other").unwrap();
        let p = collect(&root, "m::t", &made, 7, true, false);
        assert_eq!(p.state, ProfileState::Collected);
        assert_eq!(p.bytes, Some(3));
        assert_eq!(p.sha256.as_deref(), Some(ident::digest(b"abc").as_str()));
        assert_eq!(p.other_files, 1);
        assert_eq!(p.file, format!("{}/7.profraw", test_dir_name("m::t")));
        std::fs::create_dir(td.join("9.profraw")).unwrap();
        let p = collect(&root, "m::t", &made, 9, false, false);
        assert_eq!(p.state, ProfileState::Unreadable);
        assert!(p.reason.unwrap().contains("a directory"));
        assert!(p.bytes.is_none() && !p.exited);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_not_followed() {
        let (dir, root) = scratch("link");
        let (td, made) = root.create_test_dir("m::t").unwrap();
        std::fs::write(dir.join("elsewhere"), b"x").unwrap();
        std::os::unix::fs::symlink(dir.join("elsewhere"), td.join("5.profraw")).unwrap();
        let p = collect(&root, "m::t", &made, 5, true, false);
        assert_eq!(p.state, ProfileState::Unreadable);
        assert!(p.reason.unwrap().contains("symbolic link"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn percent_is_refused() {
        assert!(
            absolute(Path::new("/w/a%pb"))
                .unwrap_err()
                .contains("TOR-MON-290")
        );
        assert!(absolute(Path::new("/w/plain")).is_ok());
        assert!(absolute(Path::new("rel")).unwrap().is_absolute());
    }
}
