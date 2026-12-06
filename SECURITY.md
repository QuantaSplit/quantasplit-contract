# Security Policy

## Supported Scope

This repository contains the QuantaSplit Soroban contract source. The current implementation is an MVP and has not been independently audited. Do not deposit valuable assets or use it as production custody software.

## Reporting a Vulnerability

Report suspected vulnerabilities privately through GitHub's private vulnerability reporting for this repository. If unavailable, contact a QuantaSplit organization owner privately. Do not post unpatched exploit details publicly. Provide the affected commit, impact, and a minimal safe reproduction; never send seed phrases or private keys.

## Security Assumptions

- Policy owners authorize policy registration, deposits, and withdrawals. The configured agent signer authorizes each `pay_and_split` call.
- Token balances are tracked separately for each owner and token contract. The accounting assumes the token contract follows Stellar token semantics.
- Vendors are allow-listed per owner policy; service split configuration is controlled by the service vendor.
- Payment limits use token smallest units and a 24-hour interval from the policy's last reset timestamp.
- Soroban transaction atomicity is relied on for rollback if a recipient transfer fails.
- The gateway is responsible for replay prevention before granting off-chain access; an on-chain payment alone does not bind API access to a particular customer.

Use Testnet assets only until the contract has undergone an independent security review and the deployment configuration has been verified.