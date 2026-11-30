//! A test binary whose first test removes the binary, so the runner cannot
//! start a later test (TOR-MON-048). The V&V suite runs a copy of it.
//! Nothing is removed unless `MONARCH_VV_REMOVE_SELF` is set.
//!
//! With `--jobs 1`, `b_slow` cannot start. With `--jobs 2`, `a` and `b_slow`
//! start together, `a` removes the binary after 300 ms, and `c` cannot start
//! while `b_slow` is still running.

use std::thread::sleep;
use std::time::Duration;

use monarch_test::prelude::*;

fn main() {
    monarch_test::main()
}

mod spawn {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn a_removes_executable() {
        if std::env::var_os("MONARCH_VV_REMOVE_SELF").is_some() {
            sleep(Duration::from_millis(300));
            let exe = std::env::current_exe().expect("executable path");
            std::fs::remove_file(exe).expect("executable removed");
        }
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn b_slow() {
        sleep(Duration::from_millis(1500));
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn c() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn d() {
        check!(true);
    }
}
