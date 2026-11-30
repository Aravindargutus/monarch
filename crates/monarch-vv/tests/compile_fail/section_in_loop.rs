use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t() {
    for _ in 0..2 {
        section!("a", {});
    }
}

fn main() {}
