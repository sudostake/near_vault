//! Gas reservations derived from sandbox measurements of this vault, the pinned
//! core-contracts staking pool, and the pinned NEP-141 token.
//!
//! Every static reservation is `ceil(measured_worst_case * 1.3)`, then raised to
//! a documented floor where the callee needs prepaid gas beyond its own burn
//! (staking-pool restake). Callback reservations use the *actual* count in that
//! call, never `MAX_ACTIVE_VALIDATORS` / `MAX_COUNTER_OFFERS`.
//!
//! Measurements were taken with near-workspaces against `third_party/wasm`.
//! Pool `deposit_and_stake` / `unstake` / `withdraw_all` burn only ~2.6–2.9 Tgas
//! themselves, but the pool restakes afterwards and attaches 20 Tgas to
//! `on_stake_action`. Direct calls failed at 20 Tgas and executed restake at
//! 24 Tgas; 25 Tgas is treated as the attached-gas floor. In this sandbox the
//! restake then fails with `InsufficientStake` because the pool is not a real
//! validator; a live validator may burn more on that path, which is why the
//! 35 Tgas reservation sits above `ceil(25 * 1.3) = 33`.

use super::constants::{MAX_ACTIVE_VALIDATORS, MAX_COUNTER_OFFERS};
use near_sdk::Gas;

/// Multiply a measured gas amount by 1.3, rounding up to the next gas unit.
pub const GAS_SAFETY_NUMERATOR: u64 = 13;
/// Denominator of the 1.3 safety factor.
pub const GAS_SAFETY_DENOMINATOR: u64 = 10;

/// Apply the documented 1.3 safety factor, rounding up.
pub const fn with_safety(measured: Gas) -> Gas {
    let scaled = measured
        .as_gas()
        .saturating_mul(GAS_SAFETY_NUMERATOR)
        .saturating_add(GAS_SAFETY_DENOMINATOR - 1)
        / GAS_SAFETY_DENOMINATOR;
    Gas::from_gas(scaled)
}

const fn tgas(value: u64) -> Gas {
    Gas::from_tgas(value)
}

/// Add two gas amounts, saturating at `u64::MAX`.
pub const fn gas_add(left: Gas, right: Gas) -> Gas {
    Gas::from_gas(left.as_gas().saturating_add(right.as_gas()))
}

/// Multiply a gas amount by a count, saturating at `u64::MAX`.
pub const fn gas_mul(gas: Gas, count: u64) -> Gas {
    Gas::from_gas(gas.as_gas().saturating_mul(count))
}

// --- measured burnt / attached floors (Tgas, rounded up to 0.001 where noted) ---

/// Direct `get_account_staked_balance` burnt 1.434 Tgas; succeeded at 2 Tgas attached.
pub const MEASURED_VIEW_BURNT: Gas = Gas::from_gas(1_434_000_000_000);
/// Direct `ft_transfer` to a registered account burnt 1.731 Tgas; succeeded at 2 Tgas.
pub const MEASURED_FT_TRANSFER_BURNT: Gas = Gas::from_gas(1_731_000_000_000);
/// Pool mutating calls need this attached so restake + 20 Tgas callback can run.
pub const MEASURED_POOL_ATTACHED_FLOOR: Gas = tgas(25);
/// Worst leaf callback burnt: `on_withdraw_all` 2.429 Tgas.
pub const MEASURED_LEAF_CALLBACK_BURNT: Gas = Gas::from_gas(2_429_000_000_000);
/// `on_unstake_complete` burnt 3.167 Tgas before scheduling the balance view.
pub const MEASURED_ON_UNSTAKE_COMPLETE_BURNT: Gas = Gas::from_gas(3_167_000_000_000);
/// `on_batch_refunds_complete` burnt 5.322 Tgas for 6 refunds.
pub const MEASURED_BATCH_REFUND_CALLBACK_BURNT_N6: Gas = Gas::from_gas(5_322_000_000_000);
/// `accept_counter_offer` burnt 10.260 Tgas when refunding 6 losers.
pub const MEASURED_ACCEPT_COUNTER_OFFER_BURNT_N6: Gas = Gas::from_gas(10_260_000_000_000);
/// Worst observed vault entry burnt among lock-taking XCC methods: 3.480 Tgas
/// (`cancel_counter_offer`). `request_liquidity` at N=2 burnt 3.261 Tgas.
pub const MEASURED_ENTRY_BURNT: Gas = Gas::from_gas(3_500_000_000_000);

