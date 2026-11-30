use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t() {
    check_contains!(vec![1]);
}

fn main() {}
