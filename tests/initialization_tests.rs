#![cfg(feature = "integration-test")]

#[path = "test_utils.rs"]
mod test_utils;

use near_workspaces::{network::Sandbox, Account, Worker};
use serde_json::json;
use test_utils::{initialize_test_vault, TEST_VAULT_CODE_HASH};

#[tokio::test]
async fn test_vault_initialization() -> anyhow::Result<()> {
    let worker: Worker<Sandbox> = near_workspaces::sandbox().await?;
    let owner: Account = worker.root_account().unwrap();

    // Instantiate the vault contract
    let res = initialize_test_vault(&owner).await?;

    // Assert contract call succeeded
    assert!(
        res.execution_result.is_success(),
        "Contract call failed: {:?}",
        res.execution_result
    );

    // Check for emitted event log
    let logs = res.execution_result.logs();
    assert!(
        logs.iter().any(|log| log.contains("vault_created")),
        "Expected 'vault_created' log not found. Logs: {:?}",
        logs
    );

    let global_contract_id: serde_json::Value =
        res.contract.view("get_global_contract_id").await?.json()?;
    assert_eq!(
        global_contract_id,
        json!({ "hash": TEST_VAULT_CODE_HASH }),
        "vault should expose the immutable code hash it was created from"
    );
    Ok(())
}

#[tokio::test]
async fn test_vault_initialization_rejects_account_id_global_contract() -> anyhow::Result<()> {
    let worker: Worker<Sandbox> = near_workspaces::sandbox().await?;
    let owner: Account = worker.root_account().unwrap();
    let vault_wasm = std::fs::read("tests/res/vault.wasm")?;
    let vault = owner.deploy(&vault_wasm).await?.into_result()?;

    let res = vault
        .call("new")
        .args_json(json!({
            "owner": owner.id(),
            "index": 0,
            "global_contract_id": { "account_id": "vault.near" }
        }))
        .transact()
        .await?;

    let failure = format!("{:?}", res.failures());
    assert!(
        failure.contains("Only immutable code-hash global contracts are supported"),
        "expected account-id global contracts to be rejected, got: {failure}"
    );
    Ok(())
}
