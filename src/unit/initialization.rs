use crate::unit::test_utils::{
    alice, get_context, new_test_vault, test_code_hash, test_global_contract_id,
};
use near_sdk::{testing_env, GlobalContractId, NearToken};

#[test]
fn test_vault_initialization() {
    // Set up mock context
    let context = get_context(alice(), NearToken::from_near(10), None);
    testing_env!(context);

    // Initialize the contract
    let vault = new_test_vault(alice(), 0);

    // Check basic fields
    assert_eq!(vault.owner, alice());
    assert_eq!(vault.index, 0);
    assert_eq!(vault.code_hash, test_code_hash());
    assert_eq!(vault.get_owner(), alice());
    assert_eq!(vault.get_index(), 0);
    assert_eq!(vault.get_global_contract_id(), test_global_contract_id());

    // Check validators are initialized as empty
    assert!(vault.active_validators.is_empty());
    assert!(vault.unstake_entries.is_empty());
}

#[test]
#[should_panic(expected = "Only immutable code-hash global contracts are supported")]
fn test_vault_initialization_rejects_account_id_global_contract() {
    let context = get_context(alice(), NearToken::from_near(10), None);
    testing_env!(context);

    let _vault = crate::contract::Vault::new(
        alice(),
        0,
        GlobalContractId::AccountId("vault.near".parse().unwrap()),
    );
}
