#![cfg(feature = "integration-test")]

use anyhow::Result;
use common::{
    create_named_test_validator, request_and_accept_liquidity, setup_contracts,
    setup_sandbox_and_accounts, UnstakeEntry, VaultViewState, VAULT_CALL_GAS,
};
use near_sdk::{json_types::U128, NearToken};
use near_vault::types::NUM_EPOCHS_TO_UNLOCK;
use near_workspaces::result::ExecutionFinalResult;
use near_workspaces::{network::Sandbox, Account, Contract, Worker};
use serde_json::json;

mod common;

use near_vault::types::YOCTO_PER_NEAR;

const BLOCKS_PER_EPOCH: u64 = 500;
const MATURITY_PADDING_EPOCHS: u64 = 5;
const PAST_TIMESTAMP: u64 = 1_000_000_000;

mod helpers {
    use super::*;

    pub async fn delegate(
        root: &Account,
        vault: &Contract,
        validator: &Contract,
        amount: NearToken,
    ) -> Result<()> {
        root.call(vault.id(), "delegate")
            .args_json(json!({ "validator": validator.id(), "amount": amount }))
            .deposit(NearToken::from_yoctonear(1))
            .gas(VAULT_CALL_GAS)
            .transact()
            .await?
            .into_result()?;
        Ok(())
    }

    pub async fn undelegate(
        root: &Account,
        vault: &Contract,
        validator: &Contract,
        amount: NearToken,
    ) -> Result<()> {
        root.call(vault.id(), "undelegate")
            .args_json(json!({ "validator": validator.id(), "amount": amount }))
            .deposit(NearToken::from_yoctonear(1))
            .gas(VAULT_CALL_GAS)
            .transact()
            .await?
            .into_result()?;
        Ok(())
    }

    pub async fn withdraw_near(root: &Account, vault: &Contract, amount: u128) -> Result<()> {
        if amount == 0 {
            return Ok(());
        }

        root.call(vault.id(), "withdraw_balance")
            .args_json(json!({
                "token_address": null,
                "amount": amount.to_string(),
                "to": root.id()
            }))
            .deposit(NearToken::from_yoctonear(1))
            .gas(VAULT_CALL_GAS)
            .transact()
            .await?
            .into_result()?;
        Ok(())
    }

    pub async fn available_balance(vault: &Contract) -> Result<u128> {
        let balance: U128 = vault.view("view_available_balance").await?.json()?;
        Ok(balance.0)
    }

    pub async fn fast_forward_epochs(worker: &Worker<Sandbox>, epochs: u64) -> Result<()> {
        if epochs == 0 {
            return Ok(());
        }
        worker.fast_forward(epochs * BLOCKS_PER_EPOCH).await?;
        Ok(())
    }

    pub async fn force_offer_expired(vault: &Contract) -> Result<()> {
        vault
            .call("set_accepted_offer_timestamp")
            .args_json(json!({ "timestamp": PAST_TIMESTAMP }))
            .transact()
            .await?
            .into_result()?;
        Ok(())
    }

    pub async fn process_claims(
        caller: &Account,
        vault: &Contract,
    ) -> Result<ExecutionFinalResult> {
        let result = caller
            .call(vault.id(), "process_claims")
            .deposit(NearToken::from_yoctonear(1))
            .gas(VAULT_CALL_GAS)
            .transact()
            .await?;
        Ok(result)
    }

    pub fn liquidated_amount(state: &VaultViewState) -> u128 {
        state
            .liquidation
            .as_ref()
            .and_then(|value| value.get("liquidated"))
            .and_then(|value| value.as_str())
            .map(|value| {
                value
                    .parse::<u128>()
                    .expect("liquidated should be a decimal string")
            })
            .unwrap_or(0)
    }

    pub fn find_unstake_entry<'a>(
        entries: &'a [(String, UnstakeEntry)],
        validator_id: &str,
    ) -> Option<&'a UnstakeEntry> {
        entries
            .iter()
            .find(|(id, _)| id == validator_id)
            .map(|(_, entry)| entry)
    }

    pub fn find_unstake_amount(
        entries: &[(String, UnstakeEntry)],
        validator_id: &str,
    ) -> Option<u128> {
        entries
            .iter()
            .find(|(id, _)| id == validator_id)
            .map(|(_, entry)| entry.amount)
    }
}

