use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel, fixture = 5)]
fn t() {}

fn main() {}
