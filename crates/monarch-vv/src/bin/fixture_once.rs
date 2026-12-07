//! A test binary whose tests each create a file in the directory named by
//! `MONARCH_VV_ONCE` every time they are executed, so that the V&V suite can
//! count how often each was executed (TOR-MON-311). One passes, one fails,
//! one panics, one crashes, and one times out, each after creating its
//! file. Nothing is created unless `MONARCH_VV_ONCE` is set.

use monarch_test::prelude::*;

fn main() {
    monarch_test::main()
}

/// Records one execution of `name` as a new file, `<name>.<process id>`.
/// Each execution has a file of its own, so tests executed in parallel
/// cannot mix their records, as lines appended to one file can.
fn executed(name: &str) {
    if let Some(dir) = std::env::var_os("MONARCH_VV_ONCE") {
        let path = std::path::Path::new(&dir).join(format!("{name}.{}", std::process::id()));
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .expect("execution recorded");
    }
}

mod once {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn passes() {
        executed("passes");
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn fails() {
        executed("fails");
        check!(1 + 1 == 3);
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn panics() {
        executed("panics");
        panic!("panics on purpose");
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn crashes() {
        executed("crashes");
        std::process::abort();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, timeout_ms = 1000)]
    fn times_out() {
        executed("times_out");
        std::thread::sleep(std::time::Duration::from_secs(30));
    }
}
