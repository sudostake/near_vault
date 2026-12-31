#![cfg(feature = "integration-test")]

#[path = "test_utils.rs"]
mod test_utils;

use anyhow::Result;
use near_sdk::{json_types::U128, Gas, NearToken};
use near_vault::types::{prepaid_gas_for_delegate, prepaid_gas_for_process_claims_withdraw};
use serde_json::json;
use test_utils::{
    create_named_test_validator, initialize_test_token, initialize_test_vault_on_sub_account,
    make_apply_counter_offer_msg, register_account_with_token, setup_sandbox_and_accounts,
    VaultViewState, MAX_ACTIVE_VALIDATORS, MAX_COUNTER_OFFERS, VAULT_CALL_GAS,
};

#[tokio::test]
async fn under_gassed_delegate_fails_before_lock() -> Result<()> {
    let (worker, root, _lender) = setup_sandbox_and_accounts().await?;
    let validator = create_named_test_validator(&worker, &root, "validator").await?;
    let vault = initialize_test_vault_on_sub_account(&root).await?.contract;

    let required = prepaid_gas_for_delegate();
    let too_little = Gas::from_gas(required.as_gas().saturating_sub(1));

    let result = root
        .call(vault.id(), "delegate")
        .args_json(json!({
            "validator": validator.id(),
            "amount": NearToken::from_near(1)
        }))
        .deposit(NearToken::from_yoctonear(1))
        .gas(too_little)
        .transact()
        .await?;

    assert!(
        result.is_failure(),
        "under-gassed delegate must fail: {:?}",
        result.receipt_failures()
    );
    let failure = format!("{:?}", result.receipt_failures());
    assert!(
        failure.contains("Insufficient prepaid gas"),
        "expected prepaid-gas guard message, got {failure}"
    );

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    assert!(
        state.active_validators.is_empty(),
        "failed delegate must not record a validator"
    );

    // A follow-up well-gassed call must succeed, proving the lock was never taken.
    root.call(vault.id(), "delegate")
        .args_json(json!({
            "validator": validator.id(),
            "amount": NearToken::from_near(1)
        }))
        .deposit(NearToken::from_yoctonear(1))
        .gas(VAULT_CALL_GAS)
        .transact()
        .await?
        .into_result()?;

    Ok(())
}

#[tokio::test]
async fn worst_case_paths_succeed_at_max_with_300_tgas() -> Result<()> {
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let token = initialize_test_token(&root).await?;
    let vault = initialize_test_vault_on_sub_account(&root).await?.contract;
    register_account_with_token(&root, &token, vault.id()).await?;
    register_account_with_token(&root, &token, lender.id()).await?;
    root.call(token.id(), "ft_transfer")
        .args_json(json!({
            "receiver_id": lender.id(),
            "amount": "10000000"
        }))
        .deposit(NearToken::from_yoctonear(1))
        .transact()
        .await?
        .into_result()?;

    let mut validators = Vec::new();
    for i in 0..MAX_ACTIVE_VALIDATORS {
        let validator = create_named_test_validator(&worker, &root, &format!("val{i}")).await?;
        root.call(vault.id(), "delegate")
            .args_json(json!({
                "validator": validator.id(),
                "amount": NearToken::from_near(4)
            }))
            .deposit(NearToken::from_yoctonear(1))
            .gas(VAULT_CALL_GAS)
            .transact()
            .await?
            .into_result()?;
        validators.push(validator);
    }
    worker.fast_forward(1).await?;

    root.call(vault.id(), "request_liquidity")
        .args_json(json!({
            "token": token.id(),
            "amount": U128(1_000_000),
            "interest": U128(100_000),
            "collateral": NearToken::from_near(7),
            "duration": 86400
        }))
        .deposit(NearToken::from_yoctonear(1))
        .gas(VAULT_CALL_GAS)
        .transact()
        .await?
        .into_result()?;

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    let request = state.liquidity_request.expect("request");
    let msg = make_apply_counter_offer_msg(&request);

    let mut proposers = Vec::new();
    for i in 0..MAX_COUNTER_OFFERS {
        let proposer = root
            .create_subaccount(&format!("offer{i}"))
            .initial_balance(NearToken::from_near(2))
            .transact()
            .await?
            .into_result()?;
        register_account_with_token(&root, &token, proposer.id()).await?;
        root.call(token.id(), "ft_transfer")
            .args_json(json!({
                "receiver_id": proposer.id(),
                "amount": "2000000"
            }))
            .deposit(NearToken::from_yoctonear(1))
            .transact()
            .await?
            .into_result()?;
        let amount = 100_000 + (i as u128) * 10_000;
        proposer
            .call(token.id(), "ft_transfer_call")
            .args_json(json!({
                "receiver_id": vault.id(),
                "amount": amount.to_string(),
                "msg": msg
            }))
            .deposit(NearToken::from_yoctonear(1))
            .gas(VAULT_CALL_GAS)
            .transact()
            .await?
            .into_result()?;
        proposers.push((proposer, amount));
    }

    // Accept the best offer so MAX-1 losers are refunded in one batch.
    let (best, best_amount) = proposers.last().cloned().expect("offers");
    root.call(vault.id(), "accept_counter_offer")
        .args_json(json!({
            "proposer_id": best.id(),
            "amount": U128(best_amount)
        }))
        .deposit(NearToken::from_yoctonear(1))
        .gas(VAULT_CALL_GAS)
        .transact()
        .await?
        .into_result()?;

    vault
        .call("set_accepted_offer_timestamp")
        .args_json(json!({ "timestamp": 1_000_000_000u64 }))
        .transact()
        .await?
        .into_result()?;

    let available: U128 = vault.view("view_available_balance").await?.json()?;
    if available.0 > 0 {
        root.call(vault.id(), "withdraw_balance")
            .args_json(json!({
                "token_address": serde_json::Value::Null,
                "amount": available.0.to_string(),
                "to": root.id()
            }))
            .deposit(NearToken::from_yoctonear(1))
            .gas(VAULT_CALL_GAS)
            .transact()
            .await?
            .into_result()?;
    }

    let first = lender
        .call(vault.id(), "process_claims")
        .deposit(NearToken::from_yoctonear(1))
        .gas(VAULT_CALL_GAS)
        .transact()
        .await?
        .into_result()?;
    assert!(
        first
            .logs()
            .iter()
            .any(|log| log.contains("unstake_recorded")),
        "first process_claims at MAX validators should unstake; logs: {:?}",
        first.logs()
    );

    worker.fast_forward(5 * 500).await?;

    let reserved = prepaid_gas_for_process_claims_withdraw(
        MAX_ACTIVE_VALIDATORS as u64,
        MAX_ACTIVE_VALIDATORS as u64,
    );
    assert!(reserved.as_tgas() <= 300);

    let second = lender
        .call(vault.id(), "process_claims")
        .deposit(NearToken::from_yoctonear(1))
        .gas(VAULT_CALL_GAS)
        .transact()
        .await?
        .into_result()?;
    assert!(
        second.logs().iter().any(|log| {
            log.contains("lender_payout_succeeded") || log.contains("liquidation_complete")
        }),
        "matured claim path at MAX should pay the lender; logs: {:?}",
        second.logs()
    );

    Ok(())
}
