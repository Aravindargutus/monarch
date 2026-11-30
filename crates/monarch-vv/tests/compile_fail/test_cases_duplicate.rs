use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel, test_cases = ["TC-1", "TC-1"])]
fn t() {}

fn main() {}
