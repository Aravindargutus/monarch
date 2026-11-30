use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t() {
    check_str_contains!("a", "b", "c");
}

fn main() {}
