//! Tests for the per-test coverage profiles of TOR §28. The V&V suite runs
//! this binary as built and, for the cases that need profiles, built again
//! with `-C instrument-coverage`.
//!
//! Each test prints `pid=<its process identifier>` and
//! `profile_file=<its LLVM_PROFILE_FILE>`, so the suite can tell which file
//! is the test's own.

use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use monarch_test::prelude::*;

fn main() {
    // The reviewer's third probe: a handler registered before Monarch's
    // that ends the new process, normally, before any later child handler.
    #[cfg(unix)]
    if std::env::var_os("MONARCH_VV_EARLY_ATFORK").is_some() {
        // SAFETY: a plain `extern "C"` handler, as `pthread_atfork` requires.
        unsafe { libc::pthread_atfork(None, None, Some(early_in_new_process)) };
    }
    monarch_test::main()
}

#[cfg(unix)]
extern "C" fn early_in_new_process() {
    let code = prof::only_in_the_forked_process() as i32 - 7;
    std::process::exit(code);
}

/// Prints this process's identifier, its LLVM_PROFILE_FILE, and whether
/// the directory that names already exists as the test starts.
fn report() {
    // Deterministic output for repeat-run comparisons (TOR-MON-110).
    if std::env::var_os("MONARCH_VV_QUIET").is_some() {
        return;
    }
    let file = std::env::var("LLVM_PROFILE_FILE").unwrap_or_default();
    let dir_exists = std::path::Path::new(&file)
        .parent()
        .is_some_and(|d| d.is_dir());
    println!(
        "pid={} profile_file={file} dir_exists={dir_exists}",
        std::process::id()
    );
}

/// The path the profiling runtime writes this process's profile to, when
/// Monarch gave this test a directory of its own (a 64-character name);
/// otherwise the tests below change nothing.
fn own_profile() -> Option<PathBuf> {
    let file = PathBuf::from(
        std::env::var("LLVM_PROFILE_FILE")
            .ok()?
            .replace("%p", &std::process::id().to_string()),
    );
    let name = file.parent()?.file_name()?.to_str()?;
    (name.len() == 64 && name.bytes().all(|b| b.is_ascii_hexdigit())).then_some(file)
}

mod prof {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn a_pass() {
        report();
        check!(1 + 1 == 2);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn b_fail() {
        report();
        check!(1 + 1 == 3);
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn c_panics() {
        report();
        panic!("as intended");
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn d_aborts() {
        report();
        std::process::abort();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, timeout_ms = 300)]
    fn e_hangs() {
        report();
        loop {
            sleep(Duration::from_millis(10));
        }
    }

    /// Starts a process of its own that inherits LLVM_PROFILE_FILE and
    /// exits, writing its own profile in the test's directory.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn f_spawns() {
        report();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env_remove("MONARCH_CHILD_TEST")
            .env_remove("MONARCH_CHILD_REPORT")
            .arg("--version")
            .output()
            .unwrap()
            .status;
        check!(status.success());
    }

    /// Puts a directory where the runtime will write this process's profile.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn g_blocks_its_profile() {
        report();
        if let Some(path) = own_profile() {
            std::fs::create_dir(path).unwrap();
        }
        check!(true);
    }