/// Prepaid gas reserved on every mutating staking-pool call.
/// Floor 25 Tgas (restake) with margin, covering the sandbox restake caveat.
pub const GAS_FOR_STAKING_POOL_CALL: Gas = tgas(35);
/// Prepaid gas reserved on `deposit_and_stake`.
pub const GAS_FOR_DEPOSIT_AND_STAKE: Gas = GAS_FOR_STAKING_POOL_CALL;
/// Prepaid gas reserved on `unstake`. Same pool restake floor as deposit.
pub const GAS_FOR_UNSTAKE: Gas = GAS_FOR_STAKING_POOL_CALL;
/// Prepaid gas reserved on `withdraw_all`. Same pool restake floor as deposit.
pub const GAS_FOR_WITHDRAW_ALL: Gas = GAS_FOR_STAKING_POOL_CALL;
/// Prepaid gas reserved on `get_account_staked_balance`.
/// `ceil(1.434 * 1.3) = 2` Tgas, raised to 5 Tgas so the callback can read the result.
pub const GAS_FOR_VIEW_CALL: Gas = tgas(5);
/// Prepaid gas reserved on `ft_transfer`.
/// `ceil(1.731 * 1.3) = 3` Tgas, raised to 10 Tgas for NEP-141 storage writes.
pub const GAS_FOR_FT_TRANSFER: Gas = tgas(10);
/// Prepaid gas reserved on a leaf callback that records a result and releases the lock.
/// Worst measured leaf burn 2.429 Tgas × 1.3 → 4 Tgas, stored as 5 Tgas.
pub const GAS_FOR_CALLBACK: Gas = tgas(5);
/// Prepaid gas reserved on `on_lender_payout_complete`. Measured 2.365 Tgas × 1.3 → 5 Tgas.
pub const GAS_FOR_LENDER_PAYOUT: Gas = tgas(5);

/// Execution budget for a typical mutating entry receipt (measured ≤ 3.5 Tgas × 1.3 → 5).
pub const GAS_FOR_ENTRY_EXECUTION: Gas = tgas(5);
/// `accept_counter_offer` burnt 10.260 Tgas at 6 loser refunds; 10.260 × 1.3 → 14, stored as 15.
pub const GAS_FOR_ACCEPT_COUNTER_OFFER_EXECUTION: Gas = tgas(15);
/// `ft_on_transfer` eviction path burnt 5.676 Tgas; 5.676 × 1.3 → 8, stored as 10.
pub const GAS_FOR_FT_ON_TRANSFER_EXECUTION: Gas = tgas(10);
/// Extra entry gas per additional validator or refund item beyond the first.
pub const GAS_FOR_ENTRY_PER_ITEM: Gas = tgas(1);

/// `on_unstake_complete` execution: 3.167 × 1.3 → 5 Tgas, stored as 6 to cover the follow-up schedule.
pub const GAS_FOR_ON_UNSTAKE_COMPLETE_EXECUTION: Gas = tgas(6);

/// Gas `on_unstake_complete` must hold: its own execution plus the balance view and callback.
pub const fn gas_for_on_unstake_complete() -> Gas {
    gas_add(
        GAS_FOR_ON_UNSTAKE_COMPLETE_EXECUTION,
        gas_add(GAS_FOR_VIEW_CALL, GAS_FOR_CALLBACK),
    )
}

/// Batch refund callback: measured 5.322 Tgas at N=6. Reserve 5 Tgas base + 1 Tgas per item.
pub const fn gas_for_batch_refund_callback(refund_count: u64) -> Gas {
    gas_add(
        GAS_FOR_CALLBACK,
        gas_mul(GAS_FOR_ENTRY_PER_ITEM, refund_count),
    )
}

