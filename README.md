# near_vault

NEAR vault contract for SudoStake. A factory mints one vault account per user and attaches this contract as a [NEP-0591](https://docs.near.org/smart-contracts/global-contracts) global contract. Each vault keeps its own state and records the exact global contract identifier it was created from.

This repository is the standalone split of `contracts/vault` from [sudostake/near_contracts](https://github.com/sudostake/near_contracts). It is meant to be published once, then referenced by [sudostake/near_vault_factory](https://github.com/sudostake/near_vault_factory).

## Initialization

The factory initializes every minted vault with:

```text
new(owner: AccountId, index: u64, global_contract_id: GlobalContractId)
```

`global_contract_id` replaces the old `version: u64` field. `new` accepts only an immutable code hash. An account-id global contract is rejected with `Only immutable code-hash global contracts are supported`, because the code behind that account can change after the vault is minted. The vault stores the validated hash and returns `GlobalContractId::CodeHash(...)` from `get_global_contract_id()` and `get_vault_state()`. JSON uses the near-sdk shape:

```json
{ "hash": "4reLvkAWfqk5fsqio1KLudk46cqRz9erQdaHkWZKMJDZ" }
```

`GlobalContractId` has been unconditionally available since near-sdk 5.25. The `global-contracts` feature is a no-op and is not enabled.

## Layout

```text
src/
  lib.rs                 crate root and module declarations
  contract.rs            Vault state, initialization, and the stored code hash
  events.rs              EVENT_JSON logging macro
  ext.rs                 cross-contract interfaces
  views.rs               read-only methods
  withdraw.rs            NEAR and NEP-141 withdrawals
  refunds.rs             refund callbacks and retry_refunds
  types/                 constants, gas reservations, messages, and structs
  internal/              balance, lock, refund, staking, and callback helpers
  staking/               delegate, undelegate, claim_unstaked
  liquidity/             request, cancel, accept, and cancel counter-offer
  ft/                    ft_on_transfer and its accept / counter-offer handlers
  loan/                  repay_loan and process_claims
  ownership/             transfer_ownership, takeover listing, claim_vault
  unit/                  unit tests grouped to match the modules above
```

Protocol constants live only in `src/types/constants.rs`. Gas reservations live in `src/types/gas.rs` and read those maxima instead of repeating `2` or `7`.

## What a vault does

- Ownership transfer (`transfer_ownership`)
- Native validator staking, undelegation, and withdrawal, with at most `MAX_ACTIVE_VALIDATORS` active validators (`delegate`, `undelegate`, `claim_unstaked`). Spendable balance keeps a `STORAGE_BUFFER` reserve above storage staking so liquidation receipts can still prepay gas after a full withdrawal.
- One open P2P liquidity request at a time (`request_liquidity`, `cancel_liquidity_request`)
- Loan funding and counter-offers through NEP-141 `ft_transfer_call` (`ft_on_transfer`)
- Owner acceptance of a counter-offer (`accept_counter_offer`) and lender cancellation (`cancel_counter_offer`)
- Repayment (`repay_loan`)
- Expiry liquidation (`process_claims`), including a processing lock and a refund retry queue (`retry_refunds`)
- Public takeover (`list_for_takeover`, `cancel_takeover`, `claim_vault`)
- Balance withdrawal in NEAR or NEP-141 (`withdraw_balance`)

Views: `get_vault_state`, `get_owner`, `get_index`, `get_global_contract_id`, `get_active_validators`, `get_unstake_entry`, `get_counter_offers`, `view_available_balance`, `view_storage_cost`, `get_refund_entries`.

## Not in this contract

[near_contracts#16](https://github.com/sudostake/near_contracts/issues/16) asks for `update_counter_offer(by_amount, operator)` so a lender can raise or lower an existing counter-offer while the request is pending. That method is not implemented here. A counter-offer locks fungible tokens that arrived through `ft_transfer_call`. Increasing the offer needs another token transfer, and decreasing it needs a refund of the difference. A plain method with a string amount cannot move those tokens safely. Lenders can still cancel and submit a new offer. A later change should add an explicit `ft_transfer_call` action for increases and a refunding method for decreases.

## Toolchain

- Rust 1.99.1, matching the reproducible image
- `near-sdk` 5.33.0 with the `legacy` feature (for `UnorderedMap` / `UnorderedSet`). The `abi` feature is left off because its schema crates are host-only and do not compile for `wasm32` in this release.
- `near-workspaces` 0.24.2 for sandbox tests
- NEP-0330 image `sourcescan/cargo-near:0.23.0-rust-1.99.1`

`legacy` stays on because the migrated collections use the older persistent map API. Replacing them with `near_sdk::store` would change the storage layout.

`.cargo/config.toml` passes `--cfg near` for `wasm32-unknown-unknown`. near-sdk 5.31 and later use that cfg to emit host calls such as `panic_utf8`. Without it, a reverted `require!` compiles to a bare Wasm trap and the receipt loses the panic message.

## Local setup

```bash
bash scripts/setup.sh
```

The setup script installs the host toolchain and, if it is missing, the prebuilt `cargo-near` 0.24.1 binary. Do not compile `cargo-near` from source.

## Checks

```bash
cargo fmt --all -- --check
cargo clippy --locked --all-targets --features integration-test -- -D warnings
cargo test --locked --lib
bash scripts/lint_contract.sh
cargo build --locked --target wasm32-unknown-unknown --release
```

Sandbox tests build a separate WASM with the `integration-test` feature (it exposes `set_accepted_offer_timestamp`) and need the NEAR sandbox kernel settings on Linux:

```bash
bash scripts/build_integration_wasm.sh
sudo bash scripts/set_kernel_params.sh
cargo test --locked --features integration-test --tests -- --test-threads=1
```

`third_party/wasm` holds the pinned staking-pool and fungible-token WASM used by those tests. `tests/res/vault.wasm` is generated and is not committed. Shared sandbox helpers live in `tests/common`. Integration tests import `MAX_ACTIVE_VALIDATORS`, `MAX_COUNTER_OFFERS`, and `YOCTO_PER_NEAR` from the contract crate.

## Deployment

Publish the release WASM as a global contract by code hash (immutable) or by account id (upgradable), then point the factory at that identifier. Reproducible builds use the image pinned in `Cargo.toml`:

```bash
cargo near build reproducible-wasm
```

That command runs inside Docker. Local non-reproducible WASM is `cargo build --target wasm32-unknown-unknown --release` or `bash scripts/build_contract.sh` when `cargo-near` is installed.
