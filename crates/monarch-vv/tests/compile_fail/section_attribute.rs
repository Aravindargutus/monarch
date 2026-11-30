use monarch_test::prelude::*;

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t() {
    #[cfg(any())]
    section!("disabled", {});
    section!("enabled", {});
}

fn main() {}