    /// Puts a symbolic link where the runtime will write this process's
    /// profile, to the file `MONARCH_VV_LINK_TARGET` names.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn i_links_its_profile() {
        report();
        #[cfg(unix)]
        if let (Some(path), Ok(target)) = (own_profile(), std::env::var("MONARCH_VV_LINK_TARGET")) {
            std::os::unix::fs::symlink(target, path).unwrap();
        }
        check!(true);
    }

    /// Leaves its directory writable and searchable but not listable.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn j_hides_its_directory() {
        report();
        #[cfg(unix)]
        if let Some(dir) = own_profile().as_deref().and_then(|p| p.parent()) {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o300)).unwrap();
        }
        check!(true);
    }

    /// Puts a symbolic link to another directory in place of its own, where
    /// the profiling runtime then writes its profile.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn t_replaces_its_directory() {
        report();
        #[cfg(unix)]
        if let Some(dir) = own_profile().as_deref().and_then(|p| p.parent()) {
            let moved = dir.with_extension("moved");
            std::fs::rename(dir, &moved).unwrap();
            std::os::unix::fs::symlink(&moved, dir).unwrap();
        }
        check!(true);
    }

    /// Moves its directory aside and puts another real directory, with a
    /// profile under this process's name, in its place; the runtime then
    /// writes its profile there too.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn v_substitutes_its_directory() {
        report();
        // after u_replaces_the_coverage_directory in the same run, the
        // directory is in the coverage directory moved aside, not at the path
        if let Some(test_dir) = own_profile().as_deref().and_then(|p| p.parent())
            && test_dir.is_dir()
        {
            std::fs::rename(test_dir, test_dir.with_extension("moved")).unwrap();
            std::fs::create_dir(test_dir).unwrap();
            let own = format!("{}.profraw", std::process::id());
            std::fs::write(test_dir.join(own), b"not this test's").unwrap();
        }
        check!(true);
    }

    /// Removes its directory and makes a new one under the same name, with a
    /// profile under this process's name; the removed directory's inode is
    /// free for the new one to take, unless Monarch still holds it.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn w_recreates_its_directory() {
        report();
        if let Some(test_dir) = own_profile().as_deref().and_then(|p| p.parent())
            && test_dir.is_dir()
        {
            std::fs::remove_dir_all(test_dir).unwrap();
            std::fs::create_dir(test_dir).unwrap();
            let own = format!("{}.profraw", std::process::id());
            std::fs::write(test_dir.join(own), b"not this test's").unwrap();
        }
        check!(true);
    }

    /// Moves the whole coverage directory aside and puts a new one, with a
    /// directory of the same name, in its place; the profiling runtime then
    /// writes its profile into the new one.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn u_replaces_the_coverage_directory() {
        report();
        if let Some(test_dir) = own_profile().as_deref().and_then(|p| p.parent()) {
            let root = test_dir.parent().expect("in the coverage directory");
            let moved = root.with_extension("moved");
            std::fs::rename(root, &moved).unwrap();
            std::fs::create_dir_all(root.join(test_dir.file_name().unwrap())).unwrap();
        }
        check!(true);
    }

    /// Creates, in the coverage directory, the directory named by
    /// `MONARCH_VV_TAKE_DIR`, which a later test needs.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn k_takes_a_later_directory() {
        report();
        let file = own_profile();
        let coverage = file.as_deref().and_then(|f| f.parent()?.parent());
        if let (Some(coverage), Ok(name)) = (coverage, std::env::var("MONARCH_VV_TAKE_DIR")) {
            std::fs::create_dir(coverage.join(name)).unwrap();
        }
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn l_after() {
        report();
        check!(true);
    }

    /// Code only the forked process runs.
    #[inline(never)]
    pub fn only_in_the_forked_process() -> u32 {
        std::hint::black_box(7)
    }

    /// Creates a process by `fork`, which runs code of its own and exits
    /// normally, so the profiling runtime writes on its exit.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn m_forks() {
        report();
        #[cfg(unix)]
        check!(fork_and_join());
        #[cfg(not(unix))]
        check!(true);
    }

    /// Creates a process by `fork` that runs code of its own and exits.
    #[cfg(unix)]
    fn fork_and_join() -> bool {
        // SAFETY: the new process runs one function and exits.
        let pid = unsafe { libc::fork() };
        if pid == 0 {
            std::process::exit(only_in_the_forked_process() as i32 - 7);
        }
        let mut status = 0;
        // SAFETY: `pid` is this process's child.
        unsafe { libc::waitpid(pid, &mut status, 0) };
        pid > 0
    }

    /// Changes its working directory, then forks: the reviewer's first
    /// probe, run with a relative TMPDIR.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn p_forks_after_chdir() {
        report();
        #[cfg(unix)]
        {
            std::env::set_current_dir("/").unwrap();
            check!(fork_and_join());
        }
        #[cfg(not(unix))]
        check!(true);
    }

    /// Uses every file descriptor it may have, then forks: the reviewer's
    /// second probe.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn q_forks_without_descriptors() {
        report();
        #[cfg(unix)]
        {
            let mut held = Vec::new();
            loop {
                match std::fs::File::open("/dev/null") {
                    Ok(f) => held.push(f),
                    Err(_) => break,
                }
                if held.len() > 1_000_000 {
                    break;
                }
            }
            let forked = fork_and_join();
            let exhausted = std::fs::File::open("/dev/null").is_err();
            drop(held);
            check!(forked);
            check!(exhausted);
        }
        #[cfg(not(unix))]
        check!(true);
    }

    /// Forks, under an earlier handler that ends the new process first.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn s_forks_with_early_handler() {
        report();
        #[cfg(unix)]
        check!(fork_and_join());
        #[cfg(not(unix))]
        check!(true);
    }

    /// Ends its process before delivering a result.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn r_exits_early() {
        report();
        std::process::exit(0);
    }

    /// Runs until the file `MONARCH_VV_RELEASE` names exists (at most 30 s),
    /// or for 1.5 s without it, so another run can be started meanwhile.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn h_slow() {
        report();
        match std::env::var_os("MONARCH_VV_RELEASE") {
            Some(release) => {
                let until = std::time::Instant::now() + Duration::from_secs(30);
                while !std::path::Path::new(&release).exists() && std::time::Instant::now() < until
                {
                    sleep(Duration::from_millis(10));
                }
            }
            None => sleep(Duration::from_millis(1500)),
        }
        check!(true);
    }
}
