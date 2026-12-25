//! Lake (vault) listing, creation, deposit, withdrawal, and manager administration REST models
//! (`/api/v1/lake/*`).

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  ids::{SolanaPubkey, Symbol, TimestampMs},
};

/// Optional Lake vault configuration parameters returned inside [`LakeInfo::config`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LakeConfig {
  /// Optional LP deposit cap in USDC.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  deposit_cap: Option<Decimal>,
  /// Optional manager performance fee fraction.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  manager_profit_share: Option<Decimal>,
  /// Optional manager loss share fraction.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  manager_loss_share: Option<Decimal>,
  /// Optional minimum deposit lock duration in milliseconds (may be negative on Testnet).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  deposit_min_duration_ms: Option<i64>,
  /// Optional required manager balance ratio.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  manager_min_balance_portion: Option<Decimal>,
  /// Optional manager liquidation / halt balance ratio trigger.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  manager_liquidation_balance_portion: Option<Decimal>,
  /// Optional withdrawal cycle period in seconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  withdraw_window_s: Option<u64>,
  /// Optional open withdrawal duration per cycle in seconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  withdraw_duration_s: Option<u64>,
  /// Optional withdrawal notification lead period in hours.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  withdrawal_notify_period_hours: Option<u64>,
}

/// Lake vault summary returned inside [`LakeListResponse::lakes`] by `GET /api/v1/lake/list`.
///
/// Address fields (`address`, `creator`, `manager`, `referrer`) are stored as [`Utf8Bytes`]
/// because Pacifica supports both Solana Base58 and `0x`-prefixed EVM wallet addresses.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LakeInfo {
  /// Lake vault account address.
  #[view(get(const = false))]
  address: Utf8Bytes,
  /// Vault creator wallet address (Solana Base58 or EVM `0x`).
  #[view(get(const = false))]
  creator: Utf8Bytes,
  /// Optional current manager address (`None` before manager claim).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  manager: Option<Utf8Bytes>,
  /// Optional vault display nickname.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  nickname: Option<Utf8Bytes>,
  /// Total LP shares outstanding.
  lp_shares: Decimal,
  /// Total manager shares outstanding.
  manager_shares: Decimal,
  /// Balance attributed to LP shares.
  lp_balance: Decimal,
  /// Balance attributed to manager shares.
  manager_balance: Decimal,
  /// Most recent equity snapshot used for vault accounting.
  last_checked_equity: Decimal,
  /// High-water mark for performance fee accounting.
  high_watermark: Decimal,
  /// Vault creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Optional referrer address if a referral code was claimed.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  referrer: Option<Utf8Bytes>,
  /// Optional share balance for the queried account when `account` is passed to `/lake/list`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  user_share: Option<Decimal>,
  /// Optional vault configuration parameters.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  config: Option<LakeConfig>,
}

/// Response `data` wrapper returned by `GET /api/v1/lake/list` (`{ "lakes": [...] }`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LakeListResponse {
  /// Available Lake vaults ordered by creation time descending.
  #[view(get(const = false))]
  lakes: ThinVec<LakeInfo>,
}

/// Request payload for `POST /api/v1/lake/create` (`type: "create_lake"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateLakeRequest {
  /// Display name for the new Lake vault.
  #[view(new(into), get(const = false))]
  name: Utf8Bytes,
  /// Optional vault description.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  description: Option<Utf8Bytes>,
  /// Optional initial deposit cap in USDC.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  deposit_cap: Option<Decimal>,
  /// Restrict deposits to whitelisted accounts when `true`.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  whitelisted_only: bool,
}

/// Request payload for `POST /api/v1/lake/claim_referral_code`
/// (`type: "claim_lake_referral_code"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ClaimLakeReferralCodeRequest {
  /// Target Lake vault address.
  lake: SolanaPubkey,
  /// Referral code to claim.
  #[view(new(into), get(const = false))]
  referral_code: Utf8Bytes,
}

/// Request payload for `POST /api/v1/lake/deposit` (`type: "deposit_lake"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LakeDepositRequest {
  /// Target Lake vault address.
  lake: SolanaPubkey,
  /// USDC amount to deposit.
  amount: Decimal,
}

/// Request payload for `POST /api/v1/lake/claim_manager` (`type: "claim_lake_manager"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ClaimLakeManagerRequest {
  /// Target Lake vault address.
  lake: SolanaPubkey,
}

/// Request payload for `POST /api/v1/lake/withdraw` (`type: "withdraw_lake"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LakeWithdrawRequest {
  /// Target Lake vault address.
  lake: SolanaPubkey,
  /// USDC amount to withdraw.
  amount: Decimal,
}

/// Request payload for `POST /api/v1/lake/update_deposit_cap` (`type: "update_lake_deposit_cap"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateLakeDepositCapRequest {
  /// Target Lake vault address.
  lake: SolanaPubkey,
  /// New deposit cap in USDC.
  deposit_cap: Decimal,
}

/// Request payload for `POST /api/v1/lake/{add_whitelist,remove_whitelist}`
/// (`type: "add_lake_whitelist"` / `"remove_lake_whitelist"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LakeWhitelistRequest {
  /// Target Lake vault address.
  lake: SolanaPubkey,
  /// Accounts to add to or remove from the vault depositor whitelist.
  #[view(get(const = false))]
  addresses: ThinVec<SolanaPubkey>,
}

/// Request payload for `POST /api/v1/lake/{add_blacklist,remove_blacklist}`
/// (`type: "add_lake_blacklist"` / `"remove_lake_blacklist"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LakeBlacklistRequest {
  /// Target Lake vault address.
  lake: SolanaPubkey,
  /// Optional blocked symbols.
  #[view(default(value = ThinVec::empty()), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  symbols: ThinVec<Symbol>,
  /// Optional blocked account addresses.
  #[view(default(value = ThinVec::empty()), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  addresses: ThinVec<SolanaPubkey>,
}

/// Request payload for `POST /api/v1/lake/{add_max_leverage,remove_max_leverage}`
/// (`type: "add_lake_max_leverage"` / `"remove_lake_max_leverage"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LakeMaxLeverageRequest {
  /// Target Lake vault address.
  lake: SolanaPubkey,
  /// Target market symbol.
  symbol: Symbol,
  /// Maximum leverage cap to enforce (omitted when removing an existing cap).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_leverage: Option<u32>,
}
