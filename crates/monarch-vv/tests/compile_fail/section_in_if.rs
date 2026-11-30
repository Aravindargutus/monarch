use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t() {
    if true {
        section!("a", {});
    }
}

fn main() {}
