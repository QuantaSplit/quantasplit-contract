# Contributing to QuantaSplit Contract

Smart-contract changes can affect custody, authorization, and token settlement. Keep changes narrowly scoped and explain their security and storage implications.

## Development

Requirements: Rust/Cargo and Stellar CLI 30 or newer for contract builds.

```sh
cargo fmt --check
cargo test
stellar contract build
```

Add tests for successful transfers and failure/rollback paths whenever changing authorization, budget accounting, vault storage, or split calculation. Exercise integer boundary and rounding cases for changes to amounts or basis-point math.

## Pull Requests

- Describe authorization requirements and any public interface or storage changes.
- Include test results and note any required migration or redeployment steps.
- Keep contract logic `no_std` compatible and use checked arithmetic for amounts and limits.
- Do not change token-transfer sources or withdraw rules without explaining the custody impact.
- Do not commit local secrets, generated `target/` output, or Testnet account credentials.

## Reporting Issues

Do not disclose a suspected contract vulnerability in a public issue before maintainers can investigate. Use the private process in `SECURITY.md`; include affected commits and safe reproduction details, but never include seed phrases or private keys.