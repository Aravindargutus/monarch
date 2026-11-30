use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel, timeout_ms = 60 * 1000)]
fn t() {}

fn main() {}
