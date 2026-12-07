//! TOR-MON-104 through 107: command line.

mod support;

use support::{FIXTURE, config_error, path_str, run, run_plain, tmp};

#[test]
fn unknown_option() {
    config_error(&run(FIXTURE, &["--reults", "x"]), "TOR-MON-104");
    config_error(&run(FIXTURE, &["-x"]), "TOR-MON-104");
}

#[test]
fn missing_value() {
    config_error(&run(FIXTURE, &["--filter"]), "TOR-MON-104");
    config_error(&run(FIXTURE, &["--filter", "--list"]), "TOR-MON-104");
}

#[test]
fn duplicate_option() {
    config_error(
        &run_plain(FIXTURE, &["--results", "a.jsonl", "--results", "b.jsonl"]),
        "TOR-MON-104",
    );
    config_error(&run(FIXTURE, &["--list", "--list"]), "TOR-MON-104");
}

#[test]
fn default_timeout_invalid() {
    for bad in ["0", "3600001", "-5", "1.5", "soon"] {
        config_error(&run(FIXTURE, &["--default-timeout-ms", bad]), "TOR-MON-104");
    }
}

/// TOR-MON-104: an empty selection value, as an unset shell variable
/// gives, would select every test (`--filter`) or none (`--skip`) without a
/// word; each form is refused before any test runs.
#[test]
fn empty_selection_value() {
    for args in [
        &["--filter", ""][..],
        &["--filter="][..],
        &["--skip", ""][..],
        &["--tag", ""][..],
        &["--skip-tag="][..],
        &[""][..],
    ] {
        let r = run(FIXTURE, args);
        config_error(&r, "TOR-MON-104");
        assert!(
            r.stderr.contains("non-empty") || r.stderr.contains("empty test name pattern"),
            "{args:?}: {}",
            r.stderr
        );
    }
}

#[test]
fn results_path_unwritable() {
    let path = tmp("no-such-dir").join("results.jsonl");
    let r = run_plain(
        FIXTURE,
        &[
            "--filter",
            "fixture::status::row6_pass",
            "--results",
            path_str(&path),
        ],
    );
    config_error(&r, "TOR-MON-104");
}

#[test]
fn filter() {
    let r = run(FIXTURE, &["--filter", "fixture::order::a"]);
    assert_eq!(
        r.test_ids(),
        [
            "fixture::order::a10",
            "fixture::order::a2",
            "fixture::order::a_1",
            "fixture::order::alpha"
        ]
    );
}

#[test]
fn list() {
    let r = run(FIXTURE, &["--list"]);
    assert_eq!(r.code, 0);
    assert!(!r.results_exist(), "nothing executed, no results file");
    let ids: Vec<&str> = r.stdout.lines().collect();
    assert!(ids.contains(&"fixture::status::row1_timeout"));
    assert!(ids.contains(&"fixture::killme::b_sleeps"));
    let mut sorted = ids.clone();
    sorted.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    assert_eq!(ids, sorted, "execution order");
    assert!(!r.stdout.contains(" executed:"));
}

#[test]
fn version() {
    let r = run_plain(FIXTURE, &["--version"]);
    assert_eq!(r.code, 0);
    assert_eq!(r.stdout, format!("monarch {}\n", env!("CARGO_PKG_VERSION")));
}

/// Not a TOR verification case (TOR-MON-108 is verified by review); keeps
/// the help text from silently losing an option.
#[test]
fn help_lists_every_option() {
    let r = run_plain(FIXTURE, &["--help"]);
    assert_eq!(r.code, 0);
    for opt in [
        "--results",
        "--requirements",
        "--formal",
        "--config-id",
        "--environment",
        "--filter",
        "--default-timeout-ms",
        "--test-cases",
        "--couplings",
        "--dispositions",
        "--inventory",
        "--list",
        "--version",
        "--help",
    ] {
        assert!(r.stdout.contains(opt), "help omits {opt}");
    }
}

#[test]
fn selection_options_repeatable() {
    let r = run(
        FIXTURE,
        &[
            "--filter",
            "fixture::sel::alpha",
            "--filter",
            "fixture::sel::gamma",
            "--skip",
            "fixture::sel::gamma",
            "--skip",
            "fixture::sel::zeta*",
            "--tag",
            "quick",
            "--tag",
            "slow",
            "--skip-tag",
            "x",
            "--skip-tag",
            "y",
        ],
    );
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(r.test_ids(), ["fixture::sel::alpha"]);
}

