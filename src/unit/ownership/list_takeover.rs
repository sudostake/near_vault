use crate::types::ProcessingState;
use crate::unit::test_utils::{alice, get_context, new_test_vault, owner};
use near_sdk::{test_utils::get_logs, testing_env, NearToken};

#[test]
fn test_list_for_takeover_success() {
    let context = get_context(
        owner(),
        NearToken::from_near(10),
        Some(NearToken::from_yoctonear(1)),
    );
    testing_env!(context);

    let mut vault = new_test_vault(owner(), 0);
    assert!(!vault.is_listed_for_takeover);
    vault.list_for_takeover();
    assert!(vault.is_listed_for_takeover);

    let logs = get_logs();
    assert!(
        logs.iter()
            .any(|log| log.contains("vault_listed_for_takeover")),
        "Expected log not found. Logs: {:?}",
        logs
    );
}

#[test]
#[should_panic(expected = "Requires attached deposit of exactly 1 yoctoNEAR")]
fn test_list_for_takeover_requires_1yocto() {
    let context = get_context(
        owner(),
        NearToken::from_near(10),
        None, // no deposit
    );
    testing_env!(context);

    let mut vault = new_test_vault(owner(), 0);
    vault.list_for_takeover();
}

#[test]
#[should_panic(expected = "Only the vault owner can list the vault for takeover")]
fn test_list_for_takeover_requires_owner() {
    let context = get_context(
        alice(), // not the owner
        NearToken::from_near(10),
        Some(NearToken::from_yoctonear(1)),
    );
    testing_env!(context);

    let mut vault = new_test_vault(owner(), 0);
    vault.list_for_takeover();
}

#[test]
#[should_panic(expected = "Vault is already listed for takeover")]
fn test_list_for_takeover_fails_if_already_listed() {
    let context = get_context(
        owner(),
        NearToken::from_near(10),
        Some(NearToken::from_yoctonear(1)),
    );
    testing_env!(context);

    let mut vault = new_test_vault(owner(), 0);
    vault.list_for_takeover();
    vault.list_for_takeover(); // triggers panic
}

#[test]
#[should_panic(expected = "Vault busy with ClaimVault")]
fn test_list_for_takeover_rejects_during_pending_takeover() {
    let context = get_context(
        owner(),
        NearToken::from_near(10),
        Some(NearToken::from_yoctonear(1)),
    );
    testing_env!(context);

    let mut vault = new_test_vault(owner(), 0);
    vault.processing_state = ProcessingState::ClaimVault;

    vault.list_for_takeover();
}
