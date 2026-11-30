use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
#[cases()]
fn t(_x: i32) {}

fn main() {}
