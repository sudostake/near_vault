#![allow(dead_code)]

use crate::contract::Vault;
use crate::contract::VaultExt;
use crate::log_event;
use crate::types::prepaid_gas_for_refunds;
use near_sdk::near;
use near_sdk::{assert_one_yocto, env, require};

#[near]
impl Vault {
    #[payable]
    pub fn cancel_liquidity_request(&mut self) {
        // Require 1 yoctoNEAR for access control
        assert_one_yocto();

        // Must be the vault owner
        require!(
            env::predecessor_account_id() == self.owner,
            "Only the vault owner can cancel the liquidity request"
        );

        // Must have an active liquidity request
        let token = self
            .liquidity_request
            .as_ref()
            .expect("No active liquidity request")
            .token
            .clone();

        // Cannot cancel after an offer has been accepted
        require!(
            self.accepted_offer.is_none(),
            "Cannot cancel after an offer has been accepted"
        );

        self.ensure_processing_idle();
        let refund_count = self
            .counter_offers
            .as_ref()
            .map(|offers| offers.len())
            .unwrap_or(0);
        self.require_prepaid_gas(prepaid_gas_for_refunds(refund_count));

        // Refund all counter offers
        self.refund_all_counter_offers(token);

        // Clean up state
        self.liquidity_request = None;

        // Emit liquidity_request_cancelled event
        log_event!(
            "liquidity_request_cancelled",
            near_sdk::serde_json::json!({
               "vault": env::current_account_id()
            })
        );
    }
}
