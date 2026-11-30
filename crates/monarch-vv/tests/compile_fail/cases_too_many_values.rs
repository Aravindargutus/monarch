use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
#[cases(a = (1, 2, 3))]
fn t(_x: i32, _y: i32) {}

fn main() {}
