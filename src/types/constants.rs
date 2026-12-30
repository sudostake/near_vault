//! Gas and protocol-wide constants.

use near_sdk::EpochHeight;

/// Number of yoctoNEAR in one NEAR.
pub const YOCTO_PER_NEAR: u128 = 10u128.pow(24);
/// NEAR held above storage staking so the vault can prepay gas after the owner
/// withdraws the spendable balance. Nearcore 2.14 prices gas at about 10^11
/// yoctoNEAR per gas. After right-sizing, the largest liquidation receipt is
/// well below 180 Tgas, but two NEAR still leaves room for a 300 Tgas prepaid
/// call without dropping the account below its storage requirement.
pub const STORAGE_BUFFER: u128 = 2 * YOCTO_PER_NEAR;
/// Number of epochs required before unstaked NEAR becomes withdrawable.
pub const NUM_EPOCHS_TO_UNLOCK: EpochHeight = 4;
/// Epochs after which failed refunds expire.
pub const REFUND_EXPIRY_EPOCHS: EpochHeight = 4;
/// Maximum number of active counter offers stored per vault.
#[cfg(not(feature = "gas-measure"))]
pub const MAX_COUNTER_OFFERS: u64 = 7;
/// Temporary ceiling used only to re-measure accept/cancel refund paths.
#[cfg(feature = "gas-measure")]
pub const MAX_COUNTER_OFFERS: u64 = 32;
/// Maximum number of validators a vault can actively stake with.
/// Scratch builds used for gas-scaling measurements may raise this via `gas-measure`.
#[cfg(not(feature = "gas-measure"))]
pub const MAX_ACTIVE_VALIDATORS: u64 = 2;
/// Temporary ceiling used only to re-measure process_claims at N>2.
#[cfg(feature = "gas-measure")]
pub const MAX_ACTIVE_VALIDATORS: u64 = 16;
/// Number of nanoseconds in one second.
pub const NANOS_PER_SECOND: u64 = 1_000_000_000;
/// Time in nanoseconds before a processing lock becomes stale.
pub const LOCK_TIMEOUT: u64 = 30 * 60 * NANOS_PER_SECOND; // 30 minutes
/// Maximum supported loan duration in seconds.
/// Computed so that `duration * 1e9` stays within `u64::MAX` for timestamp math.
pub const MAX_LOAN_DURATION: u64 = u64::MAX / NANOS_PER_SECOND - 1;
