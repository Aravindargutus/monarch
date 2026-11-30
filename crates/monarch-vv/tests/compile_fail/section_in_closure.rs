use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t() {
    let f = || {
        section!("a", {});
    };
    f();
}

fn main() {}
