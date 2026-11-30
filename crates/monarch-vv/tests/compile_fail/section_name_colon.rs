use monarch_test::prelude::*;

// `["a:", "b"]` and `["a", ":b"]` would both give the identity `t::a:::b`.
#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
fn t() {
    section!("a:", {
        section!("b", {});
    });
    section!("a", {
        section!(":b", {});
    });
}

fn main() {}
