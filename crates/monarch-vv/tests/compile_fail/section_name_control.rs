use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t() {
    section!("line\nbreak", {});
    section!("nul\0byte", {});
}

fn main() {}
