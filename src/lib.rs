#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, Env,
    Symbol, Vec,
};

const DAY_SECONDS: u64 = 86_400;
const BASIS_POINTS: i128 = 10_000;

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentPolicy {
    pub owner: Address,
    pub agent_signer: Address,
    pub max_per_call: i128,
    pub daily_limit: i128,
    pub spent_today: i128,
    pub last_reset_timestamp: u64,
    pub allowed_vendors: Vec<Address>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SplitRecipient {
    pub address: Address,
    pub bps: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServiceConfig {
    pub service_id: Symbol,
    pub vendor: Address,
    pub price_per_call: i128,
    pub token: Address,
    pub splits: Vec<SplitRecipient>,
}

#[contractevent(topics = ["payment_split"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaymentSplitEvent {
    #[topic]
    pub service_id: Symbol,
    #[topic]
    pub owner: Address,
    pub total_cost: i128,
    pub call_units: u32,
}

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum QuantaSplitError {
    InvalidLimit = 1,
    InvalidAmount = 2,
    InvalidSplit = 3,
    PolicyNotFound = 4,
    ServiceNotFound = 5,
    UnauthorizedSigner = 6,
    VendorNotAllowed = 7,
    PerCallLimitExceeded = 8,
    DailyLimitExceeded = 9,
    InsufficientVaultBalance = 10,
    ArithmeticOverflow = 11,
    InvalidRecipient = 12,
    TokenMismatch = 13,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Agent(Address),
    Service(Symbol),
    Vault(Address, Address),
}

#[contract]
pub struct QuantaSplit;

#[contractimpl]
impl QuantaSplit {
    pub fn register_agent_policy(
        env: Env,
        owner: Address,
        agent_signer: Address,
        max_per_call: i128,
        daily_limit: i128,
        allowed_vendors: Vec<Address>,
    ) -> Result<(), QuantaSplitError> {
        owner.require_auth();
        if max_per_call <= 0 || daily_limit <= 0 || max_per_call > daily_limit {
            return Err(QuantaSplitError::InvalidLimit);
        }

        let policy = AgentPolicy {
            owner: owner.clone(),
            agent_signer,
            max_per_call,
            daily_limit,
            spent_today: 0,
            last_reset_timestamp: env.ledger().timestamp(),
            allowed_vendors,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Agent(owner), &policy);
        Ok(())
    }

    pub fn register_service(
        env: Env,
        vendor: Address,
        service_id: Symbol,
        price_per_call: i128,
        token: Address,
        splits: Vec<SplitRecipient>,
    ) -> Result<(), QuantaSplitError> {
        vendor.require_auth();
        if price_per_call <= 0 || splits.is_empty() {
            return Err(QuantaSplitError::InvalidAmount);
        }

        let mut total_bps: u32 = 0;
        for split in splits.iter() {
            if split.bps == 0 {
                return Err(QuantaSplitError::InvalidSplit);
            }
            total_bps = total_bps
                .checked_add(split.bps)
                .ok_or(QuantaSplitError::InvalidSplit)?;
        }
        if total_bps != BASIS_POINTS as u32 {
            return Err(QuantaSplitError::InvalidSplit);
        }

        let config = ServiceConfig {
            service_id: service_id.clone(),
            vendor,
            price_per_call,
            token,
            splits,
        };
        env.storage()
            .persistent()
            .set(&DataKey::Service(service_id), &config);
        Ok(())
    }

    pub fn deposit(
        env: Env,
        owner: Address,
        token_address: Address,
        amount: i128,
    ) -> Result<(), QuantaSplitError> {
        owner.require_auth();
        if amount <= 0 {
            return Err(QuantaSplitError::InvalidAmount);
        }

        let token_client = token::Client::new(&env, &token_address);
        token_client.transfer(&owner, &env.current_contract_address(), &amount);
        let key = DataKey::Vault(owner.clone(), token_address);
        let current: i128 = env.storage().persistent().get(&key).unwrap_or(0);
        let updated = current
            .checked_add(amount)
            .ok_or(QuantaSplitError::ArithmeticOverflow)?;
        env.storage().persistent().set(&key, &updated);
        Ok(())
    }

    pub fn withdraw(
        env: Env,
        owner: Address,
        token_address: Address,
        amount: i128,
    ) -> Result<(), QuantaSplitError> {
        owner.require_auth();
        if amount <= 0 {
            return Err(QuantaSplitError::InvalidAmount);
        }
        let key = DataKey::Vault(owner.clone(), token_address.clone());
        let current: i128 = env.storage().persistent().get(&key).unwrap_or(0);
        if amount > current {
            return Err(QuantaSplitError::InsufficientVaultBalance);
        }
        env.storage().persistent().set(&key, &(current - amount));
        token::Client::new(&env, &token_address).transfer(
            &env.current_contract_address(),
            &owner,
            &amount,
        );
        Ok(())
    }

    pub fn pay_and_split(
        env: Env,
        agent_signer: Address,
        owner: Address,
        service_id: Symbol,
        call_units: u32,
    ) -> Result<i128, QuantaSplitError> {
        agent_signer.require_auth();
        if call_units == 0 {
            return Err(QuantaSplitError::InvalidAmount);
        }

        let policy_key = DataKey::Agent(owner.clone());
        let mut policy: AgentPolicy = env
            .storage()
            .persistent()
            .get(&policy_key)
            .ok_or(QuantaSplitError::PolicyNotFound)?;
        if policy.agent_signer != agent_signer {
            return Err(QuantaSplitError::UnauthorizedSigner);
        }

        let service: ServiceConfig = env
            .storage()
            .persistent()
            .get(&DataKey::Service(service_id.clone()))
            .ok_or(QuantaSplitError::ServiceNotFound)?;
        if !policy.allowed_vendors.iter().any(|address| address == service.vendor) {
            return Err(QuantaSplitError::VendorNotAllowed);
        }

        let total_cost = service
            .price_per_call
            .checked_mul(call_units as i128)
            .ok_or(QuantaSplitError::ArithmeticOverflow)?;
        if total_cost > policy.max_per_call {
            return Err(QuantaSplitError::PerCallLimitExceeded);
        }

        let now = env.ledger().timestamp();
        if now.saturating_sub(policy.last_reset_timestamp) >= DAY_SECONDS {
            policy.spent_today = 0;
            policy.last_reset_timestamp = now;
        }
        let updated_spend = policy
            .spent_today
            .checked_add(total_cost)
            .ok_or(QuantaSplitError::ArithmeticOverflow)?;
        if updated_spend > policy.daily_limit {
            return Err(QuantaSplitError::DailyLimitExceeded);
        }

        let vault_key = DataKey::Vault(owner.clone(), service.token.clone());
        let vault_balance: i128 = env.storage().persistent().get(&vault_key).unwrap_or(0);
        if total_cost > vault_balance {
            return Err(QuantaSplitError::InsufficientVaultBalance);
        }

        let mut distributed = 0_i128;
        let split_count = service.splits.len() as usize;
        let token_client = token::Client::new(&env, &service.token);
        for (index, split) in service.splits.iter().enumerate() {
            let amount = if index + 1 == split_count {
                total_cost - distributed
            } else {
                total_cost
                    .checked_mul(split.bps as i128)
                    .ok_or(QuantaSplitError::ArithmeticOverflow)?
                    / BASIS_POINTS
            };
            distributed = distributed
                .checked_add(amount)
                .ok_or(QuantaSplitError::ArithmeticOverflow)?;
            if amount > 0 {
                token_client.transfer(
                    &env.current_contract_address(),
                    &split.address,
                    &amount,
                );
            }
        }

        env.storage()
            .persistent()
            .set(&vault_key, &(vault_balance - total_cost));
        policy.spent_today = updated_spend;
        env.storage().persistent().set(&policy_key, &policy);
        PaymentSplitEvent {
            service_id,
            owner,
            total_cost,
            call_units,
        }
        .publish(&env);
        Ok(total_cost)
    }

    pub fn get_agent_policy(env: Env, owner: Address) -> Option<AgentPolicy> {
        env.storage().persistent().get(&DataKey::Agent(owner))
    }

    pub fn get_service(env: Env, service_id: Symbol) -> Option<ServiceConfig> {
        env.storage()
            .persistent()
            .get(&DataKey::Service(service_id))
    }

    pub fn vault_balance(env: Env, owner: Address, token_address: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::Vault(owner, token_address))
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod test;