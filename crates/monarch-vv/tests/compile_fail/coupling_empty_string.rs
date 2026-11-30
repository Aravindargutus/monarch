use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel, coupling = ["DC-1", " "])]
fn t() {}

fn main() {}
