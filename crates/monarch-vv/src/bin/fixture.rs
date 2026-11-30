//! Tests that the runner V&V suite executes. Many fail, crash, or hang on
//! purpose. Every identifier cited here is in a small fixed set, so that one
//! file of each kind covers the whole binary (TOR-MON-085, 122, 131):
//! requirements F-1 to F-3, test cases TC-1 and TC-2, couplings DC-1 and CC-2.

use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::sleep;
use std::time::Duration;

use monarch_test::prelude::*;

fn main() {
    monarch_test::main()
}

fn hang() -> ! {
    loop {
        sleep(Duration::from_millis(10));
    }
}

fn segfault() {
    // SAFETY: deliberately writes through a null pointer to raise SIGSEGV.
    unsafe { std::ptr::null_mut::<u32>().write_volatile(1) }
}

mod status {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, timeout_ms = 100)]
    fn row1_timeout() {
        check!(true);
        hang();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn row2_abort() {
        check!(true);
        std::process::abort();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn row2_signal() {
        check!(true);
        segfault();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn row2_no_result() {
        check!(true);
        std::process::exit(0);
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn row3_panic() {
        check!(true);
        panic!("row three");
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn row3_panic_after_failed_check() {
        check!(1 == 2);
        panic!("after a failed check");
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn row4_failed_check() {
        check!(true);
        check!(1 == 2);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn row5_no_checks() {}

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn row6_pass() {
        check!(true);
    }
}

mod exec {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, timeout_ms = 200)]
    fn hangs_with_attribute() {
        check!(true);
        hang();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn hangs_without_attribute() {
        check!(true);
        hang();
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn passes_without_attribute() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn sleeps_50ms() {
        sleep(Duration::from_millis(50));
        check!(true);
    }
}

#[allow(non_snake_case)]
mod order {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn über() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn beta() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn alpha() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn a_1() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn a2() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn a10() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn Zeta() {
        check!(true);
    }
}

mod checks {
    use super::*;

    static CALLS: AtomicU32 = AtomicU32::new(0);

    fn next() -> u32 {
        CALLS.fetch_add(1, Ordering::SeqCst) + 1
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn check_fields() {
        let x = 5;
        check!(x > 0); // marker:check_fields
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn operators() {
        check!(1 == 1);
        check!(1 != 2);
        check!(1 < 2);
        check!(2 <= 2);
        check!(3 > 2);
        check!(3 >= 3);
        check!(2 + 2 == 5);
        check!(!false);
        let x = 1;
        check!(x > 0 && x < 2);
    }

    macro_rules! wrapped_check {
        ($e:expr) => {
            check!($e)
        };
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn inside_macro() {
        wrapped_check!(1 + 1 == 2);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn single_evaluation() {
        check!(next() == 1);
        check!(CALLS.load(Ordering::SeqCst) == 1);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn check_continues() {
        check!(1 == 2);
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn verify_fields() {
        verify!(2 == 2); // marker:verify_fields
        verify!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn verify_stops() {
        verify!(1 == 2);
        check!(true);
        panic!("unreachable after a failed verify!");
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn near() {
        assert_near!(1.0, 1.05, 0.1); // marker:near
        assert_near!(1.0, 1.5, 0.5);
        assert_near!(1.0, 1.2, 0.1);
        assert_near!(f64::NAN, 1.0, 1.0);
        assert_near!(1.0, 1.0, f64::NAN);
        assert_near!(1.0, 1.0, -0.1);
        assert_near!(f64::INFINITY, f64::INFINITY, 1.0);
        assert_near!(f64::INFINITY, 1.0, f64::INFINITY);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn matchers() {
        let v = vec![1, 2, 3];
        check_contains!(v, 2); // marker:matchers
        check_contains!(v, 9);
        check_str_contains!("heading wrapped", "wrap");
        check_str_contains!(String::from("abc"), "z");
        let o: Option<i32> = Some(3);
        check_matches!(o, Some(_));
        check_matches!(o, None);
        check_matches!(o, Some(x) if x > 2);
        check_matches!(o, Some(x) if x > 5);
        check_matches!(("a,b", [1, 2]), ("a,b", [_, 2]));
        fn make<A, B>() -> Option<(A, B)> {
            None
        }
        check_matches!(make::<u8, u16>(), None);
        let s: &[u8] = &[1, 2];
        check_contains!(s, 2u8);
        check_matches!(Some(String::from("x")), Some(ref t) if t == "x");
        // Spacing as written is what is recorded, so rustfmt must keep it.
        #[rustfmt::skip]
        check_matches!('(', '('     |     ')');
        #[rustfmt::skip]
        check_matches!(('\'', ","), ('\'', ",")   |   ('"', ","));
        #[rustfmt::skip]
        check_matches!(Some(1u8), Some(n) /* guard */ if n > 0);
        #[rustfmt::skip]
        check_matches!(Some(1u8) /* a, still in the comment */, Some(n) if n > 0);
        #[rustfmt::skip]
        check_matches!(br#"a" // , b"#, _    /* keep */    if true);
        let odd = Odd(vec![1]);
        check_contains!(odd, 9u8);
        check_contains!(odd, 1u8);
    }

    /// A collection whose inherent `into_iter` yields other elements than its
    /// `IntoIterator` implementation, which `check_contains!` must use.
    pub struct Odd(Vec<u8>);

    impl Odd {
        pub fn __monarch_members(&self) -> std::vec::IntoIter<u8> {
            vec![1, 9].into_iter()
        }

        #[allow(
            clippy::should_implement_trait,
            clippy::wrong_self_convention,
            reason = "the fixture's misleading method is the point"
        )]
        pub fn into_iter(&self) -> std::vec::IntoIter<u8> {
            vec![1, 9].into_iter()
        }
    }

    impl std::fmt::Debug for Odd {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            self.0.fmt(f)
        }
    }

    impl<'a> IntoIterator for &'a Odd {
        type Item = &'a u8;
        type IntoIter = std::slice::Iter<'a, u8>;
        fn into_iter(self) -> Self::IntoIter {
            self.0.iter()
        }
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn rel() {
        assert_rel!(100.0, 101.0, 0.01); // marker:rel
        assert_rel!(100.0, 102.0, 0.01);
        assert_rel!(f64::INFINITY, f64::INFINITY, 0.0);
        assert_rel!(0.0, -0.0, 0.0);
        assert_rel!(f64::NAN, 1.0, 1.0);
        assert_rel!(1.0, 1.0, -0.5);
        assert_rel!(1.0e-300, 1.1e-300, 0.1);
        assert_rel!(100.0, 101.0, 0.00995);
        assert_rel!(f64::MAX, -f64::MAX, 1.5);
        assert_rel!(f64::MAX, -f64::MAX, 2.0);
        assert_rel!(f64::INFINITY, 1.0, 1.0e300);
        assert_rel!(f64::INFINITY, f64::NEG_INFINITY, 1.0e300);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn ulps() {
        assert_ulps!(1.0, 1.0f64.next_up(), 1); // marker:ulps
        assert_ulps!(0.0, -0.0, 0);
        assert_ulps!(1.0, 1.0f64.next_up().next_up(), 1);
        assert_ulps!(f64::NAN, 1.0, 1000);
        assert_ulps!(1.0f32, 1.0f32.next_up(), 1);
        assert_ulps!(f64::MAX, f64::INFINITY, 1);
        assert_ulps!(f32::MAX, f32::INFINITY, 0);
        assert_ulps!(-1.0f32, (-1.0f32).next_down(), 1);
        assert_ulps!(-0.0f32, 0.0f32, 0);
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn panics() {
        assert_panics!(panic!("static message"));
        assert_panics!(panic!("formatted {}", 7));
        assert_panics!(std::panic::panic_any(42_u8));
        assert_panics!(u8::MAX.saturating_add(1));
    }

    /// a failed `verify!` inside `assert_panics!` ends the test; it
    /// is not a panic of the expression.
    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn panics_around_a_failed_verify() {
        assert_panics!(verify!(1 == 2));
        check!(true);
    }

    /// a thread that panics while the test's own panic unwinds does not
    /// replace the test's panic location.
    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn panic_location_of_the_test_thread() {
        struct Joins(Option<std::thread::JoinHandle<()>>);
        impl Drop for Joins {
            fn drop(&mut self) {
                if let Some(h) = self.0.take() {
                    let _ = h.join();
                }
            }
        }
        let _joins = Joins(Some(std::thread::spawn(|| {
            sleep(Duration::from_millis(50));
            panic!("background"); // marker:background_panic
        })));
        panic!("the test's own"); // marker:test_thread_panic
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn captures() {
        let v = vec![1, 2];
        capture!(v.len());
        capture!(&v);
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn fail_records() {
        let value = 3;
        fail!("value was {}", value); // marker:fail
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn entry_order() {
        check!(true);
        capture!(1);
        assert_near!(1.0, 1.0, 0.0);
        check!(false);
        assert_panics!(panic!("x"));
        verify!(true);
    }
}

mod output {
    use super::*;

    #[monarch_test(req = ["F-2"], test_type = Normal, method = LowLevel)]
    fn below_limit() {
        print!("hello out");
        eprint!("hello err");
        check!(true);
    }

    #[monarch_test(req = ["F-2"], test_type = Normal, method = LowLevel)]
    fn at_limit() {
        print!("{}", "a".repeat(65_536));
        check!(true);
    }

    #[monarch_test(req = ["F-2"], test_type = Normal, method = LowLevel)]
    fn over_limit() {
        print!("{}", "b".repeat(70_000));
        eprint!("{}", "c".repeat(70_000));
        check!(true);
    }

    #[monarch_test(req = ["F-2"], test_type = Normal, method = LowLevel)]
    fn fake_records() {
        println!(r#"{{"record":"summary","executed":999}}"#);
        eprintln!(r#"{{"record":"header","schema":"fake"}}"#);
        check!(true);
    }
}

mod det {
    use super::*;

    #[monarch_test(req = ["F-3"], test_type = Normal, method = LowLevel, coupling = ["DC-1"])]
    fn a_pass() {
        capture!([1, 2, 3]);
        check!(2 * 3 == 6);
    }

    #[monarch_test(req = ["F-3"], test_type = Normal, method = LowLevel)]
    fn b_fail() {
        assert_near!(1.0, 2.0, 0.5);
    }

    #[monarch_test(req = ["F-3"], test_type = Robustness, method = Swi)]
    fn c_panic() {
        check!(true);
        panic!("deterministic panic");
    }

    #[monarch_test(req = ["F-3"], test_type = Normal, method = Hsi)]
    fn d_output() {
        println!("line one");
        eprintln!("line two");
        verify!(1 + 1 == 2);
    }
}

mod cov {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn one() {
        check!(true);
    }

    #[monarch_test(req = ["F-1", "F-2"], test_type = Normal, method = LowLevel)]
    fn two() {
        check!(false);
    }
}

mod killme {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn a_first() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn b_sleeps() {
        sleep(Duration::from_secs(5));
        check!(true);
    }
}

mod tc {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, test_cases = ["TC-1"])]
    fn one() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, test_cases = ["TC-1", "TC-2"])]
    fn two() {
        check!(false);
    }
}

mod cpl {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Normal, method = Swi, coupling = ["CC-2"])]
    fn one() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = Swi, coupling = ["DC-1", "CC-2"])]
    fn two() {
        check!(false);
    }
}

mod hostile {
    use super::*;

    #[monarch_test(req = ["F-2"], test_type = Robustness, method = LowLevel)]
    fn output() {
        print!("ctl:\u{1}\u{1b}[31m end:]]> tag:<a href=\"x\">&amp; nonchar:\u{FFFF}");
        eprint!("bell:\u{7} quote:\"'");
        check!(true);
        fail!("message with <xml> & \"quotes\" and \u{2} control");
    }
}

mod fx {
    use super::*;

    pub struct Counter {
        pub value: u32,
    }

    impl Fixture for Counter {
        fn set_up() -> Self {
            println!("set_up");
            check!(1 + 1 == 2);
            Counter { value: 41 }
        }

        fn tear_down(&mut self) {
            println!("tear_down value={}", self.value);
            check!(self.value >= 41);
        }
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, fixture = Counter)]
    fn passes(c: &mut Counter) {
        println!("body start={}", c.value);
        c.value += 1;
        check!(c.value == 42);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, fixture = Counter)]
    fn verify_fails(c: &mut Counter) {
        verify!(c.value == 0);
        c.value = 999;
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, fixture = Counter)]
    fn panics(c: &mut Counter) {
        c.value += 2;
        panic!("in the body");
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, fixture = Counter)]
    #[cases(one = (1), two = (2))]
    fn per_case(c: &mut Counter, n: u32) {
        println!("case start={}", c.value);
        c.value += n;
        check!(c.value > 41);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, fixture = Counter)]
    fn per_section(c: &mut Counter) {
        c.value += 1;
        section!("x", {
            println!("x start={}", c.value);
            c.value += 10;
            check!(true);
        });
        section!("y", {
            println!("y start={}", c.value);
            check!(true);
        });
    }
}

/// Tests that report when they ran, so parallel execution can be measured.
mod par {
    use super::*;

    fn timed(ms: u64) {
        let now = || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        };
        let start = now();
        sleep(Duration::from_millis(ms));
        println!("start={start} end={}", now());
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn p1() {
        timed(600);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn p2() {
        timed(450);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn p3() {
        timed(300);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn p4() {
        timed(150);
    }
}

mod sel {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, tags = ["quick"])]
    fn alpha() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, tags = ["slow", "nav"])]
    fn beta() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn gamma() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, tags = ["nav"])]
    fn delta() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, tags = ["nav"])]
    #[cases(one = (1), two = (2))]
    fn epsilon(n: u32) {
        check!(n > 0);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, tags = ["quick"])]
    fn zeta() {
        section!("left", { check!(true) });
        section!("right", { check!(true) });
    }
}

mod death {
    use super::*;

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true)]
    fn aborts() {
        check!(true);
        std::process::abort();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true)]
    fn segfaults() {
        segfault();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true)]
    fn exits() {
        std::process::exit(7);
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true, expect_stderr = "fatal: limit")]
    fn stderr_match() {
        eprintln!("fatal: limit exceeded");
        std::process::abort();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true, expect_stderr = "other text")]
    fn stderr_mismatch() {
        eprintln!("fatal: limit exceeded");
        std::process::abort();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true)]
    fn completes() {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true)]
    fn panics() {
        panic!("a panic is not an abnormal end");
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true, timeout_ms = 100)]
    fn hangs() {
        hang();
    }
}

