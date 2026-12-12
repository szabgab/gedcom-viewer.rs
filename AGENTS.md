
## General

When updating the application only do what I asked. Do not add extra key-bindings. Ask me if you feel there is a need for another key-binding.

## Tests

Every time we change feeature to the application also update the tests.

When refactoring the application code, do NOT change the tests.


## Update the specification

* Every time we make changes to the application also update the files in the `spec/` folder.
* Instead of long rows use list items to make it easier to see what changed when the specification is updated.

## Instructions

Run `cargo fmt`, `cargo test`, `cargo clippy --all-targets -- -D clippy::cognitive_complexity -D warnings` (configured in `clippy.toml` to fail if any function in `src/` has a cognitive complexity of 70 or more), and `cargo tarpaulin --engine llvm --all-targets --fail-under 100.0 --out Stdout` after every change.


