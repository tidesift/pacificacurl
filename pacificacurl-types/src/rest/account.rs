//! Private account, unified margin, positions, Builder Program approvals, agent keys,
//! subaccounts, 2FA, and history REST models (`/api/v1/account/*`, `/api/v1/positions`,
//! `/api/v1/agent/*`).

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{BalanceEventType, OrderSide, PrivacyMode},
  ids::{BuilderCode, HistoryId, LastId, SolanaPubkey, SolanaSignature, Symbol, TimestampMs},
};

/// Per-asset spot balance entry returned inside [`AccountInfo::spot_balances`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountSpotBalance {
  /// Spot asset symbol.
  symbol: Symbol,
  /// Total spot asset quantity held.
  amount: Decimal,
  /// Quantity currently available to withdraw.
  available_to_withdraw: Decimal,
  /// Quantity held in pending status.
  pending_balance: Decimal,
  /// USD value of withdrawals and outbound subaccount transfers made since 00:00 UTC.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  daily_withdraw_amount_usd: Option<Decimal>,
  /// Effective deposit cap in USD for this spot asset.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  effective_daily_deposit_limit_usd: Option<Decimal>,
  /// Effective daily withdrawal limit in USD for this spot asset.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  effective_daily_withdraw_limit_usd: Option<Decimal>,
}

/// Account equity, balance, margin, and active item counts returned by `GET /api/v1/account`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountInfo {
  /// Settled USDC balance.
  balance: Decimal,
  /// Current account fee tier index.
  fee_level: u32,
  /// Current maker fee rate for this account.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  maker_fee: Option<Decimal>,
  /// Current taker fee rate for this account.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  taker_fee: Option<Decimal>,
  /// Total account equity (`balance + unrealized PnL + spot collateral`).
  account_equity: Decimal,
  /// Available margin to open new positions or orders.
  available_to_spend: Decimal,
  /// Available balance eligible for withdrawal.
  available_to_withdraw: Decimal,
  /// Pending unconfirmed deposit/withdrawal balance.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pending_balance: Option<Decimal>,
  /// USD value of USDC withdrawals and outbound subaccount transfers since 00:00 UTC.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  daily_withdraw_amount_usd: Option<Decimal>,
  /// Effective USDC deposit cap in USD.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  effective_daily_deposit_limit_usd: Option<Decimal>,
  /// Effective USDC daily withdrawal limit in USD.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  effective_daily_withdraw_limit_usd: Option<Decimal>,
  /// Accrued loan interest not yet repaid.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pending_interest: Option<Decimal>,
  /// Total USD value of spot assets used as unified-margin collateral.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_collateral: Option<Decimal>,
  /// Cross-margin equity after unified-margin collateral rules (`None` if not applicable).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cross_account_equity: Option<Decimal>,
  /// Raw marked-to-market USD value of positive spot balances before haircuts.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_market_value: Option<Decimal>,
  /// Equity locked in open Print orders (returned when `full=true`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  print_order_equity: Option<Decimal>,
  /// Aggregate total equity including Print orders (returned when `full=true`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  total_account_equity: Option<Decimal>,
  /// Total margin currently allocated across open positions.
  total_margin_used: Decimal,
  /// Cross-margin maintenance margin requirement (MMR).
  cross_mmr: Decimal,
  /// Number of currently open perpetual positions.
  positions_count: u64,
  /// Number of currently open resting orders.
  orders_count: u64,
  /// Number of currently active stop orders.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_orders_count: Option<u64>,
  /// Last account update timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  updated_at: Option<TimestampMs>,
  /// Optional flag indicating whether last-trade-price is used for stop orders.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  use_ltp_for_stop_orders: Option<bool>,
  /// Spot asset balances held by the account.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  spot_balances: ThinVec<AccountSpotBalance>,
}

/// Per-symbol margin mode and leverage entry inside [`AccountSettings`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SymbolMarginSetting {
  /// Market symbol.
  symbol: Symbol,
  /// Whether this market is set to isolated margin mode (`false` = cross margin).
  isolated: bool,
  /// Configured leverage multiplier for this market.
  leverage: u32,
  /// Setting creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Setting last-update timestamp in Unix milliseconds.
  updated_at: TimestampMs,
}

/// Per-asset spot collateral exclusion setting inside [`AccountSettings`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotAssetSetting {
  /// Spot asset symbol.
  symbol: Symbol,
  /// Whether this asset is excluded from unified margin collateral.
  unified_margin_excluded: bool,
}

