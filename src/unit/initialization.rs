use super::test_utils::{alice, get_context, new_test_vault, test_global_contract_id};
use near_sdk::{testing_env, NearToken};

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
    assert_eq!(vault.global_contract_id, test_global_contract_id());
    assert_eq!(vault.get_owner(), alice());
    assert_eq!(vault.get_index(), 0);
    assert_eq!(vault.get_global_contract_id(), test_global_contract_id());

    // Check validators are initialized as empty
    assert!(vault.active_validators.is_empty());
    assert!(vault.unstake_entries.is_empty());
}
