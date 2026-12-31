use crate::contract::Vault;
use crate::types::STORAGE_BUFFER;
use near_sdk::{env, NearToken};

impl Vault {
    /// Calculates the total storage cost for the contract, including a reserved buffer.
    /// This is used to prevent accidental contract deletion when reducing balance.
    pub(crate) fn get_storage_cost(&self) -> u128 {
        let actual_cost = env::storage_byte_cost().as_yoctonear() * env::storage_usage() as u128;
        actual_cost + STORAGE_BUFFER
    }

    /// Returns the NEAR balance available for operations, after reserving storage buffer.
    pub(crate) fn get_available_balance(&self) -> NearToken {
        let total = env::account_balance().as_yoctonear();
        let available = total.saturating_sub(self.get_storage_cost());
        NearToken::from_yoctonear(available)
    }
}