#[tokio::test]
async fn process_claims_transfers_entire_debt_when_balance_sufficient() -> Result<()> {
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator, token, vault) = setup_contracts(&worker, &root, &lender).await?;

    helpers::delegate(&root, &vault, &validator, NearToken::from_near(5)).await?;
    worker.fast_forward(1).await?;

    request_and_accept_liquidity(&root, &lender, &vault, &token).await?;
    helpers::force_offer_expired(&vault).await?;

    let result = helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;
    assert!(
        result
            .logs()
            .iter()
            .any(|log| log.contains(r#""event":"liquidation_complete""#)),
        "Expected liquidation_complete event; logs: {:#?}",
        result.logs()
    );

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    assert!(
        state.liquidity_request.is_none(),
        "Expected liquidity_request to be cleared"
    );
    assert!(
        state.accepted_offer.is_none(),
        "Expected accepted_offer to be cleared"
    );
    assert!(
        state.liquidation.is_none(),
        "Expected liquidation snapshot to be cleared"
    );

    Ok(())
}

#[tokio::test]
async fn process_claims_unstakes_full_shortfall_when_no_liquid_funds() -> Result<()> {
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator, token, vault) = setup_contracts(&worker, &root, &lender).await?;

    helpers::delegate(&root, &vault, &validator, NearToken::from_near(5)).await?;
    worker.fast_forward(1).await?;

    request_and_accept_liquidity(&root, &lender, &vault, &token).await?;

    let available = helpers::available_balance(&vault).await?;
    helpers::withdraw_near(&root, &vault, available).await?;

    helpers::force_offer_expired(&vault).await?;
    let result = helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;
    assert!(
        result
            .logs()
            .iter()
            .any(|log| log.contains("unstake_recorded")),
        "Expected unstake_recorded log; logs: {:#?}",
        result.logs()
    );

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    assert!(
        state.liquidity_request.is_some(),
        "Liquidity request should remain open after scheduling unstake"
    );
    assert!(
        state.accepted_offer.is_some(),
        "Accepted offer should remain until repayment completes"
    );

    let validator_id = validator.id().to_string();
    let scheduled = helpers::find_unstake_amount(&state.unstake_entries, &validator_id)
        .expect("Expected unstake entry for validator");
    assert_eq!(
        scheduled / YOCTO_PER_NEAR,
        5,
        "Expected approximately 5 NEAR scheduled to unstake"
    );
    assert!(
        state.active_validators.iter().all(|id| id != &validator_id),
        "Validator should be removed from active set when fully unstaked"
    );

    Ok(())
}

