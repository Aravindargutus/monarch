use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
#[types(u8)]
#[cases(a = (1))]
fn t<T>(_x: i32) {}

fn main() {}
