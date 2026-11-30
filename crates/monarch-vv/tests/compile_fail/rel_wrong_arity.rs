use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t() {
    assert_rel!(1.0, 2.0, 0.1, 0.2);
}

fn main() {}