/// `on_batch_unstake`: 3.113 Tgas measured at N=1. Reserve 5 + N, plus a lender payout callback.
pub const fn gas_for_on_batch_unstake(unstake_count: u64) -> Gas {
    gas_add(
        gas_add(
            GAS_FOR_CALLBACK,
            gas_mul(GAS_FOR_ENTRY_PER_ITEM, unstake_count),
        ),
        GAS_FOR_LENDER_PAYOUT,
    )
}

/// `on_total_staked_process_claims`: 2.758 Tgas measured at N=1.
/// Covers execution, `unstake_count` pool calls, and `on_batch_unstake`.
pub const fn gas_for_on_total_staked_process_claims(validator_count: u64) -> Gas {
    let execution = gas_add(
        GAS_FOR_CALLBACK,
        gas_mul(GAS_FOR_ENTRY_PER_ITEM, validator_count),
    );
    gas_add(
        execution,
        gas_add(
            gas_mul(GAS_FOR_UNSTAKE, validator_count),
            gas_for_on_batch_unstake(validator_count),
        ),
    )
}

/// Worst-case work `on_batch_claim_unstaked` may schedule after recording withdraw results.
pub const fn gas_for_liquidation_continuation(active_validator_count: u64) -> Gas {
    if active_validator_count == 0 {
        GAS_FOR_LENDER_PAYOUT
    } else {
        gas_add(
            gas_mul(GAS_FOR_VIEW_CALL, active_validator_count),
            gas_for_on_total_staked_process_claims(active_validator_count),
        )
    }
}

/// `on_batch_claim_unstaked`: 3.113 Tgas measured at N=1, then the continuation.
pub const fn gas_for_on_batch_claim_unstaked(
    matured_count: u64,
    active_validator_count: u64,
) -> Gas {
    let execution = gas_add(
        GAS_FOR_CALLBACK,
        gas_mul(GAS_FOR_ENTRY_PER_ITEM, matured_count),
    );
    gas_add(
        execution,
        gas_for_liquidation_continuation(active_validator_count),
    )
}

/// `on_check_total_staked`: 2.172 Tgas at N=1, 2.188 Tgas at N=2.
pub const fn gas_for_on_check_total_staked(validator_count: u64) -> Gas {
    gas_add(
        GAS_FOR_CALLBACK,
        gas_mul(GAS_FOR_ENTRY_PER_ITEM, validator_count),
    )
}

/// Prepaid gas `delegate` must attach.
pub const fn prepaid_gas_for_delegate() -> Gas {
    gas_add(
        GAS_FOR_ENTRY_EXECUTION,
        gas_add(GAS_FOR_DEPOSIT_AND_STAKE, GAS_FOR_CALLBACK),
    )
}

/// Prepaid gas `undelegate` must attach.
pub const fn prepaid_gas_for_undelegate() -> Gas {
    gas_add(
        GAS_FOR_ENTRY_EXECUTION,
        gas_add(GAS_FOR_UNSTAKE, gas_for_on_unstake_complete()),
    )
}

/// Prepaid gas `claim_unstaked` must attach.
pub const fn prepaid_gas_for_claim_unstaked() -> Gas {
    gas_add(
        GAS_FOR_ENTRY_EXECUTION,
        gas_add(GAS_FOR_WITHDRAW_ALL, GAS_FOR_CALLBACK),
    )
}

/// Prepaid gas `request_liquidity` must attach for `validator_count` active validators.
pub const fn prepaid_gas_for_request_liquidity(validator_count: u64) -> Gas {
    let count = if validator_count == 0 {
        1
    } else {
        validator_count
    };
    let views = gas_mul(GAS_FOR_VIEW_CALL, count);
    gas_add(
        gas_add(
            GAS_FOR_ENTRY_EXECUTION,
            gas_mul(GAS_FOR_ENTRY_PER_ITEM, validator_count.saturating_sub(1)),
        ),
        gas_add(views, gas_for_on_check_total_staked(count)),
    )
}