#[test]
fn non_utf8_argument() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    let out = support::command(FIXTURE)
        .arg(OsString::from_vec(vec![b'-', b'-', 0xff]))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("TOR-MON-255"));
}

#[test]
fn results_path_is_directory() {
    let dir = tmp("results-dir");
    std::fs::create_dir_all(&dir).unwrap();
    config_error(
        &run_plain(
            FIXTURE,
            &[
                "--filter",
                "fixture::sel::alpha",
                "--results",
                path_str(&dir),
            ],
        ),
        "TOR-MON-104",
    );
}

// TOR-MON-258: the same file by any path or link, refused before either
// output is opened.
#[test]
fn same_output_path() {
    let path = tmp("same.out");
    let r = run_plain(
        FIXTURE,
        &[
            "--filter",
            "fixture::sel::alpha",
            "--results",
            path_str(&path),
            "--junit",
            path_str(&path),
        ],
    );
    config_error(&r, "TOR-MON-258");
    assert!(
        r.stderr
            .contains("--results and --junit name the same file"),
        "{}",
        r.stderr
    );
    assert!(!path.exists(), "nothing written");
    // Spelled differently, resolved alike: still found before opening.
    let dir = tmp("same-dir");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let a = format!("{}/x.out", path_str(&dir));
    let b = format!("{}/sub/../x.out", path_str(&dir));
    let r = run_plain(
        FIXTURE,
        &[
            "--filter",
            "fixture::sel::alpha",
            "--results",
            &a,
            "--junit",
            &b,
        ],
    );
    config_error(&r, "TOR-MON-258");
    assert!(
        r.stderr
            .contains("--results and --junit name the same file"),
        "{}",
        r.stderr
    );
    assert!(!dir.join("x.out").exists(), "nothing written");
    // A symbolic link whose destination does not exist yet names that
    // destination: the two outputs are found to be one file before either
    // is opened, so nothing is created and the link stays as it was.
    let dir = tmp("same-dangling");
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("x.out");
    let link = dir.join("x.link");
    std::os::unix::fs::symlink("x.out", &link).unwrap();
    let r = run_plain(
        FIXTURE,
        &[
            "--filter",
            "fixture::sel::alpha",
            "--results",
            path_str(&link),
            "--junit",
            path_str(&target),
        ],
    );
    config_error(&r, "TOR-MON-258");
    assert!(
        r.stderr
            .contains("--results and --junit name the same file"),
        "{}",
        r.stderr
    );
    assert!(!r.stderr.contains("are the same file"), "{}", r.stderr);
    assert!(
        std::fs::symlink_metadata(&target).is_err(),
        "x.out was created"
    );
    assert_eq!(
        std::fs::read_link(&link).unwrap(),
        std::path::Path::new("x.out")
    );
}

// TOR-MON-258, 104: a chain of relative links to a file that does not
// exist yet is followed as far as Monarch follows it to create the output,
// 40 links. At 39 and at 40 the two outputs are found to be one file before
// either is opened; at 41 the output cannot be created through the chain.
// Either way nothing is created and every link stays. The names are relative
// to the working directory, so a walk that stopped short of resolving where
// it ended would not match the other output's resolved path.
#[test]
fn same_output_path_link_steps() {
    for links in [39, 40, 41] {
        let dir = tmp(&format!("link-steps-{links}"));
        std::fs::create_dir_all(&dir).unwrap();
        // l0 -> l1 -> ... -> l{links - 1} -> out
        let target = |k: usize| {
            if k + 1 == links {
                "out".to_owned()
            } else {
                format!("l{}", k + 1)
            }
        };
        for k in 0..links {
            std::os::unix::fs::symlink(target(k), dir.join(format!("l{k}"))).unwrap();
        }
        let r = support::run_plain_in(
            FIXTURE,
            &[
                "--filter",
                "fixture::sel::alpha",
                "--results",
                "l0",
                "--junit",
                "out",
            ],
            &dir,
        );
        if links <= 40 {
            config_error(&r, "TOR-MON-258");
            assert!(
                r.stderr
                    .contains("--results and --junit name the same file"),
                "{links} links: {}",
                r.stderr
            );
            assert!(
                !r.stderr.contains("are the same file"),
                "{links} links: {}",
                r.stderr
            );
        } else {
            config_error(&r, "TOR-MON-104");
            assert!(
                r.stderr.contains("cannot create results file l0"),
                "{links} links: {}",
                r.stderr
            );
        }
        assert!(
            std::fs::symlink_metadata(dir.join("out")).is_err(),
            "{links} links: out was created"
        );
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            links,
            "{links} links: an entry was added or removed"
        );
        for k in 0..links {
            assert_eq!(
                std::fs::read_link(dir.join(format!("l{k}"))).unwrap(),
                std::path::Path::new(&target(k)),
                "{links} links: l{k} changed"
            );
        }
    }
}

