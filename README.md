# QuantaSplit Soroban Contract

Soroban contract for policy-controlled agent spending, service pricing, owner-scoped token vaults, and atomic multi-recipient settlement. Amounts are denominated in the token's smallest unit.

## Security and Settlement Model

- The owner authorizes policy registration, deposits, and withdrawals.
- A policy binds one owner to an `agent_signer`, `max_per_call`, `daily_limit`, and vendor allow-list.
- A vendor authorizes service registration. Every service split must total exactly 10,000 basis points.
- `pay_and_split` requires the configured agent signer, checks the service vendor against the policy, applies the per-call and rolling 24-hour limits, and spends only from that owner's vault for the service token.
- Token transfers and storage changes execute in one Soroban invocation. A failed transfer aborts the transaction and reverts its state changes.
- Integer division may leave a rounding remainder; it is added to the final recipient so the total distributed equals the exact charge.

The daily counter resets after 86,400 seconds from its last reset timestamp; it is a rolling interval, not a calendar-day boundary.

## Public Contract Interface

| Method | Authorization | Purpose |
| --- | --- | --- |
| `register_agent_policy(owner, agent_signer, max_per_call, daily_limit, allowed_vendors)` | `owner` | Create or replace an owner's agent policy |
| `register_service(vendor, service_id, price_per_call, token, splits)` | `vendor` | Register service pricing and recipient shares |
| `deposit(owner, token_address, amount)` | `owner` | Transfer tokens into the owner's vault |
| `withdraw(owner, token_address, amount)` | `owner` | Withdraw available tokens from that vault |
| `pay_and_split(agent_signer, owner, service_id, call_units)` | `agent_signer` | Validate policy, charge the vault, and settle recipients |
| `get_agent_policy(owner)` | None | Read policy and current spend counter |
| `get_service(service_id)` | None | Read service terms and recipient splits |
| `vault_balance(owner, token_address)` | None | Read the owner's accounted vault balance |

`PaymentSplitEvent` publishes service ID and owner as topics, with total cost and call units in its data. The gateway is responsible for transaction-level replay protection before releasing an off-chain response.

## Build, Test, and Deploy

Requirements: Rust/Cargo and Stellar CLI 30 or newer.

```sh
cargo test
stellar contract build
```

The tests cover exact 70/20/10 settlement, rounding remainder, per-call and daily limits, the 24-hour reset, invalid basis-point totals, and vendor allow-list rejection. `stellar contract build` applies the contract-spec processing required by Soroban SDK 30. Deploy the resulting WASM to Testnet using the Stellar CLI and configure the resulting contract ID in both the gateway and web app.

## Operational Notes

Service prices, policy limits, deposits, and payment amounts use the token's smallest unit. An owner must deposit the same token configured by the service before making a payment. Friendbot only funds native XLM; it does not issue arbitrary assets. Review the method authorization and vault accounting before changing contract storage or token-transfer behavior.

See [CONTRIBUTING.md](CONTRIBUTING.md) for tests and [SECURITY.md](SECURITY.md) for disclosure guidance.
