use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
#[cases(a = (1) with (test_cases = []))]
fn t(_x: i32) {}

fn main() {}
