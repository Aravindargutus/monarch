use monarch_test::prelude::*;

#[types(u8)]
#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t<T>() {}

fn main() {}
