use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Robustness, method = LowLevel, expect_crash = "yes")]
fn t() {}

fn main() {}