mod ty {
    use super::*;

    pub trait Width {
        fn bits() -> u32;
    }
    impl Width for u8 {
        fn bits() -> u32 {
            8
        }
    }
    impl Width for i32 {
        fn bits() -> u32 {
            32
        }
    }
    impl Width for f64 {
        fn bits() -> u32 {
            64
        }
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, tags = ["typed"])]
    #[types(u8, i32, f64)]
    fn width<T: Width>() {
        println!("bits={}", T::bits());
        check!(T::bits() >= 8);
    }
}

/// Abnormal test behaviour, for the robustness cases.
mod robust {
    use super::*;
    use std::io::Write;

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn sigterm() {
        check!(true);
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &std::process::id().to_string()])
            .status();
        hang();
    }

    pub struct Explodes;

    impl Fixture for Explodes {
        fn set_up() -> Self {
            Explodes
        }

        fn tear_down(&mut self) {
            panic!("tear_down panics while the body's panic unwinds");
        }
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, fixture = Explodes)]
    fn double_panic(_e: &mut Explodes) {
        panic!("the body panics first");
    }

    fn kill_self(signal: &str) -> ! {
        let _ = std::process::Command::new("kill")
            .args([signal, &std::process::id().to_string()])
            .status();
        hang();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn sigkill() {
        check!(true);
        kill_self("-KILL");
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn sigusr1() {
        check!(true);
        kill_self("-USR1");
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn non_string_payload() {
        check!(true);
        std::panic::panic_any(42_u8);
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, timeout_ms = 300)]
    fn prints_then_hangs() {
        print!("{}", "x".repeat(100_000));
        let _ = std::io::stdout().flush();
        hang();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn invalid_utf8() {
        std::io::stdout()
            .write_all(&[0xff, 0xfe, b'o', b'k'])
            .unwrap();
        check!(true);
    }

    /// TOR-MON-049: the directory of this test's report is private.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn report_directory_private() {
        use std::os::unix::fs::PermissionsExt;
        let report = std::env::var_os("MONARCH_CHILD_REPORT").expect("a child process");
        let dir = std::path::Path::new(&report)
            .parent()
            .expect("in a directory");
        let mode = std::fs::metadata(dir).expect("exists").permissions().mode();
        check!(mode & 0o777 == 0o700);
    }

    /// TOR-MON-040: the test runs without the variables that made its
    /// process a child, and a process it starts from this executable is not
    /// one.
    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn child_variables_removed() {
        // were this executable started as a child again, it would run this
        // test again: that run returns at once
        if std::env::var_os("FIXTURE_NESTED").is_some() {
            return;
        }
        check!(std::env::var_os("MONARCH_CHILD_TEST").is_none());
        check!(std::env::var_os("MONARCH_CHILD_WATCH_FORKS").is_none());
        let again = std::process::Command::new(std::env::current_exe().unwrap())
            .env("FIXTURE_NESTED", "1")
            .arg("--list")
            .output()
            .unwrap();
        check!(again.status.success());
        check!(
            String::from_utf8_lossy(&again.stdout)
                .contains("fixture::robust::child_variables_removed")
        );
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn leaves_background_process() {
        let _ = std::process::Command::new("sleep").arg("20").spawn();
        check!(true);
    }

    pub struct Quiet;

    impl Fixture for Quiet {
        fn set_up() -> Self {
            println!("quiet set_up");
            Quiet
        }
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel, fixture = Quiet)]
    fn default_tear_down(_q: &mut Quiet) {
        check!(true);
    }

    #[monarch_test(req = ["F-1"], test_type = Normal, method = LowLevel)]
    fn escaping() {
        // Control characters cannot be in a section name (TOR-MON-034); the
        // JUnit cases put them in properties instead.
        section!("a \"q\" <b> & 'c'", { check!(true) });
    }
}

mod harness {
    use super::*;

    /// Starts a process that would outlive the test, and writes both
    /// identities to `$FIXTURE_PIDS`, then hangs (TOR-MON-042).
    // the process is to outlive the test, never waited for
    #[allow(clippy::zombie_processes)]
    fn start_and_hang() -> ! {
        let grandchild = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        if let Some(path) = std::env::var_os("FIXTURE_PIDS") {
            let pids = format!("{} {}", std::process::id(), grandchild.id());
            std::fs::write(path, pids).unwrap();
        }
        check!(true);
        hang();
    }

    /// TOR-MON-048: exits with 125 itself, the status of a test
    /// process that could not write its report.
    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true)]
    fn exits_with_125() {
        std::process::exit(125);
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, timeout_ms = 300)]
    fn times_out_with_grandchild() {
        start_and_hang();
    }

    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel)]
    fn hangs_with_grandchild() {
        start_and_hang();
    }

    /// TOR-MON-048: returns after making its report's directory
    /// unwritable, so its process cannot deliver the report; were that taken
    /// for an abnormal end, `expect_crash` would make it pass.
    #[monarch_test(req = ["F-1"], test_type = Robustness, method = LowLevel, expect_crash = true)]
    fn report_unwritable() {
        use std::os::unix::fs::PermissionsExt;
        let report = std::env::var_os("MONARCH_CHILD_REPORT").expect("a child process");
        let dir = std::path::Path::new(&report)
            .parent()
            .expect("in a directory");
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    }
}
