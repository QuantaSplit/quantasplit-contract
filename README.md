# QuantaSplit Soroban Contract

Soroban contract for registering agent spending policies and metered services, holding owner-scoped token deposits, and settling exact multi-recipient revenue splits.

## Features

- Agent policies bind an owner to an authorized signer, per-call cap, rolling 24-hour spend limit, and approved vendor addresses.
- Vendors register services with a token, price, and recipient shares totaling exactly 10,000 basis points.
- Owners deposit tokens into isolated contract vault balances and can withdraw their own unused balance.
- `pay_and_split` requires the policy signer, checks the service vendor allow-list and budget, then transfers from the owner's vault atomically.
- Split rounding remainder is assigned to the final recipient so distributed totals always equal the charge.
- Payment events include the service ID, owner, total charge, and call units.

## Build and test

Install Rust and the Stellar CLI, then run:

```sh
cargo test
stellar contract build
```

Deploy the generated WASM to Stellar Testnet using the Stellar CLI. Keep the deployed contract ID and method argument order aligned with the gateway and web console configuration.

## Contract methods

```text
register_agent_policy(owner, agent_signer, max_per_call, daily_limit, allowed_vendors)
register_service(vendor, service_id, price_per_call, token, splits)
deposit(owner, token_address, amount)
withdraw(owner, token_address, amount)
pay_and_split(agent_signer, owner, service_id, call_units)
get_agent_policy(owner)
get_service(service_id)
vault_balance(owner, token_address)
```

Prices, limits, deposits, and settlement amounts use the token's smallest units. The `deposit` call must be funded before an agent can spend from its owner-scoped vault. A service's token must match the token used to deposit funds.

## Security notes

The contract does not custody owner balances together: vault accounting is keyed by owner and token contract. Service vendor addresses must be included in the owner's policy allow-list. The gateway must still verify successful transactions and enforce replay protection before returning paid content.
