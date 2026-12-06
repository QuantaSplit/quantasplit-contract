use super::{QuantaSplit, QuantaSplitClient, QuantaSplitError, SplitRecipient};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token, Address, Env, Symbol, Vec,
};

fn setup() -> (Env, Address, Address, Address, Address, Address, QuantaSplitClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let owner = Address::generate(&env);
    let signer = Address::generate(&env);
    let vendor = Address::generate(&env);
    let first = Address::generate(&env);
    let second = Address::generate(&env);
    let third = Address::generate(&env);
    let token_admin = Address::generate(&env);
    let token_id = env.register_stellar_asset_contract_v2(token_admin);
    let token_address = token_id.address();
    let contract_id = env.register(QuantaSplit, ());
    let contract = QuantaSplitClient::new(&env, &contract_id);
    let asset = token::StellarAssetClient::new(&env, &token_address);
    asset.mint(&owner, &1_000_000);

    let vendors = Vec::from_array(&env, [vendor.clone()]);
    contract.register_agent_policy(&owner, &signer, &100_000, &150_000, &vendors);
    let splits = Vec::from_array(
        &env,
        [
            SplitRecipient {
                address: first.clone(),
                bps: 7_000,
            },
            SplitRecipient {
                address: second.clone(),
                bps: 2_000,
            },
            SplitRecipient {
                address: third.clone(),
                bps: 1_000,
            },
        ],
    );
    let service_id = Symbol::new(&env, "alpha_signal");
    contract.register_service(&vendor, &service_id, &10_000, &token_address, &splits);
    contract.deposit(&owner, &token_address, &500_000);

    (
        env,
        owner,
        signer,
        vendor,
        first,
        second,
        contract,
    )
}

#[test]
fn successful_payment_splits_exact_amount_and_updates_policy_spend() {
    let (env, owner, signer, _vendor, first, second, contract) = setup();
    let service_id = Symbol::new(&env, "alpha_signal");
    let service = contract.get_service(&service_id).unwrap();
    let third = service.splits.get(2).unwrap().address;
    let token_client = token::Client::new(&env, &service.token);

    let total = contract.pay_and_split(&signer, &owner, &service_id, &1);

    assert_eq!(total, 10_000);
    assert_eq!(token_client.balance(&first), 7_000);
    assert_eq!(token_client.balance(&second), 2_000);
    assert_eq!(token_client.balance(&third), 1_000);
    assert_eq!(contract.vault_balance(&owner, &service.token), 490_000);
    assert_eq!(contract.get_agent_policy(&owner).unwrap().spent_today, 10_000);
}

#[test]
fn split_rounding_remainder_is_paid_without_dust() {
    let (env, owner, signer, _vendor, first, second, contract) = setup();
    let service_id = Symbol::new(&env, "alpha_signal");
    let config = contract.get_service(&service_id).unwrap();
    let vendor = config.vendor;
    let token_address = config.token;
    let recipients = config.splits;
    contract.register_service(&vendor, &service_id, &10_001, &token_address, &recipients);
    let third = recipients.get(2).unwrap().address;
    let token_client = token::Client::new(&env, &token_address);

    contract.pay_and_split(&signer, &owner, &service_id, &1);

    let sum = token_client.balance(&first) + token_client.balance(&second) + token_client.balance(&third);
    assert_eq!(sum, 10_001);
    assert_eq!(token_client.balance(&first), 7_000);
    assert_eq!(token_client.balance(&second), 2_000);
    assert_eq!(token_client.balance(&third), 1_001);
}

#[test]
fn payment_rejects_per_call_and_daily_limit_excess() {
    let (env, owner, signer, _vendor, _first, _second, contract) = setup();
    let service_id = Symbol::new(&env, "alpha_signal");

    assert_eq!(
        contract.try_pay_and_split(&signer, &owner, &service_id, &11),
        Err(Ok(QuantaSplitError::PerCallLimitExceeded))
    );

    contract.pay_and_split(&signer, &owner, &service_id, &10);
    assert_eq!(
        contract.try_pay_and_split(&signer, &owner, &service_id, &10),
        Err(Ok(QuantaSplitError::DailyLimitExceeded))
    );
}

#[test]
fn daily_allowance_resets_after_a_day() {
    let (env, owner, signer, _vendor, _first, _second, contract) = setup();
    let service_id = Symbol::new(&env, "alpha_signal");
    contract.pay_and_split(&signer, &owner, &service_id, &10);
    env.ledger().with_mut(|ledger| ledger.timestamp += 86_401);

    assert_eq!(contract.pay_and_split(&signer, &owner, &service_id, &10), 100_000);
    let policy = contract.get_agent_policy(&owner).unwrap();
    assert_eq!(policy.spent_today, 100_000);
    assert_eq!(policy.last_reset_timestamp, env.ledger().timestamp());
}

#[test]
fn unapproved_vendor_is_rejected() {
    let (env, owner, signer, _vendor, _first, _second, contract) = setup();
    let service_id = Symbol::new(&env, "alpha_signal");
    let policy = contract.get_agent_policy(&owner).unwrap();
    let other_owner = Address::generate(&env);
    let empty_vendors: Vec<Address> = Vec::new(&env);
    contract.register_agent_policy(
        &other_owner,
        &signer,
        &policy.max_per_call,
        &policy.daily_limit,
        &empty_vendors,
    );

    assert_eq!(
        contract.try_pay_and_split(&signer, &other_owner, &service_id, &1),
        Err(Ok(QuantaSplitError::VendorNotAllowed))
    );
}

#[test]
fn service_rejects_invalid_basis_point_totals() {
    let env = Env::default();
    env.mock_all_auths();
    let vendor = Address::generate(&env);
    let recipient = Address::generate(&env);
    let token = Address::generate(&env);
    let contract_id = env.register(QuantaSplit, ());
    let contract = QuantaSplitClient::new(&env, &contract_id);
    let splits = Vec::from_array(
        &env,
        [SplitRecipient {
            address: recipient,
            bps: 9_999,
        }],
    );

    assert_eq!(
        contract.try_register_service(
            &vendor,
            &Symbol::new(&env, "invalid"),
            &1,
            &token,
            &splits
        ),
        Err(Ok(QuantaSplitError::InvalidSplit))
    );
}