use crate::types::{
    prepaid_gas_for_claim_unstaked, prepaid_gas_for_delegate,
    prepaid_gas_for_process_claims_withdraw, prepaid_gas_for_repay_loan,
    prepaid_gas_for_request_liquidity, prepaid_gas_for_undelegate, ProcessingState,
    GAS_FOR_CALLBACK, GAS_FOR_DEPOSIT_AND_STAKE, GAS_FOR_UNSTAKE, MAX_ACTIVE_VALIDATORS,
};
use crate::unit::test_utils::{get_context, new_test_vault, owner};
use near_sdk::mock::{MockAction, Receipt};
use near_sdk::test_utils::{get_created_receipts, VMContextBuilder};
use near_sdk::{testing_env, AccountId, Gas, NearToken};

fn context_with_gas(prepaid: Gas) -> near_sdk::VMContext {
    let mut builder = VMContextBuilder::new();
    builder
        .predecessor_account_id(owner())
        .account_balance(NearToken::from_near(10))
        .attached_deposit(NearToken::from_yoctonear(1))
        .prepaid_gas(prepaid);
    builder.build()
}

fn function_call_gas(receipts: &[Receipt], method: &str) -> Option<Gas> {
    let needle = method.as_bytes();
    receipts.iter().find_map(|receipt| {
        receipt.actions.iter().find_map(|action| match action {
            MockAction::FunctionCallWeight {
                method_name,
                prepaid_gas,
                ..
            } if method_name == needle => Some(*prepaid_gas),
            _ => None,
        })
    })
}

#[test]
#[should_panic(expected = "Insufficient prepaid gas")]
fn delegate_rejects_under_gassed_call_before_lock() {
    testing_env!(context_with_gas(Gas::from_tgas(10)));
    let mut vault = new_test_vault(owner(), 0);
    vault.delegate(
        "validator.poolv1.near".parse().unwrap(),
        NearToken::from_near(1),
    );
}

#[test]
fn delegate_under_gassed_call_leaves_lock_idle() {
    testing_env!(context_with_gas(Gas::from_tgas(10)));
    let mut vault = new_test_vault(owner(), 0);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        vault.delegate(
            "validator.poolv1.near".parse().unwrap(),
            NearToken::from_near(1),
        );
    }));
    assert!(panicked.is_err());
    assert_eq!(vault.processing_state, ProcessingState::Idle);
}

#[test]
fn delegate_reserves_measured_pool_and_callback_gas() {
    testing_env!(get_context(
        owner(),
        NearToken::from_near(10),
        Some(NearToken::from_yoctonear(1)),
    ));
    let mut vault = new_test_vault(owner(), 0);
    let _ = vault.delegate(
        "validator.poolv1.near".parse().unwrap(),
        NearToken::from_near(1),
    );
    let receipts = get_created_receipts();
    let pool_gas = function_call_gas(&receipts, "deposit_and_stake").expect("pool call");
    let callback_gas = function_call_gas(&receipts, "on_deposit_and_stake").expect("callback");
    assert!(
        pool_gas >= GAS_FOR_DEPOSIT_AND_STAKE,
        "static reservation must be present even if leftover gas is also attached"
    );
    assert!(callback_gas >= GAS_FOR_CALLBACK);
    assert_eq!(prepaid_gas_for_delegate(), Gas::from_tgas(5 + 35 + 5));
}

#[test]
fn undelegate_callback_reservation_covers_follow_up_view() {
    testing_env!(get_context(
        owner(),
        NearToken::from_near(10),
        Some(NearToken::from_yoctonear(1)),
    ));
    let mut vault = new_test_vault(owner(), 0);
    let validator: AccountId = "validator.poolv1.near".parse().unwrap();
    vault.active_validators.insert(&validator);
    let _ = vault.undelegate(validator, NearToken::from_near(1));
    let receipts = get_created_receipts();
    let unstake_gas = function_call_gas(&receipts, "unstake").expect("unstake");
    let callback_gas = function_call_gas(&receipts, "on_unstake_complete").expect("callback");
    assert!(unstake_gas >= GAS_FOR_UNSTAKE);
    assert!(callback_gas >= crate::types::gas_for_on_unstake_complete());
}

#[test]
fn recommended_prepaid_values_are_below_300_tgas() {
    assert!(prepaid_gas_for_delegate().as_tgas() < 300);
    assert!(prepaid_gas_for_undelegate().as_tgas() < 300);
    assert!(prepaid_gas_for_claim_unstaked().as_tgas() < 300);
    assert!(prepaid_gas_for_request_liquidity(MAX_ACTIVE_VALIDATORS).as_tgas() < 300);
    assert!(prepaid_gas_for_repay_loan().as_tgas() < 300);
    assert!(
        prepaid_gas_for_process_claims_withdraw(MAX_ACTIVE_VALIDATORS, MAX_ACTIVE_VALIDATORS)
            .as_tgas()
            <= 230
    );
}
