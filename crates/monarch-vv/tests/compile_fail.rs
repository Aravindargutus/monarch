//! Compile-time rejection cases (TOR §4). Each `.stderr` must cite the
//! requirement that names the case; `scripts/tor.py cases` checks this.

#[test]
fn compile_fail() {
    trybuild::TestCases::new().compile_fail("tests/compile_fail/*.rs");
}