/// Account settings snapshot returned by `GET /api/v1/account/settings`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountSettings {
  /// Optional override disabling money-market auto-lending.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  auto_lend_disabled: Option<bool>,
  /// Account visibility preference (`"none"`, `"private"`, `"anonymous"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  privacy_mode: Option<PrivacyMode>,
  /// Per-symbol margin mode and leverage settings.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  margin_settings: ThinVec<SymbolMarginSetting>,
  /// Per-asset spot unified-margin settings.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  spot_settings: ThinVec<SpotAssetSetting>,
}

/// Open perpetual position returned by `GET /api/v1/positions`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Position {
  /// Optional position UUID assigned when the position opens from flat.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  id: Option<Utf8Bytes>,
  /// Market symbol.
  symbol: Symbol,
  /// Position direction (`"bid"` for long, `"ask"` for short).
  side: OrderSide,
  /// Position size in base asset units.
  amount: Decimal,
  /// Volume-weighted average entry price.
  entry_price: Decimal,
  /// Allocated isolated margin (`"0"` or omitted for cross-margin positions).
  #[cfg_attr(feature = "serde", serde(default))]
  margin: Decimal,
  /// Cumulative funding paid since position open.
  funding: Decimal,
  /// Whether this position uses isolated margin mode.
  isolated: bool,
  /// Estimated liquidation price, or `None` when not applicable.
  #[cfg_attr(feature = "serde", serde(default))]
  liquidation_price: Option<Decimal>,
  /// Realized PnL since the position opened (includes trading fees and funding).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  realized_pnl: Option<Decimal>,
  /// Position open timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Last modification timestamp in Unix milliseconds.
  updated_at: TimestampMs,
  /// Optional monotonic Last ID for this `(account, symbol)` position (wire key `"li"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "li", default, skip_serializing_if = "Option::is_none")
  )]
  last_id: Option<LastId>,
}

/// Approved Builder Program authorization returned by `GET /api/v1/account/builder_codes/approvals`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderApproval {
  /// Approved builder code identifier.
  builder_code: BuilderCode,
  /// Human-readable builder description.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  description: Option<Utf8Bytes>,
  /// Maximum fee rate the user authorized this builder to charge.
  max_fee_rate: Decimal,
  /// Approval update timestamp in Unix milliseconds.
  updated_at: TimestampMs,
}

/// Signed request payload for `POST /api/v1/account/builder_codes/approve`
/// (`type: "approve_builder_code"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApproveBuilderCodeRequest {
  /// Builder code to approve.
  builder_code: BuilderCode,
  /// Maximum fee rate authorized for orders carrying `builder_code`.
  max_fee_rate: Decimal,
}

/// Signed request payload for `POST /api/v1/account/builder_codes/revoke`
/// (`type: "revoke_builder_code"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RevokeBuilderCodeRequest {
  /// Builder code to revoke.
  builder_code: BuilderCode,
}

/// Signed request payload for `POST /api/v1/agent/bind` (`type: "bind_agent_wallet"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BindAgentWalletRequest {
  /// Public key of the delegated trade-only agent wallet to bind.
  agent_wallet: SolanaPubkey,
}

/// API Config Key metadata (`PF-API-KEY`) returned by `POST /api/v1/account/api_keys`
/// (`list_api_keys`) and `create`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApiKeyInfo {
  /// API config key identifier or prefix.
  #[view(get(const = false))]
  api_key: Utf8Bytes,
  /// Optional human-readable label for the key.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  label: Option<Utf8Bytes>,
  /// Optional credit rate-limit tier associated with this key.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tier: Option<u32>,
  /// Key creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
}

/// Signed request payload for `POST /api/v1/account/api_keys/create` (`type: "create_api_key"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateApiKeyRequest {
  /// Optional human-readable label for the new API config key.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  label: Option<Utf8Bytes>,
}

/// Signed request payload for `POST /api/v1/account/api_keys/revoke` (`type: "revoke_api_key"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RevokeApiKeyRequest {
  /// API config key to revoke.
  #[view(new(into), get(const = false))]
  api_key: Utf8Bytes,
}

/// Signed request payload for `POST /api/v1/account/leverage` (`type: "update_leverage"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateLeverageRequest {
  /// Target market symbol.
  symbol: Symbol,
  /// Desired maximum leverage multiplier.
  leverage: u32,
}

