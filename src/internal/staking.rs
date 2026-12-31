use crate::contract::Vault;
use crate::ext::ext_staking_pool;
use crate::types::{UnstakeEntry, GAS_FOR_UNSTAKE, GAS_FOR_VIEW_CALL, GAS_FOR_WITHDRAW_ALL};
use near_sdk::json_types::U128;
use near_sdk::{env, AccountId, Promise};

impl Vault {
    /// Chains `withdraw_all` calls for the given list of validators,
    /// and returns a promise that resolves to the provided callback.
    pub(crate) fn batch_claim_unstaked(
        &self,
        validators: Vec<AccountId>,
        call_back: Promise,
    ) -> Promise {
        let mut chain = ext_staking_pool::ext(validators[0].clone())
            .with_static_gas(GAS_FOR_WITHDRAW_ALL)
            .withdraw_all();

        for validator in validators.iter().skip(1) {
            chain = chain.and(
                ext_staking_pool::ext(validator.clone())
                    .with_static_gas(GAS_FOR_WITHDRAW_ALL)
                    .withdraw_all(),
            );
        }

        chain.then(call_back)
    }

    /// Returns the list of active validators in a stable, deterministic order.
    /// Currently we just sort lexicographically by the account ID;
    /// this costs a few µgas but guarantees repeatable indexing.
    pub(crate) fn get_ordered_validator_list(&self) -> Vec<AccountId> {
        let mut list: Vec<AccountId> = self.active_validators.iter().collect();
        list.sort(); // `AccountId` == `String`, so `Ord` is available
        list
    }

    /// Queries `get_account_staked_balance` for every validator in `validator_ids`,
    /// chaining the results and finally executing `callback_builder`, which receives
    /// ownership of the original validator list to feed into the callback payload.
    ///
    /// Panics if `validator_ids` is empty.
    pub(crate) fn batch_query_total_staked<F>(
        &self,
        validator_ids: Vec<AccountId>,
        callback_builder: F,
    ) -> Promise
    where
        F: FnOnce(Vec<AccountId>) -> Promise,
    {
        let mut iter = validator_ids.iter();
        let first = iter
            .next()
            .expect("`validator_ids` must contain at least one validator");

        let initial = ext_staking_pool::ext(first.clone())
            .with_static_gas(GAS_FOR_VIEW_CALL)
            .get_account_staked_balance(env::current_account_id());

        let chain = iter.fold(initial, |acc, validator| {
            acc.and(
                ext_staking_pool::ext(validator.clone())
                    .with_static_gas(GAS_FOR_VIEW_CALL)
                    .get_account_staked_balance(env::current_account_id()),
            )
        });

        let callback = callback_builder(validator_ids);
        chain.then(callback)
    }

    /// Calls `unstake` for each (validator, amount) pair,
    /// then chains the results to a single callback promise.
    pub(crate) fn batch_unstake(
        &self,
        unstake_instructions: Vec<(AccountId, u128, bool)>,
        call_back: Promise,
    ) -> Promise {
        let mut chain = ext_staking_pool::ext(unstake_instructions[0].0.clone())
            .with_static_gas(GAS_FOR_UNSTAKE)
            .unstake(U128::from(unstake_instructions[0].1));

        for (validator, amount, _) in unstake_instructions.iter().skip(1) {
            chain = chain.and(
                ext_staking_pool::ext(validator.clone())
                    .with_static_gas(GAS_FOR_UNSTAKE)
                    .unstake(U128::from(*amount)),
            );
        }

        chain.then(call_back)
    }

    /// Updates (or creates) an unstake entry for a given validator by adding the provided amount.
    /// Overwrites the epoch with the current one.
    pub(crate) fn update_validator_unstake_entry(&mut self, validator: &AccountId, amount: u128) {
        let mut entry = self.unstake_entries.get(validator).unwrap_or(UnstakeEntry {
            amount: 0,
            epoch_height: 0,
        });

        entry.amount += amount;
        entry.epoch_height = env::epoch_height();
        self.unstake_entries.insert(validator, &entry);
    }
}
