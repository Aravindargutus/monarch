use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel, reqs = ["R-2"])]
fn t() {}

fn main() {}
