use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
#[types(u8)]
fn t<T>() {
    section!("s", {});
}

fn main() {}
