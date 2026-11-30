use monarch_test::prelude::*;

struct S;

impl S {
    #[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
    fn t(&self) {}
}

fn main() {}
