use crate::log_event;
use crate::types::{
    AcceptedOffer, CounterOffer, Liquidation, LiquidityRequest, ProcessingState, RefundEntry,
    StorageKey, UnstakeEntry,
};
use near_sdk::collections::{UnorderedMap, UnorderedSet};
use near_sdk::{env, near, AccountId, CryptoHash, GlobalContractId, PanicOnDefault};

/// Represents the complete on-chain state of a single SudoStake vault instance.
/// A vault allows its owner to stake NEAR, request liquidity against it, and manage repayments or liquidation flows.
#[near(contract_state)]
#[derive(PanicOnDefault)]
pub struct Vault {
    /// Account ID of the vault owner (the borrower/staker).
    pub owner: AccountId,
    /// Vault index assigned by the factory at creation (used to generate subaccount name).
    pub index: u64,
    /// Immutable NEP-0591 code hash this vault was created from.
    pub code_hash: CryptoHash,
    /// Set of validators currently holding delegated stake from this vault.
    pub active_validators: UnorderedSet<AccountId>,
    /// Tracks unstaked NEAR and the epoch in which each unstake was requested, grouped per validator.
    pub unstake_entries: UnorderedMap<AccountId, UnstakeEntry>,
    /// Current active liquidity request posted by the vault owner. Only one may exist at a time.
    pub liquidity_request: Option<LiquidityRequest>,
    /// Active counter offers submitted by lenders in response to the open liquidity request.
    /// This map is cleared when an offer is accepted or the request is canceled.
    pub counter_offers: Option<UnorderedMap<AccountId, CounterOffer>>,
    /// Details of the lender whose offer was accepted, marking the loan as active and enforceable.
    pub accepted_offer: Option<AcceptedOffer>,
    /// Tracks how much NEAR has been liquidated so far, once the loan defaults past its expiry.
    pub liquidation: Option<Liquidation>,
    /// Stores refund entries that failed (e.g., due to `ft_transfer` rejections),
    /// allowing them to be retried later by the vault owner or proposer.
    pub refund_list: UnorderedMap<u64, RefundEntry>,
    /// Monotonically increasing counter used as a key for refund entries, ensuring deterministic order.
    pub refund_nonce: u64,
    /// Current long-running operation in progress (e.g., repay, claim, or undelegate).
    pub processing_state: ProcessingState,
    /// Block timestamp of when the current processing state began. Used to detect stale locks.
    pub processing_since: u64,
    /// Flag indicating whether this vault is listed for public takeover.
    /// If true, anyone can buy this vault by paying the listed takeover fee.
    pub is_listed_for_takeover: bool,
}

#[near]
impl Vault {
    /// Initializes a new vault instance with the specified owner, index, and global contract id.
    /// This method is callable only once per vault contract (via `#[init]`).
    ///
    /// The factory is expected to call `new(owner, index, global_contract_id)` after attaching
    /// the vault WASM as a NEP-0591 global contract.
    #[init]
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn new(owner: AccountId, index: u64, global_contract_id: GlobalContractId) -> Self {
        assert!(
            !env::storage_has_key(b"STATE"),
            "Contract already initialized"
        );

        let code_hash = extract_immutable_code_hash(&global_contract_id);
        let global_contract_id = GlobalContractId::CodeHash(code_hash);

        log_event!(
            "vault_created",
            near_sdk::serde_json::json!({
                "vault": env::current_account_id(),
                "owner": owner,
                "index": index,
                "global_contract_id": global_contract_id
            })
        );

        Self {
            owner,
            index,
            code_hash,
            active_validators: UnorderedSet::new(StorageKey::ActiveValidators),
            unstake_entries: UnorderedMap::new(StorageKey::UnstakeEntries),
            liquidity_request: None,
            counter_offers: None,
            accepted_offer: None,
            liquidation: None,
            refund_list: UnorderedMap::new(StorageKey::RefundList),
            refund_nonce: 0,
            processing_state: ProcessingState::Idle,
            processing_since: 0,
            is_listed_for_takeover: false,
        }
    }
}

impl Vault {
    /// Returns the immutable global contract identifier this vault was created from.
    pub(crate) fn stored_global_contract_id(&self) -> GlobalContractId {
        GlobalContractId::CodeHash(self.code_hash)
    }
}

/// Accepts only an immutable code-hash global contract.
///
/// Account-id global contracts are rejected because the code behind that account
/// can change after the vault is minted.
pub(crate) fn extract_immutable_code_hash(global_contract_id: &GlobalContractId) -> CryptoHash {
    match global_contract_id {
        GlobalContractId::CodeHash(code_hash) => *code_hash,
        GlobalContractId::AccountId(_) => {
            env::panic_str("Only immutable code-hash global contracts are supported")
        }
    }
}

#[cfg(feature = "integration-test")]
#[near]
impl Vault {
    /// Test-only method: overrides the timestamp of the accepted offer.
    /// This is used to simulate time-based behaviors such as loan expiry and liquidation.
    pub fn set_accepted_offer_timestamp(&mut self, timestamp: u64) {
        if let Some(offer) = &mut self.accepted_offer {
            offer.accepted_at = timestamp;
        } else {
            env::panic_str("No accepted offer found");
        }
    }
}
