use crate::contract::Vault;
use crate::ext::{ext_fungible_token, ext_self};
use crate::types::{
    gas_for_batch_refund_callback, RefundBatchItem, RefundEntry, GAS_FOR_CALLBACK,
    GAS_FOR_FT_TRANSFER,
};
use near_sdk::json_types::U128;
use near_sdk::{env, AccountId, EpochHeight, NearToken, Promise};

impl Vault {
    /// Increments and returns the current refund nonce.
    /// Used to generate unique keys for refund entries.
    pub(crate) fn get_refund_nonce(&mut self) -> u64 {
        let id = self.refund_nonce;
        self.refund_nonce += 1;
        id
    }

    /// Refunds all active counter offers by initiating `ft_transfer` calls
    /// for each proposer using the provided token contract.
    pub(crate) fn refund_all_counter_offers(&mut self, token: AccountId) {
        if let Some(mut counter_offers) = self.counter_offers.take() {
            let pending_refunds: Vec<(AccountId, U128)> = counter_offers
                .iter()
                .map(|(proposer, offer)| (proposer, offer.amount))
                .collect();

            // Explicitly clear storage so stale offers do not linger between requests.
            counter_offers.clear();

            self.schedule_counter_offer_refunds(token, pending_refunds);
        }
    }

    pub(crate) fn schedule_counter_offer_refunds(
        &mut self,
        token: AccountId,
        offers: Vec<(AccountId, U128)>,
    ) {
        if offers.is_empty() {
            return;
        }

        if offers.len() == 1 {
            let (proposer, amount) = offers.into_iter().next().expect("len checked above");
            let _ = self.refund_counter_offer(token, proposer, amount);
            return;
        }

        let mut iter = offers.into_iter();
        let (first_proposer, first_amount) = iter.next().expect("len checked above");
        let mut refund_metadata: Vec<RefundBatchItem> = Vec::with_capacity(1 + iter.len());

        let first_refund_id = self.add_refund_entry(
            Some(token.clone()),
            first_proposer.clone(),
            first_amount,
            None,
            None,
        );

        refund_metadata.push((first_refund_id, first_proposer.clone(), first_amount));

        let mut batch = ext_fungible_token::ext(token.clone())
            .with_attached_deposit(NearToken::from_yoctonear(1))
            .with_static_gas(GAS_FOR_FT_TRANSFER)
            .ft_transfer(first_proposer, first_amount, None);

        for (proposer, amount) in iter {
            let refund_id =
                self.add_refund_entry(Some(token.clone()), proposer.clone(), amount, None, None);

            refund_metadata.push((refund_id, proposer.clone(), amount));

            batch = batch.and(
                ext_fungible_token::ext(token.clone())
                    .with_attached_deposit(NearToken::from_yoctonear(1))
                    .with_static_gas(GAS_FOR_FT_TRANSFER)
                    .ft_transfer(proposer, amount, None),
            );
        }

        let refund_count = refund_metadata.len() as u64;
        let _ = batch.then(
            ext_self::ext(env::current_account_id())
                .with_static_gas(gas_for_batch_refund_callback(refund_count))
                .on_batch_refunds_complete(token, refund_metadata),
        );
    }

    /// Refunds a single counter offer by calling `ft_transfer`.
    /// A callback is attached to handle the refund result.
    pub(crate) fn refund_counter_offer(
        &mut self,
        token_address: AccountId,
        proposer: AccountId,
        amount: U128,
    ) -> Promise {
        let refund_id = self.add_refund_entry(
            Some(token_address.clone()),
            proposer.clone(),
            amount,
            None,
            None,
        );

        ext_fungible_token::ext(token_address.clone())
            .with_attached_deposit(NearToken::from_yoctonear(1))
            .with_static_gas(GAS_FOR_FT_TRANSFER)
            .ft_transfer(proposer.clone(), amount, None)
            .then(
                ext_self::ext(env::current_account_id())
                    .with_static_gas(GAS_FOR_CALLBACK)
                    .on_refund_complete(refund_id, proposer, amount, token_address),
            )
    }

    /// Records a failed refund operation into `refund_list`.
    /// Accepts an optional `refund_id`, otherwise assigns a new nonce.
    pub(crate) fn add_refund_entry(
        &mut self,
        token: Option<AccountId>,
        proposer: AccountId,
        amount: U128,
        refund_id: Option<u64>,
        added_at_epoch: Option<EpochHeight>,
    ) -> u64 {
        let id = refund_id.unwrap_or_else(|| self.get_refund_nonce());
        let epoch_recorded = added_at_epoch.unwrap_or_else(env::epoch_height);
        self.refund_list.insert(
            &id,
            &RefundEntry {
                token,
                proposer,
                amount,
                added_at_epoch: epoch_recorded,
            },
        );
        id
    }
}
