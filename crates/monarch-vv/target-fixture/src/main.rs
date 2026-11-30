//! Tests that run on the target (TOR §26 V&V cases).

#![no_std]
#![no_main]

mod bsp;

use monarch_test::prelude::*;

mod tgt {
    use super::*;

    #[monarch_test(req = ["T-1"], test_type = Normal, method = LowLevel, test_cases = ["TC-T1"], tags = ["quick"])]
    fn pass_checks() {
        let (x, y) = (2, 3);
        check!(x < y);
        check!(x + 1 == y);
        assert_near!(1.0, 1.05, 0.1);
        assert_rel!(100.0, 101.0, 0.02);
        assert_ulps!(1.0f32, 1.0f32.next_up(), 1);
        check_contains!([1, 2, 3], 2);
        check_str_contains!("heading wrapped", "wrap");
        check_matches!(Some(3), Some(n) if n > 2);
        capture!(x * y);
    }

    #[monarch_test(req = ["T-1"], test_type = Normal, method = LowLevel)]
    fn fail_check() {
        check!(2 + 2 == 5);
        check!(true);
    }

    #[monarch_test(req = ["T-2"], test_type = Normal, method = LowLevel)]
    fn verify_stops() {
        verify!(1 == 2);
        check!(true);
    }

    #[monarch_test(req = ["T-2"], test_type = Robustness, method = LowLevel)]
    fn panics() {
        check!(true);
        panic!("boom {}", 7);
    }

    #[monarch_test(req = ["T-2"], test_type = Robustness, method = LowLevel)]
    fn crash() {
        check!(true);
        // SAFETY: deliberately undefined; the exception vector reports it.
        unsafe { core::arch::asm!("udf #0") };
    }

    #[monarch_test(req = ["T-2"], test_type = Robustness, method = LowLevel, timeout_ms = 500)]
    fn hang() {
        check!(true);
        loop {
            core::hint::spin_loop();
        }
    }

    #[monarch_test(req = ["T-2"], test_type = Robustness, method = LowLevel)]
    fn powers_off() {
        check!(true);
        crate::bsp::power_off();
    }

    #[monarch_test(req = ["T-1"], test_type = Normal, method = LowLevel)]
    fn no_checks() {}

    /// A value whose `Debug` writes part of its text, then panics.
    struct Faulty;

    impl core::fmt::Debug for Faulty {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.write_str("partial")?;
            panic!("Debug failed");
        }
    }

    #[monarch_test(req = ["T-2"], test_type = Robustness, method = LowLevel)]
    fn panic_in_debug() {
        check!(true);
        capture!(Faulty);
    }

    #[monarch_test(req = ["T-2"], test_type = Robustness, method = LowLevel, timeout_ms = 500)]
    fn panic_in_channel() {
        crate::bsp::FAIL_NEXT_WRITE.store(true, core::sync::atomic::Ordering::Relaxed);
        check!(true);
    }

    #[monarch_test(req = ["T-1"], test_type = Normal, method = LowLevel)]
    fn output() {
        crate::out!("hello from the target");
        crate::out!("second line {}", 2);
        check!(true);
        // Output without a line feed, then a record, then the rest.
        let _ = core::fmt::Write::write_str(&mut crate::bsp::Console, "no line feed");
        check!(true);
        let _ = core::fmt::Write::write_str(&mut crate::bsp::Console, " and more\r\n");
    }

    #[monarch_test(req = ["T-3"], test_type = Robustness, method = LowLevel)]
    fn hostile_text() {
        let s = "q\"uote\\ \t tab \u{1} é ✓";
        check!(s == "different");
        fail!("message {s}");
        capture!(s);
    }

    #[monarch_test(req = ["T-2"], test_type = Robustness, method = LowLevel, expect_crash = true)]
    fn expected_crash() {
        // SAFETY: deliberately undefined; the exception vector reports it.
        unsafe { core::arch::asm!("udf #0") };
    }

    pub struct Logged;

    impl Fixture for Logged {
        fn set_up() -> Self {
            crate::out!("set_up");
            Logged
        }

        fn tear_down(&mut self) {
            crate::out!("tear_down");
        }
    }

    #[monarch_test(req = ["T-1"], test_type = Normal, method = LowLevel, fixture = Logged)]
    fn with_fixture(_l: &mut Logged) {
        check!(true);
    }

    #[monarch_test(req = ["T-1"], test_type = Normal, method = LowLevel)]
    #[cases(small = (1, 2), large = (40, 41))]
    fn cases(n: u32, expected: u32) {
        check!(n + 1 == expected);
    }
}

mod stderr {
    use super::*;

    #[monarch_test(req = ["T-2"], test_type = Robustness, method = LowLevel, expect_crash = true, expect_stderr = "x")]
    fn wants_stderr() {
        // SAFETY: deliberately undefined; the exception vector reports it.
        unsafe { core::arch::asm!("udf #0") };
    }
}
