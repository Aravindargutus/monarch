#![no_std]

use monarch_test::prelude::*;

#[monarch_test(req = ["T-1"], test_type = Normal, method = LowLevel)]
fn needs_unwinding() {
    assert_panics!(panic!("x"));
}