/// Prepaid gas `repay_loan` must attach.
pub const fn prepaid_gas_for_repay_loan() -> Gas {
    gas_add(
        GAS_FOR_ENTRY_EXECUTION,
        gas_add(GAS_FOR_FT_TRANSFER, GAS_FOR_CALLBACK),
    )
}

/// Prepaid gas `claim_vault` must attach.
pub const fn prepaid_gas_for_claim_vault() -> Gas {
    gas_add(GAS_FOR_ENTRY_EXECUTION, GAS_FOR_CALLBACK)
}

/// Prepaid gas for a single FT refund (`cancel_counter_offer` or one eviction).
pub const fn prepaid_gas_for_single_refund() -> Gas {
    gas_add(
        GAS_FOR_ENTRY_EXECUTION,
        gas_add(GAS_FOR_FT_TRANSFER, GAS_FOR_CALLBACK),
    )
}

/// Prepaid gas to refund `refund_count` counter-offers.
pub const fn prepaid_gas_for_refunds(refund_count: u64) -> Gas {
    if refund_count == 0 {
        GAS_FOR_ENTRY_EXECUTION
    } else if refund_count == 1 {
        prepaid_gas_for_single_refund()
    } else {
        gas_add(
            gas_add(
                GAS_FOR_ACCEPT_COUNTER_OFFER_EXECUTION,
                gas_mul(GAS_FOR_ENTRY_PER_ITEM, refund_count.saturating_sub(6)),
            ),
            gas_add(
                gas_mul(GAS_FOR_FT_TRANSFER, refund_count),
                gas_for_batch_refund_callback(refund_count),
            ),
        )
    }
}

/// Prepaid gas `withdraw_balance` must attach for an FT transfer.
pub const fn prepaid_gas_for_withdraw_ft() -> Gas {
    gas_add(GAS_FOR_ENTRY_EXECUTION, GAS_FOR_FT_TRANSFER)
}

/// Prepaid gas `retry_refunds` must attach for `retry_count` entries.
pub const fn prepaid_gas_for_retry_refunds(retry_count: u64) -> Gas {
    if retry_count == 0 {
        GAS_FOR_ENTRY_EXECUTION
    } else {
        gas_add(
            gas_add(
                GAS_FOR_ENTRY_EXECUTION,
                gas_mul(GAS_FOR_ENTRY_PER_ITEM, retry_count.saturating_sub(1)),
            ),
            gas_mul(gas_add(GAS_FOR_FT_TRANSFER, GAS_FOR_CALLBACK), retry_count),
        )
    }
}

/// Prepaid gas `ft_on_transfer` must hold for the vault receipt.
pub const fn prepaid_gas_for_ft_on_transfer(refund_count: u64, evicts: bool) -> Gas {
    if evicts {
        gas_add(
            GAS_FOR_FT_ON_TRANSFER_EXECUTION,
            gas_add(GAS_FOR_FT_TRANSFER, GAS_FOR_CALLBACK),
        )
    } else if refund_count == 0 {
        GAS_FOR_FT_ON_TRANSFER_EXECUTION
    } else {
        gas_add(
            GAS_FOR_FT_ON_TRANSFER_EXECUTION,
            Gas::from_gas(
                prepaid_gas_for_refunds(refund_count)
                    .as_gas()
                    .saturating_sub(GAS_FOR_ENTRY_EXECUTION.as_gas()),
            ),
        )
    }
}

/// Prepaid gas for the `process_claims` matured-withdraw path.
pub const fn prepaid_gas_for_process_claims_withdraw(
    matured_count: u64,
    active_validator_count: u64,
) -> Gas {
    gas_add(
        GAS_FOR_ENTRY_EXECUTION,
        gas_add(
            gas_mul(GAS_FOR_WITHDRAW_ALL, matured_count),
            gas_for_on_batch_claim_unstaked(matured_count, active_validator_count),
        ),
    )
}

/// Prepaid gas for the `process_claims` total-staked query path.
pub const fn prepaid_gas_for_process_claims_query(active_validator_count: u64) -> Gas {
    gas_add(
        GAS_FOR_ENTRY_EXECUTION,
        gas_for_liquidation_continuation(active_validator_count),
    )
}

