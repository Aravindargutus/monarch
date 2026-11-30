use monarch_test::prelude::*;

fn main() {
    monarch_test::main()
}

#[monarch_test(req = ["S-1"], test_type = Normal, method = LowLevel)]
fn passes() {
    check!(1 + 1 == 2);
}

#[monarch_test(req = ["S-1"], test_type = Normal, method = LowLevel)]
fn fails() {
    check!(1 + 1 == 3);
}

#[monarch_test(req = ["S-1"], test_type = Robustness, method = LowLevel, expect_crash = true)]
fn aborts() {
    std::process::abort();
}
