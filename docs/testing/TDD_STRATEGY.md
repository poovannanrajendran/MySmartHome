# Testing

Run focused tests before and after implementation, then:

```sh
cargo fmt --all --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Use synthetic inputs, virtual timestamps and isolated state. Add property tests for energy and time boundaries, real isolated PostgreSQL integration tests, adapter contracts, authenticated API tests and dashboard end-to-end checks as those components arrive. Run nextest, llvm-cov, dependency and secret scanning as CI tooling is introduced. Coverage targets are 90% for domain calculations and 80% overall. Hardware runs require explicit authorisation and are read-only.
