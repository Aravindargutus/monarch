use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], req = ["R-2"], test_type = Normal, method = LowLevel)]
fn t() {}

fn main() {}
