//! `monarch --target-image IMAGE --target-runner 'COMMAND {image}' ...`
//!
//! A Monarch host executable with no tests of its own. With `--target-runner`
//! it takes the tests from the target image (TOR-MON-272).

fn main() {
    monarch_runner::main()
}
