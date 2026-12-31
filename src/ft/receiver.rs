use crate::{
    contract::{Vault, VaultExt},
    log_event,
    types::{
        prepaid_gas_for_ft_on_transfer, ApplyCounterOfferMessage, APPLY_COUNTER_OFFER_ACTION,
        MAX_COUNTER_OFFERS,
    },
};
use near_sdk::near;
use near_sdk::{env, json_types::U128, AccountId, PromiseOrValue};

/// NEP-141 receiver. The method name is the protocol hook; no standards crate is required.
#[near]
impl Vault {
    pub fn ft_on_transfer(
        &mut self,
        sender_id: AccountId,
        amount: U128,
        msg: String,
    ) -> PromiseOrValue<U128> {
        self.ensure_processing_idle();

        let offer_count = self
            .counter_offers
            .as_ref()
            .map(|offers| offers.len())
            .unwrap_or(0);
        let parsed_accept = near_sdk::serde_json::from_str::<ApplyCounterOfferMessage>(&msg)
            .ok()
            .filter(|parsed| parsed.action == APPLY_COUNTER_OFFER_ACTION);
        let is_direct_accept = parsed_accept.is_some()
            && self
                .liquidity_request
                .as_ref()
                .map(|request| request.amount == amount)
                .unwrap_or(false);
        let evicts =
            parsed_accept.is_some() && !is_direct_accept && offer_count >= MAX_COUNTER_OFFERS;
        let refund_count = if is_direct_accept { offer_count } else { 0 };
        self.require_prepaid_gas(prepaid_gas_for_ft_on_transfer(refund_count, evicts));

        log_event!(
            "ft_on_transfer",
            near_sdk::serde_json::json!({
                "vault": env::current_account_id(),
                "sender": sender_id,
                "amount": amount.0.to_string(),
                "msg": msg
            })
        );

        // Try ApplyCounterOffer
        if let Ok(parsed) = near_sdk::serde_json::from_str::<ApplyCounterOfferMessage>(&msg) {
            if parsed.action == APPLY_COUNTER_OFFER_ACTION {
                let is_direct_accept = self
                    .liquidity_request
                    .as_ref()
                    .map(|request| request.amount == amount)
                    .unwrap_or(false);

                let token_contract = env::predecessor_account_id();
                let result = if is_direct_accept {
                    self.try_accept_liquidity_request(
                        sender_id.clone(),
                        amount,
                        parsed.clone(),
                        token_contract,
                    )
                } else {
                    self.try_add_counter_offer(sender_id.clone(), amount, parsed, token_contract)
                };

                return match result {
                    Ok(_) => PromiseOrValue::Value(U128(0)),
                    Err(_) => PromiseOrValue::Value(amount),
                };
            }
        }

        // Invalid or unknown message — keep tokens but ignore
        PromiseOrValue::Value(amount)
    }
}
