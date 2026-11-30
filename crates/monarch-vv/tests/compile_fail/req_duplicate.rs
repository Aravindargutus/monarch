use monarch_test::prelude::*;

#[monarch_test(req = ["R-1", "R-2", "R-1"], test_type = Normal, method = LowLevel)]
fn t() {}

fn main() {}
