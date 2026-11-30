# Monarch

Monarch is a Rust test harness designed to support DO-178C verification. It
associates tests with requirement identifiers and records test outcomes in
JSON Lines, with optional JUnit XML output.

- **Host tests** run in separate child processes with timeouts.
- **Target tests** use an agent for embedded systems and a host runner to collect results.
- **Traceability** links tests, requirements, and recorded outcomes.

## Build and test

From a checkout, use the Rust toolchain pinned in `rust-toolchain.toml`:

```sh
cargo build --locked
cargo run --locked -p monarch-cli -- --help
```

The full verification suite also uses `cargo-nextest`, `qemu-system-aarch64`,
and the `aarch64-unknown-none-softfloat` Rust target.

```sh
cargo test --locked --workspace
```

See the [Tool Operational Requirements](docs/qualification/TOR.md) for supported
behavior and operating constraints, and the
[DO-330 assessment](docs/qualification/DO-330-assessment.md) for qualification
status and remaining work.

Report vulnerabilities through the [security policy](SECURITY.md).
Monarch is available under either the [MIT license](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE).