/// Prepaid gas for the `process_claims` direct lender payout path.
pub const fn prepaid_gas_for_process_claims_payout() -> Gas {
    gas_add(GAS_FOR_ENTRY_EXECUTION, GAS_FOR_LENDER_PAYOUT)
}

/// Recommended prepaid gas for web-app callers of each mutating method at the
/// production maxima.
pub const RECOMMENDED_PREPAID_DELEGATE: Gas = prepaid_gas_for_delegate();
pub const RECOMMENDED_PREPAID_UNDELEGATE: Gas = prepaid_gas_for_undelegate();
pub const RECOMMENDED_PREPAID_CLAIM_UNSTAKED: Gas = prepaid_gas_for_claim_unstaked();
pub const RECOMMENDED_PREPAID_REQUEST_LIQUIDITY_MAX: Gas =
    prepaid_gas_for_request_liquidity(MAX_ACTIVE_VALIDATORS);
pub const RECOMMENDED_PREPAID_REPAY_LOAN: Gas = prepaid_gas_for_repay_loan();
pub const RECOMMENDED_PREPAID_CLAIM_VAULT: Gas = prepaid_gas_for_claim_vault();
pub const RECOMMENDED_PREPAID_PROCESS_CLAIMS_WITHDRAW_MAX: Gas =
    prepaid_gas_for_process_claims_withdraw(MAX_ACTIVE_VALIDATORS, MAX_ACTIVE_VALIDATORS);
pub const RECOMMENDED_PREPAID_ACCEPT_COUNTER_OFFER_MAX: Gas =
    prepaid_gas_for_refunds(MAX_COUNTER_OFFERS.saturating_sub(1));
pub const RECOMMENDED_PREPAID_CANCEL_LIQUIDITY_MAX: Gas =
    prepaid_gas_for_refunds(MAX_COUNTER_OFFERS);
