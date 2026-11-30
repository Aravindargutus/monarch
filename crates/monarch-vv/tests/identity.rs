//! TOR-MON-038: two tests with the same identity fail the build. The guard
//! is a symbol, so it is reported when the crate is built, not by
//! `cargo check`; trybuild checks only, so this case builds a package.

use std::path::Path;
use std::process::Command;

#[test]
fn duplicate_identity() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/identity-reject");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("identity-reject");
    let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned()));
    for (key, _) in std::env::vars() {
        if (key.starts_with("CARGO_") && key != "CARGO_HOME")
            || key.starts_with("RUSTC")
            || key.contains("RUSTFLAGS")
            || key == "LLVM_PROFILE_FILE"
        {
            cargo.env_remove(key);
        }
    }
    let out = cargo
        .current_dir(&package)
        .env("CARGO_TARGET_DIR", &target)
        .args(["build", "--quiet"])
        .output()
        .expect("cargo starts");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "two tests with one identity built");
    assert!(
        stderr.contains(
            "symbol `monarch: duplicate test identity (TOR-MON-038): identity_reject::same` is already defined"
        ),
        "{stderr}"
    );
}
