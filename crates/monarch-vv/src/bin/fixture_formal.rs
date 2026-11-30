//! A small, all-passing test set for formal-run verification (TOR §9).

use monarch_test::prelude::*;

fn main() {
    monarch_test::main()
}

#[monarch_test(req = ["FF-1"], test_type = Normal, method = LowLevel, test_cases = ["FT-1"])]
fn first() {
    check!(true);
}

#[monarch_test(req = ["FF-1", "FF-2"], test_type = Normal, method = Swi, test_cases = ["FT-2"])]
fn second() {
    check!(1 + 1 == 2);
}

#[monarch_test(req = ["FF-2"], test_type = Robustness, method = LowLevel, test_cases = ["FT-3", "FT-1"])]
fn third() {
    assert_panics!(panic!("rejected"));
}