pub const RECOMMENDED_PREPAID_FT_ON_TRANSFER_EVICT: Gas = prepaid_gas_for_ft_on_transfer(0, true);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safety_factor_rounds_up() {
        assert_eq!(with_safety(Gas::from_gas(10)).as_gas(), 13);
        assert_eq!(
            with_safety(Gas::from_tgas(25)),
            Gas::from_gas(32_500_000_000_000)
        );
        assert_eq!(with_safety(MEASURED_VIEW_BURNT).as_gas(), 1_864_200_000_000);
    }

    #[test]
    fn pool_reservations_clear_the_restake_floor() {
        let floor_with_margin = with_safety(MEASURED_POOL_ATTACHED_FLOOR);
        assert!(GAS_FOR_DEPOSIT_AND_STAKE >= floor_with_margin);
        assert!(GAS_FOR_UNSTAKE >= floor_with_margin);
        assert!(GAS_FOR_WITHDRAW_ALL >= floor_with_margin);
        assert_eq!(GAS_FOR_STAKING_POOL_CALL.as_tgas(), 35);
        assert_eq!(GAS_FOR_DEPOSIT_AND_STAKE, GAS_FOR_STAKING_POOL_CALL);
    }

    #[test]
    fn leaf_callback_covers_measured_worst_case() {
        assert!(GAS_FOR_CALLBACK >= with_safety(MEASURED_LEAF_CALLBACK_BURNT));
        assert!(GAS_FOR_VIEW_CALL >= with_safety(MEASURED_VIEW_BURNT));
        assert!(GAS_FOR_FT_TRANSFER >= with_safety(MEASURED_FT_TRANSFER_BURNT));
        assert!(GAS_FOR_ENTRY_EXECUTION >= with_safety(MEASURED_ENTRY_BURNT));
        assert!(
            GAS_FOR_ACCEPT_COUNTER_OFFER_EXECUTION
                >= with_safety(MEASURED_ACCEPT_COUNTER_OFFER_BURNT_N6)
        );
        assert!(
            gas_for_batch_refund_callback(6)
                >= with_safety(MEASURED_BATCH_REFUND_CALLBACK_BURNT_N6)
        );
    }

    #[test]
    fn recommended_prepaid_matches_method_reservations() {
        assert_eq!(RECOMMENDED_PREPAID_DELEGATE, prepaid_gas_for_delegate());
        assert_eq!(RECOMMENDED_PREPAID_UNDELEGATE, prepaid_gas_for_undelegate());
        assert_eq!(
            RECOMMENDED_PREPAID_CLAIM_UNSTAKED,
            prepaid_gas_for_claim_unstaked()
        );
        assert_eq!(
            RECOMMENDED_PREPAID_REQUEST_LIQUIDITY_MAX,
            prepaid_gas_for_request_liquidity(MAX_ACTIVE_VALIDATORS)
        );
        assert_eq!(RECOMMENDED_PREPAID_REPAY_LOAN, prepaid_gas_for_repay_loan());
        assert_eq!(
            RECOMMENDED_PREPAID_CLAIM_VAULT,
            prepaid_gas_for_claim_vault()
        );
        assert_eq!(
            RECOMMENDED_PREPAID_PROCESS_CLAIMS_WITHDRAW_MAX,
            prepaid_gas_for_process_claims_withdraw(MAX_ACTIVE_VALIDATORS, MAX_ACTIVE_VALIDATORS)
        );
        assert_eq!(
            RECOMMENDED_PREPAID_ACCEPT_COUNTER_OFFER_MAX,
            prepaid_gas_for_refunds(MAX_COUNTER_OFFERS.saturating_sub(1))
        );
        assert_eq!(
            RECOMMENDED_PREPAID_CANCEL_LIQUIDITY_MAX,
            prepaid_gas_for_refunds(MAX_COUNTER_OFFERS)
        );
        assert_eq!(
            RECOMMENDED_PREPAID_FT_ON_TRANSFER_EVICT,
            prepaid_gas_for_ft_on_transfer(0, true)
        );
    }

    #[test]
    fn callback_reservations_scale_with_actual_count() {
        let one = gas_for_on_total_staked_process_claims(1);
        let two = gas_for_on_total_staked_process_claims(2);
        assert!(two > one);
        assert_eq!(
            two.as_gas() - one.as_gas(),
            GAS_FOR_UNSTAKE.as_gas() + 2 * GAS_FOR_ENTRY_PER_ITEM.as_gas()
        );

        let claim_one = gas_for_on_batch_claim_unstaked(1, 1);
        let claim_two = gas_for_on_batch_claim_unstaked(2, 2);
        assert!(claim_two > claim_one);
    }

    #[test]
    fn process_claims_withdraw_fits_in_300_tgas_at_n2_with_headroom() {
        let reserved =
            prepaid_gas_for_process_claims_withdraw(MAX_ACTIVE_VALIDATORS, MAX_ACTIVE_VALIDATORS);
        assert!(reserved.as_tgas() <= 300);
        // 30% headroom: reserved * 1.3 <= 300 ⇒ reserved <= 230
        assert!(
            reserved.as_tgas() <= 230,
            "N={} withdraw path reserved {} Tgas, need ≥30% headroom under 300",
            MAX_ACTIVE_VALIDATORS,
            reserved.as_tgas()
        );
    }

    #[test]
    fn refund_prepaid_grows_with_offer_count() {
        assert!(
            prepaid_gas_for_refunds(MAX_COUNTER_OFFERS)
                > prepaid_gas_for_refunds(MAX_ACTIVE_VALIDATORS)
        );
        assert!(prepaid_gas_for_refunds(MAX_COUNTER_OFFERS.saturating_sub(1)).as_tgas() < 300);
    }

    #[test]
    fn undelegate_callback_covers_follow_up_view() {
        assert!(gas_for_on_unstake_complete() > GAS_FOR_CALLBACK);
        assert!(
            gas_for_on_unstake_complete()
                >= gas_add(
                    with_safety(MEASURED_ON_UNSTAKE_COMPLETE_BURNT),
                    gas_add(GAS_FOR_VIEW_CALL, GAS_FOR_CALLBACK)
                )
        );
    }
}