/// Signed request payload for `POST /api/v1/account/margin` (`type: "update_margin_mode"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateMarginModeRequest {
  /// Target market symbol.
  symbol: Symbol,
  /// `true` for isolated margin mode, `false` for cross margin mode.
  is_isolated: bool,
}

/// Signed request payload for `POST /api/v1/account/isolated_margin`
/// (`type: "update_isolated_margin"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateIsolatedMarginRequest {
  /// Target market symbol.
  symbol: Symbol,
  /// Signed margin delta (positive adds margin, negative removes margin).
  amount: Decimal,
}

/// Signed request payload for `POST /api/v1/account/withdraw` (`type: "withdraw"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WithdrawRequest {
  /// USDC amount to withdraw.
  amount: Decimal,
  /// Optional TOTP 2FA verification code when 2FA is enabled.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  totp_code: Option<Utf8Bytes>,
}

/// Signed request payload for `POST /api/v1/account/spot/withdraw` (`type: "spot_withdraw"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotWithdrawRequest {
  /// Spot asset symbol to withdraw.
  symbol: Symbol,
  /// Asset amount to withdraw.
  amount: Decimal,
  /// Optional destination Solana address (defaults to the account owner when omitted).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  destination: Option<SolanaPubkey>,
  /// Optional TOTP 2FA verification code.
  #[view(option, default(value = None), get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  totp_code: Option<Utf8Bytes>,
}

/// Signed request payload for `POST /api/v1/account/spot/settings` (`type: "update_spot_settings"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateSpotSettingsRequest {
  /// Spot asset symbol.
  symbol: Symbol,
  /// Exclude this asset from unified margin collateral when `true`.
  unified_margin_excluded: bool,
}

/// Signed request payload for `POST /api/v1/account/auto_lending` (`type: "update_auto_lending"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateAutoLendingRequest {
  /// Disable money-market auto-lending when `true`.
  auto_lend_disabled: bool,
}

/// Signed request payload for `POST /api/v1/account/settings` (`type: "update_account_settings"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct UpdateAccountSettingsRequest {
  /// Optional privacy mode update.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  privacy_mode: Option<PrivacyMode>,
  /// Optional auto-lending disable flag.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  auto_lend_disabled: Option<bool>,
}

/// Account funding payment record returned by `GET /api/v1/funding/history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountFundingHistoryItem {
  /// History identifier for this funding payment.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  history_id: Option<HistoryId>,
  /// Market symbol.
  symbol: Symbol,
  /// Position side at settlement (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Position size at funding settlement.
  amount: Decimal,
  /// Signed funding payout (positive received, negative paid).
  payout: Decimal,
  /// Applied hourly funding rate.
  rate: Decimal,
  /// Settlement timestamp in Unix milliseconds.
  created_at: TimestampMs,
}

/// Equity / portfolio history point returned by `GET /api/v1/portfolio`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct EquityHistoryPoint {
  /// Account equity at `timestamp`.
  account_equity: Decimal,
  /// Cumulative PnL at `timestamp`.
  pnl: Decimal,
  /// Optional equity locked in Print orders at `timestamp`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  print_order_equity: Option<Decimal>,
  /// Optional spot equity component at `timestamp`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_equity: Option<Decimal>,
  /// Sample timestamp in Unix milliseconds.
  timestamp: TimestampMs,
}

/// Balance ledger entry returned by `GET /api/v1/account/balance/history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BalanceHistoryItem {
  /// Delta amount of this ledger entry.
  amount: Decimal,
  /// Resulting settled balance after this event.
  balance: Decimal,
  /// Resulting pending balance after this event.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  pending_balance: Option<Decimal>,
  /// Ledger event category.
  event_type: BalanceEventType,
  /// Event timestamp in Unix milliseconds.
  created_at: TimestampMs,
}

/// Per-asset spot collateral entry returned inside [`AccountLoanInfo::spot_balances`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountLoanSpotBalance {
  /// Spot asset symbol.
  symbol: Symbol,
  /// Spot balance quantity.
  amount: Decimal,
  /// Effective loan-to-value ratio used for collateral calculation.
  ltv_ratio: Decimal,
  /// Raw marked-to-market USD value of this positive spot balance.
  market_value: Decimal,
  /// Effective collateral contribution after LTV and cap rules.
  collateral_value: Decimal,
}

