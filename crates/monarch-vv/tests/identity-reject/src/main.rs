//! Block-local tests take the identity of their module, so these two tests
//! in different functions are both `identity_reject::same` (TOR-MON-038).

use monarch_test::prelude::*;

fn first() {
    #[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel)]
    fn same() {}
}

fn second() {
    #[monarch_test(req = ["R-2"], test_type = Normal, method = LowLevel)]
    fn same() {}
}

fn main() {
    first();
    second();
}
