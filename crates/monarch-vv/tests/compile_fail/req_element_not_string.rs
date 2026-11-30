use monarch_test::prelude::*;

#[monarch_test(req = ["R-1", 7], test_type = Normal, method = LowLevel)]
fn t() {}

fn main() {}