/// Per-account money-market borrow/lend state returned by `GET /api/v1/account/loan`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountLoanInfo {
  /// Current borrowed amount in USD.
  borrowed: Decimal,
  /// Accrued loan interest not yet repaid.
  pending_interest: Decimal,
  /// Ratio of borrowed amount to total spot collateral capacity.
  collateral_utilization: Decimal,
  /// Cumulative interest earned as a lender.
  total_interest_earned: Decimal,
  /// Cumulative interest paid as a borrower.
  total_interest_paid: Decimal,
  /// Spot balances with effective LTV and collateral values.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  spot_balances: ThinVec<AccountLoanSpotBalance>,
  /// Timestamp of last update in Unix milliseconds.
  updated_at: TimestampMs,
}

/// Per-asset spot collateral balance snapshot (used in spot balance queries and WS `account_info`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotBalanceItem {
  /// Spot asset symbol.
  symbol: Symbol,
  /// Total spot balance held.
  total: Decimal,
  /// Available (unlocked) spot balance.
  available: Decimal,
  /// Balance locked in open spot orders or pending withdrawals.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  locked: Option<Decimal>,
}

/// Spot deposit/withdrawal history item returned by
/// `GET /api/v1/account/spot/{pending_withdrawals,deposit_history,withdrawal_history}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotTransferHistoryItem {
  /// Spot asset symbol.
  symbol: Symbol,
  /// Transfer amount.
  amount: Decimal,
  /// Current settlement status string.
  #[view(get(const = false))]
  status: Utf8Bytes,
  /// Optional Solana transaction signature.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tx_signature: Option<SolanaSignature>,
  /// Record creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
}

/// Subaccount summary returned by `GET /api/v1/account/subaccount/list`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubaccountInfo {
  /// Subaccount Solana public key.
  subaccount: SolanaPubkey,
  /// Current USDC balance.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  balance: Option<Decimal>,
  /// Account fee tier index.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_level: Option<u32>,
  /// Creation timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  created_at: Option<TimestampMs>,
}

/// Dual-signed request body for `POST /api/v1/account/subaccount/create`.
///
/// Requires mutual Ed25519 signatures: `main_signature` signed over `subaccount_initiate` by the
/// parent account and `subaccount_signature` signed over `subaccount_confirm` by the subaccount.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateSubaccountRequest {
  /// Parent (main) account public key.
  main_account: SolanaPubkey,
  /// Subaccount public key being linked.
  subaccount: SolanaPubkey,
  /// Main account Ed25519 signature (`type: "subaccount_initiate"`).
  main_signature: SolanaSignature,
  /// Subaccount Ed25519 signature (`type: "subaccount_confirm"`).
  subaccount_signature: SolanaSignature,
  /// Request timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Optional signature validity window in milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expiry_window: Option<u64>,
}

/// Signed request payload for `POST /api/v1/account/subaccount/transfer`
/// (`type: "subaccount_transfer"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubaccountTransferRequest {
  /// Recipient account or subaccount public key.
  to_account: SolanaPubkey,
  /// USDC amount to transfer.
  amount: Decimal,
}

/// Signed request payload for `POST /api/v1/account/subaccount/spot_transfer`
/// (`type: "subaccount_spot_transfer"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SubaccountSpotTransferRequest {
  /// Recipient account or subaccount public key.
  to_account: SolanaPubkey,
  /// Spot asset symbol to transfer.
  symbol: Symbol,
  /// Spot asset quantity to transfer.
  amount: Decimal,
}

/// Two-factor authentication status returned by `/api/v1/account/2fa/status`
/// (`type: "two_factor_status"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TwoFactorStatusResponse {
  /// Whether any 2FA factor is currently enabled.
  enabled: bool,
  /// Whether TOTP authenticator is configured.
  #[cfg_attr(feature = "serde", serde(default))]
  totp_enabled: bool,
  /// Whether WebAuthn security keys are configured.
  #[cfg_attr(feature = "serde", serde(default))]
  webauthn_enabled: bool,
  /// Remaining unused recovery key count.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  recovery_keys_remaining: Option<u32>,
}

/// Account notification item returned by `/api/v1/account/notifications/*`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct NotificationItem {
  /// Notification identifier.
  id: u64,
  /// Notification title.
  #[view(get(const = false))]
  title: Utf8Bytes,
  /// Notification body text.
  #[view(get(const = false))]
  message: Utf8Bytes,
  /// Whether the notification has been read.
  read: bool,
  /// Notification timestamp in Unix milliseconds.
  created_at: TimestampMs,
}
