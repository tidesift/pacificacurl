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

/// Lake vault summary returned by `GET /api/v1/lake/list`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LakeInfo {
  /// Lake vault Solana address.
  lake: SolanaPubkey,
  /// Display name of the vault.
  #[view(get(const = false))]
  name: Utf8Bytes,
  /// Optional vault description.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  description: Option<Utf8Bytes>,
  /// Optional manager account public key (`None` before manager claim).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  manager: Option<SolanaPubkey>,
  /// Total value locked / vault equity.
  equity: Decimal,
  /// Maximum allowed cumulative deposits.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  deposit_cap: Option<Decimal>,
  /// Whether deposits require depositor whitelisting.
  #[cfg_attr(feature = "serde", serde(default))]
  whitelisted_only: bool,
  /// Vault creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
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
