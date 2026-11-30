use monarch_test::prelude::*;

struct F;
impl Fixture for F {
    fn set_up() -> Self {
        F
    }
}

#[monarch_test(req = ["R-1"], test_type = Normal, method = LowLevel, fixture = F)]
fn t(_f: &F) {}

fn main() {}