#[tokio::test]
async fn process_claims_combines_liquid_payout_with_unstake_when_partial_balance() -> Result<()> {
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator, token, vault) = setup_contracts(&worker, &root, &lender).await?;

    helpers::delegate(&root, &vault, &validator, NearToken::from_near(5)).await?;
    worker.fast_forward(1).await?;

    request_and_accept_liquidity(&root, &lender, &vault, &token).await?;

    let available = helpers::available_balance(&vault).await?;
    let keep = NearToken::from_near(2).as_yoctonear();
    helpers::withdraw_near(&root, &vault, available.saturating_sub(keep)).await?;

    helpers::force_offer_expired(&vault).await?;
    let result = helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;

    assert!(
        result
            .logs()
            .iter()
            .any(|log| log.contains(r#""event":"lender_payout_succeeded""#)),
        "Expected lender payout log; logs: {:#?}",
        result.logs()
    );

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    assert!(
        state.liquidity_request.is_some(),
        "Loan should remain active after partial repayment"
    );
    assert!(
        state.accepted_offer.is_some(),
        "Accepted offer should remain active after partial repayment"
    );

    let validator_id = validator.id().to_string();
    let scheduled = helpers::find_unstake_amount(&state.unstake_entries, &validator_id)
        .expect("Expected unstake entry for validator");
    let paid = helpers::liquidated_amount(&state);
    assert_eq!(
        paid + scheduled,
        5 * YOCTO_PER_NEAR,
        "Expected liquid payout plus scheduled unstake to equal the 5 NEAR collateral exactly, paid {paid}, scheduled {scheduled}"
    );

    let remaining = helpers::available_balance(&vault).await?;
    assert!(
        remaining < 10u128.pow(20),
        "Expected vault liquid balance to be drained after payout, found {}",
        remaining
    );

    Ok(())
}

#[tokio::test]
async fn process_claims_waits_for_maturing_unstake_when_deficit_already_inflight() -> Result<()> {
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator, token, vault) = setup_contracts(&worker, &root, &lender).await?;

    helpers::delegate(&root, &vault, &validator, NearToken::from_near(10)).await?;
    worker.fast_forward(1).await?;
    helpers::undelegate(&root, &vault, &validator, NearToken::from_near(5)).await?;

    request_and_accept_liquidity(&root, &lender, &vault, &token).await?;

    let available = helpers::available_balance(&vault).await?;
    helpers::withdraw_near(&root, &vault, available).await?;

    helpers::force_offer_expired(&vault).await?;
    let result = helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;
    assert!(
        result.logs().iter().any(|log| {
            log.contains(r#""event":"liquidation_progress""#)
                && log.contains(r#""reason":"NEAR unstaking""#)
        }),
        "Expected liquidation_progress waiting for NEAR unstaking; logs: {:#?}",
        result.logs()
    );

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    let validator_id = validator.id().to_string();
    let scheduled = helpers::find_unstake_amount(&state.unstake_entries, &validator_id)
        .expect("Expected maturing unstake entry");
    assert_eq!(
        scheduled / YOCTO_PER_NEAR,
        5,
        "Expected existing 5 NEAR unstake entry to remain in place"
    );
    assert!(
        state.liquidity_request.is_some() && state.accepted_offer.is_some(),
        "Loan should continue waiting on maturing stake"
    );

    Ok(())
}

#[tokio::test]
async fn process_claims_claims_matured_then_unstakes_remaining_shortfall() -> Result<()> {
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator, token, vault) = setup_contracts(&worker, &root, &lender).await?;

    helpers::delegate(&root, &vault, &validator, NearToken::from_near(8)).await?;
    worker.fast_forward(1).await?;
    helpers::undelegate(&root, &vault, &validator, NearToken::from_near(3)).await?;
    helpers::fast_forward_epochs(&worker, MATURITY_PADDING_EPOCHS).await?;

    request_and_accept_liquidity(&root, &lender, &vault, &token).await?;

    let available = helpers::available_balance(&vault).await?;
    helpers::withdraw_near(&root, &vault, available).await?;

    helpers::force_offer_expired(&vault).await?;
    let result = helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;
    assert!(
        result
            .logs()
            .iter()
            .any(|log| log.contains("unstake_recorded")),
        "Expected fallback unstake to be scheduled; logs: {:#?}",
        result.logs()
    );
    assert!(
        result
            .logs()
            .iter()
            .any(|log| log.contains(r#""event":"lender_payout_succeeded""#)),
        "Expected lender payout log; logs: {:#?}",
        result.logs()
    );

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    let validator_id = validator.id().to_string();
    let scheduled = helpers::find_unstake_amount(&state.unstake_entries, &validator_id)
        .expect("Expected new unstake entry for remaining shortfall");
    assert!(
        (YOCTO_PER_NEAR..=3 * YOCTO_PER_NEAR).contains(&scheduled),
        "Expected remaining unstake between 1 and 3 NEAR, got {} yocto",
        scheduled
    );
    assert!(
        state.liquidity_request.is_some() && state.accepted_offer.is_some(),
        "Loan should remain active until remaining unstake settles"
    );

    Ok(())
}

#[tokio::test]
async fn process_claims_claims_matured_balance_and_completes_liquidation() -> Result<()> {
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator, token, vault) = setup_contracts(&worker, &root, &lender).await?;

    helpers::delegate(&root, &vault, &validator, NearToken::from_near(10)).await?;
    worker.fast_forward(1).await?;
    helpers::undelegate(&root, &vault, &validator, NearToken::from_near(5)).await?;
    helpers::fast_forward_epochs(&worker, MATURITY_PADDING_EPOCHS).await?;

    request_and_accept_liquidity(&root, &lender, &vault, &token).await?;

    let available = helpers::available_balance(&vault).await?;
    helpers::withdraw_near(&root, &vault, available).await?;

    helpers::force_offer_expired(&vault).await?;
    let result = helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;
    assert!(
        result
            .logs()
            .iter()
            .any(|log| log.contains(r#""event":"liquidation_complete""#)),
        "Expected liquidation_complete event; logs: {:#?}",
        result.logs()
    );
    assert!(
        result.logs().iter().any(|log| {
            log.contains("lender_payout_succeeded") && log.contains("5000000000000000000000000")
        }),
        "Expected payout of 5 NEAR; logs: {:#?}",
        result.logs()
    );

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    assert!(
        state.liquidity_request.is_none(),
        "Expected liquidity_request to be cleared once fully repaid"
    );
    assert!(
        state.accepted_offer.is_none(),
        "Expected accepted_offer to be cleared once fully repaid"
    );
    assert!(
        state.liquidation.is_none(),
        "Liquidation state should be cleared after completion"
    );
    assert!(
        helpers::find_unstake_amount(&state.unstake_entries, validator.id().as_ref()).is_none(),
        "No unstake entries should remain once liquidation completes"
    );

    Ok(())
}

fn maturing_total(state: &VaultViewState) -> u128 {
    state
        .unstake_entries
        .iter()
        .map(|(_, entry)| entry.amount)
        .sum()
}

async fn request_collateral(
    root: &Account,
    lender: &Account,
    vault: &Contract,
    token: &Contract,
    collateral: NearToken,
) -> Result<()> {
    root.call(vault.id(), "request_liquidity")
        .args_json(json!({
            "token": token.id(),
            "amount": U128(1_000_000),
            "interest": U128(100_000),
            "collateral": collateral,
            "duration": 86400
        }))
        .deposit(NearToken::from_yoctonear(1))
        .gas(VAULT_CALL_GAS)
        .transact()
        .await?
        .into_result()?;

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    let request = state
        .liquidity_request
        .expect("Expected liquidity_request to be present");
    let msg = common::make_apply_counter_offer_msg(&request);
    lender
        .call(token.id(), "ft_transfer_call")
        .args_json(json!({
            "receiver_id": vault.id(),
            "amount": request.amount,
            "msg": msg
        }))
        .deposit(NearToken::from_yoctonear(1))
        .gas(VAULT_CALL_GAS)
        .transact()
        .await?
        .into_result()?;
    Ok(())
}

async fn assert_repeat_waits_and_completes_after_unlock(
    worker: &Worker<Sandbox>,
    lender: &Account,
    vault: &Contract,
    collateral: u128,
) -> Result<()> {
    let before: VaultViewState = vault.view("get_vault_state").await?.json()?;
    let epochs_before: Vec<(String, u64, u128)> = before
        .unstake_entries
        .iter()
        .map(|(id, entry)| (id.clone(), entry.epoch_height, entry.amount))
        .collect();
    assert!(
        !epochs_before.is_empty(),
        "Expected unstake entries before the repeat call"
    );
    let paid = helpers::liquidated_amount(&before);
    assert_eq!(
        paid + maturing_total(&before),
        collateral,
        "liquid payout plus maturing unstake must equal collateral exactly; paid {paid}, maturing {}",
        maturing_total(&before)
    );

    let epoch_before = before.current_epoch;
    let unlock_epoch = epochs_before
        .iter()
        .map(|(_, epoch, _)| epoch + NUM_EPOCHS_TO_UNLOCK)
        .min()
        .expect("unstake entry");
    // Advance until the epoch changes, but stop before the unstake unlocks.
    for _ in 0..BLOCKS_PER_EPOCH * 3 {
        if vault
            .view("get_vault_state")
            .await?
            .json::<VaultViewState>()?
            .current_epoch
            > epoch_before
        {
            break;
        }
        worker.fast_forward(1).await?;
    }
    let epoch_now = vault
        .view("get_vault_state")
        .await?
        .json::<VaultViewState>()?
        .current_epoch;
    assert!(
        epoch_now > epoch_before,
        "Expected to reach a later epoch, still at {epoch_now}"
    );
    assert!(
        epoch_now < unlock_epoch,
        "Advanced past unlock epoch {unlock_epoch}, now {epoch_now}"
    );
    let repeat = helpers::process_claims(lender, vault)
        .await?
        .into_result()?;
    assert!(
        repeat.logs().iter().any(|log| {
            log.contains(r#""event":"liquidation_progress""#)
                && log.contains(r#""reason":"NEAR unstaking""#)
        }),
        "Repeat process_claims before unlock should wait; logs: {:#?}",
        repeat.logs()
    );
    assert!(
        !repeat
            .logs()
            .iter()
            .any(|log| log.contains("unstake_recorded")),
        "Repeat process_claims must not schedule another unstake; logs: {:#?}",
        repeat.logs()
    );

    let after_repeat: VaultViewState = vault.view("get_vault_state").await?.json()?;
    let epochs_after: Vec<(String, u64, u128)> = after_repeat
        .unstake_entries
        .iter()
        .map(|(id, entry)| (id.clone(), entry.epoch_height, entry.amount))
        .collect();
    assert_eq!(
        epochs_before, epochs_after,
        "Repeat process_claims must not change unstake amounts or epoch heights"
    );

    helpers::fast_forward_epochs(worker, MATURITY_PADDING_EPOCHS).await?;
    let finish = helpers::process_claims(lender, vault)
        .await?
        .into_result()?;
    assert!(
        finish
            .logs()
            .iter()
            .any(|log| log.contains(r#""event":"liquidation_complete""#)),
        "Expected liquidation_complete after unlock; logs: {:#?}",
        finish.logs()
    );
    let done: VaultViewState = vault.view("get_vault_state").await?.json()?;
    assert!(done.liquidity_request.is_none());
    assert!(done.accepted_offer.is_none());
    assert!(done.liquidation.is_none());
    assert!(done.unstake_entries.is_empty());
    Ok(())
}

#[tokio::test]
async fn process_claims_single_validator_partial_liquid_covers_debt_and_repeat_waits() -> Result<()>
{
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator, token, vault) = setup_contracts(&worker, &root, &lender).await?;

    helpers::delegate(&root, &vault, &validator, NearToken::from_near(5)).await?;
    worker.fast_forward(1).await?;
    request_and_accept_liquidity(&root, &lender, &vault, &token).await?;

    let available = helpers::available_balance(&vault).await?;
    let keep = NearToken::from_near(2).as_yoctonear();
    helpers::withdraw_near(&root, &vault, available.saturating_sub(keep)).await?;
    let available = helpers::available_balance(&vault).await?;
    assert!(available > 0 && available < 5 * YOCTO_PER_NEAR);

    helpers::force_offer_expired(&vault).await?;
    helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;

    assert_repeat_waits_and_completes_after_unlock(&worker, &lender, &vault, 5 * YOCTO_PER_NEAR)
        .await
}

#[tokio::test]
async fn process_claims_multi_validator_partial_liquid_covers_debt_and_repeat_waits() -> Result<()>
{
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator_a, token, vault) = setup_contracts(&worker, &root, &lender).await?;
    let validator_b = create_named_test_validator(&worker, &root, "validator-b").await?;

    helpers::delegate(&root, &vault, &validator_a, NearToken::from_near(2)).await?;
    helpers::delegate(&root, &vault, &validator_b, NearToken::from_near(4)).await?;
    worker.fast_forward(1).await?;

    // Collateral above one pool so the sequential split has to use both validators.
    request_collateral(&root, &lender, &vault, &token, NearToken::from_near(5)).await?;

    let available = helpers::available_balance(&vault).await?;
    let keep = NearToken::from_near(1).as_yoctonear();
    helpers::withdraw_near(&root, &vault, available.saturating_sub(keep)).await?;
    let available = helpers::available_balance(&vault).await?;
    assert!(available > 0 && available < 5 * YOCTO_PER_NEAR);

    helpers::force_offer_expired(&vault).await?;
    helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    assert_eq!(
        state.unstake_entries.len(),
        2,
        "Expected unstake entries on both validators, got {:?}",
        state.unstake_entries
    );

    assert_repeat_waits_and_completes_after_unlock(&worker, &lender, &vault, 5 * YOCTO_PER_NEAR)
        .await
}

#[tokio::test]
async fn process_claims_multi_validator_with_no_liquid_balance_unstakes_collateral() -> Result<()> {
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator_a, token, vault) = setup_contracts(&worker, &root, &lender).await?;
    let validator_b = create_named_test_validator(&worker, &root, "validator-b").await?;

    helpers::delegate(&root, &vault, &validator_a, NearToken::from_near(2)).await?;
    helpers::delegate(&root, &vault, &validator_b, NearToken::from_near(4)).await?;
    worker.fast_forward(1).await?;
    request_collateral(&root, &lender, &vault, &token, NearToken::from_near(5)).await?;

    let available = helpers::available_balance(&vault).await?;
    helpers::withdraw_near(&root, &vault, available).await?;
    assert!(
        helpers::available_balance(&vault).await? <= 1,
        "Expected no spendable liquid balance after withdrawing it"
    );

    helpers::force_offer_expired(&vault).await?;
    let result = helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;
    assert!(
        result
            .logs()
            .iter()
            .any(|log| log.contains("unstake_recorded")),
        "Expected unstake_recorded; logs: {:#?}",
        result.logs()
    );

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    let paid = helpers::liquidated_amount(&state);
    assert_eq!(
        paid + maturing_total(&state),
        5 * YOCTO_PER_NEAR,
        "With no liquid balance, scheduled unstake should equal collateral; paid {paid}, maturing {}",
        maturing_total(&state)
    );
    assert_eq!(
        state.unstake_entries.len(),
        2,
        "Expected both validators to be used"
    );
    Ok(())
}

#[tokio::test]
async fn process_claims_prefers_validator_without_pending_unstake_after_manual_undelegate(
) -> Result<()> {
    let (worker, root, lender) = setup_sandbox_and_accounts().await?;
    let (validator, token, vault) = setup_contracts(&worker, &root, &lender).await?;
    // "aaa..." sorts before the default pool id, so the old sequential order would
    // unstake from the validator that already has a pending entry.
    let pending = create_named_test_validator(&worker, &root, "aaa-validator").await?;

    helpers::delegate(&root, &vault, &pending, NearToken::from_near(3)).await?;
    helpers::delegate(&root, &vault, &validator, NearToken::from_near(4)).await?;
    worker.fast_forward(1).await?;
    helpers::undelegate(&root, &vault, &pending, NearToken::from_near(1)).await?;

    let before: VaultViewState = vault.view("get_vault_state").await?.json()?;
    let pending_id = pending.id().to_string();
    let pending_entry = helpers::find_unstake_entry(&before.unstake_entries, &pending_id)
        .expect("manual undelegate should record an unstake entry");
    let pending_epoch = pending_entry.epoch_height;
    let pending_amount = pending_entry.amount;

    request_collateral(&root, &lender, &vault, &token, NearToken::from_near(3)).await?;
    // Leave enough liquid that the shortfall fits in the clean validator's stake.
    let available = helpers::available_balance(&vault).await?;
    if available > NearToken::from_near(2).as_yoctonear() {
        helpers::withdraw_near(
            &root,
            &vault,
            available - NearToken::from_near(2).as_yoctonear(),
        )
        .await?;
    }

    helpers::force_offer_expired(&vault).await?;
    helpers::process_claims(&lender, &vault)
        .await?
        .into_result()?;

    let state: VaultViewState = vault.view("get_vault_state").await?.json()?;
    let pending_after = helpers::find_unstake_entry(&state.unstake_entries, &pending_id)
        .expect("pending entry should remain");
    assert_eq!(
        pending_after.amount, pending_amount,
        "Validator with a pending unstake should not be unstaked again while the other validator can cover the deficit"
    );
    assert_eq!(
        pending_after.epoch_height, pending_epoch,
        "Pending unstake epoch must not be reset"
    );
    let other = helpers::find_unstake_amount(&state.unstake_entries, validator.id().as_ref())
        .expect("Expected the validator without a pending entry to be unstaked");
    assert!(other > 0);
    Ok(())
}
