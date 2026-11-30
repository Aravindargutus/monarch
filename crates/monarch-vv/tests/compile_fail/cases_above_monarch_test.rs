use monarch_test::prelude::*;

#[cases(a = (1))]
#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t(_x: i32) {}

fn main() {}