/// TOR-MON-259: an output file that is the test executable or an input
/// file, by any path. A copy of the fixture is run, so a failure of this
/// check cannot damage the built fixture.
#[test]
fn output_aliases_an_input() {
    let exe = tmp("fixture-copy");
    std::fs::copy(FIXTURE, &exe).unwrap();
    let requirements = support::requirements_file("F-1\n");
    let symlink = tmp("requirements-symlink");
    std::os::unix::fs::symlink(&requirements, &symlink).unwrap();
    let hard = tmp("requirements-hard-link");
    std::fs::hard_link(&requirements, &hard).unwrap();
    let req = path_str(&requirements);
    for (option, output) in [
        ("--results", path_str(&exe)),
        ("--junit", path_str(&symlink)),
        ("--results", path_str(&hard)),
        ("--inventory", path_str(&hard)),
    ] {
        let r = run_plain(
            path_str(&exe),
            &[
                "--filter",
                "fixture::sel::alpha",
                "--requirements",
                req,
                option,
                output,
            ],
        );
        config_error(&r, "TOR-MON-259");
    }
    assert_eq!(std::fs::read_to_string(&requirements).unwrap(), "F-1\n");
    // A manifest entry that does not exist does not hide the ones that do.
    let artifact = tmp("artifact.bin");
    std::fs::write(&artifact, "keep").unwrap();
    let manifest = tmp("manifest.txt");
    std::fs::write(
        &manifest,
        format!("{}\n{}\n", path_str(&artifact), path_str(&tmp("missing"))),
    )
    .unwrap();
    let r = run_plain(
        path_str(&exe),
        &[
            "--artifacts",
            path_str(&manifest),
            "--inventory",
            path_str(&artifact),
        ],
    );
    config_error(&r, "TOR-MON-259");
    assert_eq!(std::fs::read_to_string(&artifact).unwrap(), "keep");
    // A manifest that cannot be decoded is rejected: its entries are unknown.
    let mut bytes = format!("{}\n", path_str(&artifact)).into_bytes();
    bytes.extend_from_slice(b"\xff\xfe not UTF-8\n");
    std::fs::write(&manifest, bytes).unwrap();
    let r = run_plain(
        path_str(&exe),
        &[
            "--artifacts",
            path_str(&manifest),
            "--inventory",
            path_str(&artifact),
        ],
    );
    config_error(&r, "TOR-MON-259");
    assert_eq!(std::fs::read_to_string(&artifact).unwrap(), "keep");
    assert_eq!(
        std::fs::read(&exe).unwrap(),
        std::fs::read(FIXTURE).unwrap(),
        "the executable is unchanged"
    );
}

/// TOR-MON-259 for --inventory: the artifacts manifest is read once and the
/// files to protect are identified without opening them. Named pipes show
/// it: the manifest can be read only once, and a requirements file that no
/// one writes would block an open.
#[test]
fn inventory_identifies_inputs_without_reading_them_again() {
    let pipe = |name: &str| {
        let path = tmp(name);
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        path
    };
    let artifact = tmp("inventory-artifact.bin");
    std::fs::write(&artifact, "a").unwrap();
    let manifest = pipe("inventory-manifest");
    let writer = manifest.clone();
    let listed = format!("{}\n", path_str(&artifact));
    std::thread::spawn(move || std::fs::write(writer, listed).unwrap());
    let requirements = pipe("inventory-requirements");
    let inventory = tmp("inventory-once.jsonl");
    let mut child = support::command(FIXTURE)
        .args([
            "--artifacts",
            path_str(&manifest),
            "--requirements",
            path_str(&requirements),
            "--inventory",
            path_str(&inventory),
        ])
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let status = loop {
        if let Some(s) = child.try_wait().unwrap() {
            break s;
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            panic!("--inventory waited on an input");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().unwrap(), &mut stderr).unwrap();
    assert_eq!(status.code(), Some(0), "{stderr}");
    assert!(
        std::fs::read_to_string(&inventory)
            .unwrap()
            .contains("\"registered\"")
    );
    assert_eq!(std::fs::read_to_string(&artifact).unwrap(), "a");
}
