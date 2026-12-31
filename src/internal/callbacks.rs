use near_sdk::{env, PromiseError};

/// Bound for cross-contract callback payloads read with `promise_result_checked`.
/// Staked-balance and transfer receipts are far smaller; the cap avoids an unbounded register read.
pub(crate) const MAX_CALLBACK_RESULT_BYTES: usize = 64 * 1024;

pub(crate) fn callback_result(index: u64) -> Result<Vec<u8>, PromiseError> {
    env::promise_result_checked(index, MAX_CALLBACK_RESULT_BYTES)
}
