use crate::contract::Vault;
use crate::log_event;
use crate::types::{ProcessingState, LOCK_TIMEOUT};
use near_sdk::{env, require, Gas};

impl Vault {
    /// Abort before any lock or state mutation when the receipt cannot pay for
    /// the static reservations this call is about to schedule.
    pub(crate) fn require_prepaid_gas(&self, required: Gas) {
        let attached = env::prepaid_gas();
        require!(
            attached >= required,
            format!(
                "Insufficient prepaid gas: attached {} Tgas, required {} Tgas",
                attached.as_tgas(),
                required.as_tgas()
            )
        );
    }

    /// Logs a checkpoint showing the remaining prepaid gas for debugging purposes.
    /// The `method` argument tags the checkpoint for traceability.
    pub(crate) fn log_gas_checkpoint(&self, method: &str) {
        let gas_left = env::prepaid_gas().as_gas() - env::used_gas().as_gas();
        log_event!(
            "gas_check",
            near_sdk::serde_json::json!({
                "method": method,
                "gas_left": gas_left
            })
        );
    }

    fn refresh_processing_state_if_stale(&mut self, now: u64) {
        if self.processing_state == ProcessingState::Idle {
            return;
        }

        let elapsed = now.saturating_sub(self.processing_since);
        if elapsed >= LOCK_TIMEOUT {
            self.processing_state = ProcessingState::Idle;
            self.processing_since = 0;
        }
    }

    /// Ensures that no other long-running operation is currently holding the processing lock.
    /// Releases stale locks automatically and returns the current block timestamp for reuse.
    pub(crate) fn ensure_processing_idle(&mut self) -> u64 {
        let now = env::block_timestamp();
        self.refresh_processing_state_if_stale(now);

        require!(
            self.processing_state == ProcessingState::Idle,
            format!("Vault busy with {:?}", self.processing_state)
        );

        now
    }

    /// Attempts to acquire the global processing lock for a long-running operation (e.g., repay or claim).
    ///
    /// - Automatically releases stale locks if `LOCK_TIMEOUT` has passed.
    /// - Aborts if another operation is currently in progress.
    /// - Logs a `lock_acquired` event.
    pub(crate) fn acquire_processing_lock(&mut self, kind: ProcessingState) {
        assert!(kind != ProcessingState::Idle, "Cannot lock with Idle");

        let now = self.ensure_processing_idle();

        self.processing_state = kind;
        self.processing_since = now;

        log_event!(
            "lock_acquired",
            near_sdk::serde_json::json!({
                "vault": env::current_account_id(),
                "kind": format!("{:?}", kind),
                "timestamp": now
            })
        );
    }

    /// Releases the currently held processing lock and resets the state to Idle.
    /// Logs a `lock_released` event with a timestamp.
    pub(crate) fn release_processing_lock(&mut self) {
        let now = env::block_timestamp();

        log_event!(
            "lock_released",
            near_sdk::serde_json::json!({
                "vault": env::current_account_id(),
                "kind": format!("{:?}", self.processing_state),
                "timestamp": now
            })
        );

        self.processing_state = ProcessingState::Idle;
        self.processing_since = 0;
    }
}
