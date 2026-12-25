//! Closed and open protocol enumerations for Pacifica REST and WebSocket APIs.

use core::time::Duration;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::error::ParseEnumError;

/// Market instrument category (`"perpetual"` or `"spot"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum InstrumentType {
  /// Linear perpetual futures contract (`"perpetual"`).
  #[view(str = "perpetual")]
  #[cfg_attr(feature = "serde", serde(rename = "perpetual"))]
  Perpetual,
  /// Spot market trading pair (`"spot"`).
  #[view(str = "spot")]
  #[cfg_attr(feature = "serde", serde(rename = "spot"))]
  Spot,
}

impl InstrumentType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "perpetual" => Ok(Self::Perpetual),
      "spot" => Ok(Self::Spot),
      _ => Err(ParseEnumError::new("InstrumentType")),
    }
  }
}

closed_str_enum_impls!(InstrumentType, ParseEnumError);

/// Supported execution venue mode on a market (`"orderbook"` or `"rfq"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ExecutionMode {
  /// Central limit order book execution (`"orderbook"`).
  #[view(str = "orderbook")]
  #[cfg_attr(feature = "serde", serde(rename = "orderbook"))]
  Orderbook,
  /// Request-for-quote execution (`"rfq"`).
  #[view(str = "rfq")]
  #[cfg_attr(feature = "serde", serde(rename = "rfq"))]
  Rfq,
}

impl ExecutionMode {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "orderbook" => Ok(Self::Orderbook),
      "rfq" => Ok(Self::Rfq),
      _ => Err(ParseEnumError::new("ExecutionMode")),
    }
  }
}

closed_str_enum_impls!(ExecutionMode, ParseEnumError);

/// Order and position side (`"bid"` for buy/long, `"ask"` for sell/short).
///
/// Distinct from [`TradeSide`], which uses four-way directional labels on executed trades.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OrderSide {
  /// Buy / long side (`"bid"`).
  #[view(str = "bid")]
  #[cfg_attr(feature = "serde", serde(rename = "bid"))]
  Bid,
  /// Sell / short side (`"ask"`).
  #[view(str = "ask")]
  #[cfg_attr(feature = "serde", serde(rename = "ask"))]
  Ask,
}

impl OrderSide {
  /// Returns the opposite side (`Bid` <-> `Ask`).
  #[inline]
  pub const fn opposite(self) -> Self {
    match self {
      Self::Bid => Self::Ask,
      Self::Ask => Self::Bid,
    }
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "bid" => Ok(Self::Bid),
      "ask" => Ok(Self::Ask),
      _ => Err(ParseEnumError::new("OrderSide")),
    }
  }
}

closed_str_enum_impls!(OrderSide, ParseEnumError);

/// Four-way directional side reported on public and private trades.
///
/// Distinct from [`OrderSide`] (`"bid"` / `"ask"`), which is used on order placement and positions.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TradeSide {
  /// Opening or increasing a long position (`"open_long"`).
  #[view(str = "open_long")]
  #[cfg_attr(feature = "serde", serde(rename = "open_long"))]
  OpenLong,
  /// Opening or increasing a short position (`"open_short"`).
  #[view(str = "open_short")]
  #[cfg_attr(feature = "serde", serde(rename = "open_short"))]
  OpenShort,
  /// Reducing or closing a long position (`"close_long"`).
  #[view(str = "close_long")]
  #[cfg_attr(feature = "serde", serde(rename = "close_long"))]
  CloseLong,
  /// Reducing or closing a short position (`"close_short"`).
  #[view(str = "close_short")]
  #[cfg_attr(feature = "serde", serde(rename = "close_short"))]
  CloseShort,
}

impl TradeSide {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "open_long" => Ok(Self::OpenLong),
      "open_short" => Ok(Self::OpenShort),
      "close_long" => Ok(Self::CloseLong),
      "close_short" => Ok(Self::CloseShort),
      _ => Err(ParseEnumError::new("TradeSide")),
    }
  }
}

closed_str_enum_impls!(TradeSide, ParseEnumError);

/// Liquidity role of a trade event (`"fulfill_taker"` or `"fulfill_maker"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TradeEventType {
  /// Taker liquidity-removing execution (`"fulfill_taker"`).
  #[view(str = "fulfill_taker")]
  #[cfg_attr(feature = "serde", serde(rename = "fulfill_taker"))]
  FulfillTaker,
  /// Maker liquidity-providing execution (`"fulfill_maker"`).
  #[view(str = "fulfill_maker")]
  #[cfg_attr(feature = "serde", serde(rename = "fulfill_maker"))]
  FulfillMaker,
}

impl TradeEventType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "fulfill_taker" => Ok(Self::FulfillTaker),
      "fulfill_maker" => Ok(Self::FulfillMaker),
      _ => Err(ParseEnumError::new("TradeEventType")),
    }
  }
}

closed_str_enum_impls!(TradeEventType, ParseEnumError);

/// Execution cause on public and private trades.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TradeCause {
  /// Regular user order fill (`"normal"`).
  #[view(str = "normal")]
  #[cfg_attr(feature = "serde", serde(rename = "normal"))]
  Normal,
  /// Generic liquidation fill (`"liquidation"`).
  #[view(str = "liquidation")]
  #[cfg_attr(feature = "serde", serde(rename = "liquidation"))]
  Liquidation,
  /// Orderbook market liquidation fill (`"market_liquidation"`).
  #[view(str = "market_liquidation")]
  #[cfg_attr(feature = "serde", serde(rename = "market_liquidation"))]
  MarketLiquidation,
  /// Backstop liquidator takeover fill (`"backstop_liquidation"`).
  #[view(str = "backstop_liquidation")]
  #[cfg_attr(feature = "serde", serde(rename = "backstop_liquidation"))]
  BackstopLiquidation,
  /// Settlement trade (`"settlement"`).
  #[view(str = "settlement")]
  #[cfg_attr(feature = "serde", serde(rename = "settlement"))]
  Settlement,
  /// Account insolvency liquidation fill (`"insolvency_liquidation"`).
  #[view(str = "insolvency_liquidation")]
  #[cfg_attr(feature = "serde", serde(rename = "insolvency_liquidation"))]
  InsolvencyLiquidation,
  /// Prediction game settlement fill (`"game_settlement"`).
  #[view(str = "game_settlement")]
  #[cfg_attr(feature = "serde", serde(rename = "game_settlement"))]
  GameSettlement,
  /// RFQ execution fill (`"fulfill_rfq"`).
  #[view(str = "fulfill_rfq")]
  #[cfg_attr(feature = "serde", serde(rename = "fulfill_rfq"))]
  FulfillRfq,
}

impl TradeCause {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "normal" => Ok(Self::Normal),
      "liquidation" => Ok(Self::Liquidation),
      "market_liquidation" => Ok(Self::MarketLiquidation),
      "backstop_liquidation" => Ok(Self::BackstopLiquidation),
      "settlement" => Ok(Self::Settlement),
      "insolvency_liquidation" => Ok(Self::InsolvencyLiquidation),
      "game_settlement" => Ok(Self::GameSettlement),
      "fulfill_rfq" => Ok(Self::FulfillRfq),
      _ => Err(ParseEnumError::new("TradeCause")),
    }
  }
}

closed_str_enum_impls!(TradeCause, ParseEnumError);

/// Order time-in-force policy (`"GTC"`, `"IOC"`, `"ALO"`, `"TOB"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TimeInForce {
  /// Good-til-cancelled (`"GTC"`).
  #[view(str = "GTC")]
  #[cfg_attr(feature = "serde", serde(rename = "GTC"))]
  Gtc,
  /// Immediate-or-cancel (`"IOC"`).
  #[view(str = "IOC")]
  #[cfg_attr(feature = "serde", serde(rename = "IOC"))]
  Ioc,
  /// Add-liquidity-only / post-only (`"ALO"`).
  #[view(str = "ALO")]
  #[cfg_attr(feature = "serde", serde(rename = "ALO"))]
  Alo,
  /// Top-of-book post-only (`"TOB"`).
  #[view(str = "TOB")]
  #[cfg_attr(feature = "serde", serde(rename = "TOB"))]
  Tob,
}

impl TimeInForce {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "GTC" => Ok(Self::Gtc),
      "IOC" => Ok(Self::Ioc),
      "ALO" => Ok(Self::Alo),
      "TOB" => Ok(Self::Tob),
      _ => Err(ParseEnumError::new("TimeInForce")),
    }
  }
}

closed_str_enum_impls!(TimeInForce, ParseEnumError);

/// Candlestick time interval supported by REST `/api/v1/kline*` and WS `candle` / `mark_price_candle`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum CandleInterval {
  /// 1-minute candle (`"1m"`).
  #[view(str = "1m")]
  #[cfg_attr(feature = "serde", serde(rename = "1m"))]
  M1,
  /// 3-minute candle (`"3m"`).
  #[view(str = "3m")]
  #[cfg_attr(feature = "serde", serde(rename = "3m"))]
  M3,
  /// 5-minute candle (`"5m"`).
  #[view(str = "5m")]
  #[cfg_attr(feature = "serde", serde(rename = "5m"))]
  M5,
  /// 15-minute candle (`"15m"`).
  #[view(str = "15m")]
  #[cfg_attr(feature = "serde", serde(rename = "15m"))]
  M15,
  /// 30-minute candle (`"30m"`).
  #[view(str = "30m")]
  #[cfg_attr(feature = "serde", serde(rename = "30m"))]
  M30,
  /// 1-hour candle (`"1h"`).
  #[view(str = "1h")]
  #[cfg_attr(feature = "serde", serde(rename = "1h"))]
  H1,
  /// 2-hour candle (`"2h"`).
  #[view(str = "2h")]
  #[cfg_attr(feature = "serde", serde(rename = "2h"))]
  H2,
  /// 4-hour candle (`"4h"`).
  #[view(str = "4h")]
  #[cfg_attr(feature = "serde", serde(rename = "4h"))]
  H4,
  /// 8-hour candle (`"8h"`).
  #[view(str = "8h")]
  #[cfg_attr(feature = "serde", serde(rename = "8h"))]
  H8,
  /// 12-hour candle (`"12h"`).
  #[view(str = "12h")]
  #[cfg_attr(feature = "serde", serde(rename = "12h"))]
  H12,
  /// 1-day candle (`"1d"`).
  #[view(str = "1d")]
  #[cfg_attr(feature = "serde", serde(rename = "1d"))]
  D1,
}

impl CandleInterval {
  /// Returns the fixed wall-clock [`Duration`] represented by this interval.
  #[inline]
  pub const fn as_duration(self) -> Duration {
    let secs = match self {
      Self::M1 => 60,
      Self::M3 => 180,
      Self::M5 => 300,
      Self::M15 => 900,
      Self::M30 => 1_800,
      Self::H1 => 3_600,
      Self::H2 => 7_200,
      Self::H4 => 14_400,
      Self::H8 => 28_800,
      Self::H12 => 43_200,
      Self::D1 => 86_400,
    };
    Duration::from_secs(secs)
  }

  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "1m" => Ok(Self::M1),
      "3m" => Ok(Self::M3),
      "5m" => Ok(Self::M5),
      "15m" => Ok(Self::M15),
      "30m" => Ok(Self::M30),
      "1h" => Ok(Self::H1),
      "2h" => Ok(Self::H2),
      "4h" => Ok(Self::H4),
      "8h" => Ok(Self::H8),
      "12h" => Ok(Self::H12),
      "1d" => Ok(Self::D1),
      _ => Err(ParseEnumError::new("CandleInterval")),
    }
  }
}

closed_str_enum_impls!(CandleInterval, ParseEnumError);

/// Conditional trigger price crossing direction (`"above"` or `"below"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum TriggerDirection {
  /// Triggers when the reference price reaches or rises above the threshold (`"above"`).
  #[view(str = "above")]
  #[cfg_attr(feature = "serde", serde(rename = "above"))]
  Above,
  /// Triggers when the reference price reaches or falls below the threshold (`"below"`).
  #[view(str = "below")]
  #[cfg_attr(feature = "serde", serde(rename = "below"))]
  Below,
}

impl TriggerDirection {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "above" => Ok(Self::Above),
      "below" => Ok(Self::Below),
      _ => Err(ParseEnumError::new("TriggerDirection")),
    }
  }
}

closed_str_enum_impls!(TriggerDirection, ParseEnumError);

/// WebSocket control method (`"subscribe"`, `"unsubscribe"`, or `"ping"`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum WsMethod {
  /// Subscribe to a public or private stream (`"subscribe"`).
  #[view(str = "subscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "subscribe"))]
  Subscribe,
  /// Unsubscribe from a public or private stream (`"unsubscribe"`).
  #[view(str = "unsubscribe")]
  #[cfg_attr(feature = "serde", serde(rename = "unsubscribe"))]
  Unsubscribe,
  /// Client keepalive heartbeat (`"ping"`).
  #[view(str = "ping")]
  #[cfg_attr(feature = "serde", serde(rename = "ping"))]
  Ping,
}

impl WsMethod {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "subscribe" => Ok(Self::Subscribe),
      "unsubscribe" => Ok(Self::Unsubscribe),
      "ping" => Ok(Self::Ping),
      _ => Err(ParseEnumError::new("WsMethod")),
    }
  }
}

closed_str_enum_impls!(WsMethod, ParseEnumError);

/// All 58 documented Pacifica Ed25519 signing operation types placed inside the canonical
/// signing document `{"data": ..., "expiry_window": ..., "timestamp": ..., "type": "<op>"}`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), display, is(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum OperationType {
  // Core orders (9)
  /// Place a limit order (`"create_order"`).
  #[view(str = "create_order")]
  #[cfg_attr(feature = "serde", serde(rename = "create_order"))]
  CreateOrder,
  /// Place a market order (`"create_market_order"`).
  #[view(str = "create_market_order")]
  #[cfg_attr(feature = "serde", serde(rename = "create_market_order"))]
  CreateMarketOrder,
  /// Place a standalone stop order (`"create_stop_order"`).
  #[view(str = "create_stop_order")]
  #[cfg_attr(feature = "serde", serde(rename = "create_stop_order"))]
  CreateStopOrder,
  /// Set or update position take-profit / stop-loss triggers (`"set_position_tpsl"`).
  #[view(str = "set_position_tpsl")]
  #[cfg_attr(feature = "serde", serde(rename = "set_position_tpsl"))]
  SetPositionTpsl,
  /// Atomically cancel-replace an open order (`"edit_order"`).
  #[view(str = "edit_order")]
  #[cfg_attr(feature = "serde", serde(rename = "edit_order"))]
  EditOrder,
  /// Cancel an open order (`"cancel_order"`).
  #[view(str = "cancel_order")]
  #[cfg_attr(feature = "serde", serde(rename = "cancel_order"))]
  CancelOrder,
  /// Cancel a standalone stop order (`"cancel_stop_order"`).
  #[view(str = "cancel_stop_order")]
  #[cfg_attr(feature = "serde", serde(rename = "cancel_stop_order"))]
  CancelStopOrder,
  /// Cancel all open orders globally or for one symbol (`"cancel_all_orders"`).
  #[view(str = "cancel_all_orders")]
  #[cfg_attr(feature = "serde", serde(rename = "cancel_all_orders"))]
  CancelAllOrders,
  /// Submit a sequential batch of order actions over WebSocket (`"batch_order"`).
  #[view(str = "batch_order")]
  #[cfg_attr(feature = "serde", serde(rename = "batch_order"))]
  BatchOrder,

  // Server-side order strategies (3)
  /// Create a server-side order strategy (`"create_order_strategy"`).
  #[view(str = "create_order_strategy")]
  #[cfg_attr(feature = "serde", serde(rename = "create_order_strategy"))]
  CreateOrderStrategy,
  /// Edit an active server-side order strategy (`"edit_order_strategy"`).
  #[view(str = "edit_order_strategy")]
  #[cfg_attr(feature = "serde", serde(rename = "edit_order_strategy"))]
  EditOrderStrategy,
  /// Cancel an active server-side order strategy (`"cancel_order_strategy"`).
  #[view(str = "cancel_order_strategy")]
  #[cfg_attr(feature = "serde", serde(rename = "cancel_order_strategy"))]
  CancelOrderStrategy,

  // TWAP & Print (3)
  /// Create a TWAP order (`"create_twap_order"`).
  #[view(str = "create_twap_order")]
  #[cfg_attr(feature = "serde", serde(rename = "create_twap_order"))]
  CreateTwapOrder,
  /// Cancel a TWAP order (`"cancel_twap_order"`).
  #[view(str = "cancel_twap_order")]
  #[cfg_attr(feature = "serde", serde(rename = "cancel_twap_order"))]
  CancelTwapOrder,
  /// Create a structured Print order (`"create_print_order"`).
  #[view(str = "create_print_order")]
  #[cfg_attr(feature = "serde", serde(rename = "create_print_order"))]
  CreatePrintOrder,

  // Builder Program (2)
  /// Approve a builder code and maximum fee rate (`"approve_builder_code"`).
  #[view(str = "approve_builder_code")]
  #[cfg_attr(feature = "serde", serde(rename = "approve_builder_code"))]
  ApproveBuilderCode,
  /// Revoke an approved builder code (`"revoke_builder_code"`).
  #[view(str = "revoke_builder_code")]
  #[cfg_attr(feature = "serde", serde(rename = "revoke_builder_code"))]
  RevokeBuilderCode,

  // Agent keys & API config keys (5)
  /// Bind a delegated Ed25519 agent wallet (`"bind_agent_wallet"`).
  #[view(str = "bind_agent_wallet")]
  #[cfg_attr(feature = "serde", serde(rename = "bind_agent_wallet"))]
  BindAgentWallet,
  /// Revoke a bound delegated agent wallet (`"revoke_agent_wallet"`).
  #[view(str = "revoke_agent_wallet")]
  #[cfg_attr(feature = "serde", serde(rename = "revoke_agent_wallet"))]
  RevokeAgentWallet,
  /// Create an API config key (`"create_api_key"`).
  #[view(str = "create_api_key")]
  #[cfg_attr(feature = "serde", serde(rename = "create_api_key"))]
  CreateApiKey,
  /// Revoke an API config key (`"revoke_api_key"`).
  #[view(str = "revoke_api_key")]
  #[cfg_attr(feature = "serde", serde(rename = "revoke_api_key"))]
  RevokeApiKey,
  /// List API config keys (`"list_api_keys"`).
  #[view(str = "list_api_keys")]
  #[cfg_attr(feature = "serde", serde(rename = "list_api_keys"))]
  ListApiKeys,

  // Account, unified margin, spot & withdrawals (9)
  /// Update account settings (`"update_account_settings"`).
  #[view(str = "update_account_settings")]
  #[cfg_attr(feature = "serde", serde(rename = "update_account_settings"))]
  UpdateAccountSettings,
  /// Update per-symbol maximum leverage (`"update_leverage"`).
  #[view(str = "update_leverage")]
  #[cfg_attr(feature = "serde", serde(rename = "update_leverage"))]
  UpdateLeverage,
  /// Switch per-symbol cross/isolated margin mode (`"update_margin_mode"`).
  #[view(str = "update_margin_mode")]
  #[cfg_attr(feature = "serde", serde(rename = "update_margin_mode"))]
  UpdateMarginMode,
  /// Add or remove isolated position margin (`"update_isolated_margin"`).
  #[view(str = "update_isolated_margin")]
  #[cfg_attr(feature = "serde", serde(rename = "update_isolated_margin"))]
  UpdateIsolatedMargin,
  /// Request an off-chain signed USDC withdrawal (`"withdraw"`).
  #[view(str = "withdraw")]
  #[cfg_attr(feature = "serde", serde(rename = "withdraw"))]
  Withdraw,
  /// Update per-asset spot unified-margin settings (`"update_spot_settings"`).
  #[view(str = "update_spot_settings")]
  #[cfg_attr(feature = "serde", serde(rename = "update_spot_settings"))]
  UpdateSpotSettings,
  /// Toggle money market auto-lending (`"update_auto_lending"`).
  #[view(str = "update_auto_lending")]
  #[cfg_attr(feature = "serde", serde(rename = "update_auto_lending"))]
  UpdateAutoLending,
  /// Request a spot asset withdrawal (`"spot_withdraw"`).
  #[view(str = "spot_withdraw")]
  #[cfg_attr(feature = "serde", serde(rename = "spot_withdraw"))]
  SpotWithdraw,
  /// Claim a user referral code (`"claim_referral_code"`).
  #[view(str = "claim_referral_code")]
  #[cfg_attr(feature = "serde", serde(rename = "claim_referral_code"))]
  ClaimReferralCode,

  // Subaccounts (4)
  /// Parent-signed subaccount creation initiation (`"subaccount_initiate"`).
  #[view(str = "subaccount_initiate")]
  #[cfg_attr(feature = "serde", serde(rename = "subaccount_initiate"))]
  SubaccountInitiate,
  /// Subaccount-signed creation confirmation (`"subaccount_confirm"`).
  #[view(str = "subaccount_confirm")]
  #[cfg_attr(feature = "serde", serde(rename = "subaccount_confirm"))]
  SubaccountConfirm,
  /// Internal USDC transfer between main account and subaccount (`"subaccount_transfer"`).
  #[view(str = "subaccount_transfer")]
  #[cfg_attr(feature = "serde", serde(rename = "subaccount_transfer"))]
  SubaccountTransfer,
  /// Internal spot asset transfer between main account and subaccount (`"subaccount_spot_transfer"`).
  #[view(str = "subaccount_spot_transfer")]
  #[cfg_attr(feature = "serde", serde(rename = "subaccount_spot_transfer"))]
  SubaccountSpotTransfer,

  // Vaults / Lakes (13)
  /// Create a Lake vault (`"create_lake"`).
  #[view(str = "create_lake")]
  #[cfg_attr(feature = "serde", serde(rename = "create_lake"))]
  CreateLake,
  /// Claim a Lake vault referral code (`"claim_lake_referral_code"`).
  #[view(str = "claim_lake_referral_code")]
  #[cfg_attr(feature = "serde", serde(rename = "claim_lake_referral_code"))]
  ClaimLakeReferralCode,
  /// Deposit collateral into a Lake vault (`"deposit_lake"`).
  #[view(str = "deposit_lake")]
  #[cfg_attr(feature = "serde", serde(rename = "deposit_lake"))]
  DepositLake,
  /// Claim the manager role on a Lake vault (`"claim_lake_manager"`).
  #[view(str = "claim_lake_manager")]
  #[cfg_attr(feature = "serde", serde(rename = "claim_lake_manager"))]
  ClaimLakeManager,
  /// Withdraw collateral from a Lake vault (`"withdraw_lake"`).
  #[view(str = "withdraw_lake")]
  #[cfg_attr(feature = "serde", serde(rename = "withdraw_lake"))]
  WithdrawLake,
  /// Update a Lake vault's deposit cap (`"update_lake_deposit_cap"`).
  #[view(str = "update_lake_deposit_cap")]
  #[cfg_attr(feature = "serde", serde(rename = "update_lake_deposit_cap"))]
  UpdateLakeDepositCap,
  /// Add addresses to a Lake vault whitelist (`"add_lake_whitelist"`).
  #[view(str = "add_lake_whitelist")]
  #[cfg_attr(feature = "serde", serde(rename = "add_lake_whitelist"))]
  AddLakeWhitelist,
  /// Remove addresses from a Lake vault whitelist (`"remove_lake_whitelist"`).
  #[view(str = "remove_lake_whitelist")]
  #[cfg_attr(feature = "serde", serde(rename = "remove_lake_whitelist"))]
  RemoveLakeWhitelist,
  /// Add symbols or addresses to a Lake vault blacklist (`"add_lake_blacklist"`).
  #[view(str = "add_lake_blacklist")]
  #[cfg_attr(feature = "serde", serde(rename = "add_lake_blacklist"))]
  AddLakeBlacklist,
  /// Remove symbols or addresses from a Lake vault blacklist (`"remove_lake_blacklist"`).
  #[view(str = "remove_lake_blacklist")]
  #[cfg_attr(feature = "serde", serde(rename = "remove_lake_blacklist"))]
  RemoveLakeBlacklist,
  /// Add a per-symbol maximum leverage cap to a Lake vault (`"add_lake_max_leverage"`).
  #[view(str = "add_lake_max_leverage")]
  #[cfg_attr(feature = "serde", serde(rename = "add_lake_max_leverage"))]
  AddLakeMaxLeverage,
  /// Remove a per-symbol maximum leverage cap from a Lake vault (`"remove_lake_max_leverage"`).
  #[view(str = "remove_lake_max_leverage")]
  #[cfg_attr(feature = "serde", serde(rename = "remove_lake_max_leverage"))]
  RemoveLakeMaxLeverage,
  /// Close a Lake vault (`"close_lake"`).
  #[view(str = "close_lake")]
  #[cfg_attr(feature = "serde", serde(rename = "close_lake"))]
  CloseLake,

  // 2FA & Notifications (10)
  /// Query two-factor authentication status (`"two_factor_status"`).
  #[view(str = "two_factor_status")]
  #[cfg_attr(feature = "serde", serde(rename = "two_factor_status"))]
  TwoFactorStatus,
  /// Initialize TOTP authenticator enrollment (`"setup_totp"`).
  #[view(str = "setup_totp")]
  #[cfg_attr(feature = "serde", serde(rename = "setup_totp"))]
  SetupTotp,
  /// Verify and enable TOTP authenticator (`"verify_totp"`).
  #[view(str = "verify_totp")]
  #[cfg_attr(feature = "serde", serde(rename = "verify_totp"))]
  VerifyTotp,
  /// Begin WebAuthn security-key registration (`"register_webauthn"`).
  #[view(str = "register_webauthn")]
  #[cfg_attr(feature = "serde", serde(rename = "register_webauthn"))]
  RegisterWebauthn,
  /// Verify a WebAuthn assertion (`"verify_webauthn"`).
  #[view(str = "verify_webauthn")]
  #[cfg_attr(feature = "serde", serde(rename = "verify_webauthn"))]
  VerifyWebauthn,
  /// Remove a configured 2FA factor (`"remove_two_factor_factor"`).
  #[view(str = "remove_two_factor_factor")]
  #[cfg_attr(feature = "serde", serde(rename = "remove_two_factor_factor"))]
  RemoveTwoFactorFactor,
  /// Generate 2FA recovery keys (`"generate_recovery_keys"`).
  #[view(str = "generate_recovery_keys")]
  #[cfg_attr(feature = "serde", serde(rename = "generate_recovery_keys"))]
  GenerateRecoveryKeys,
  /// List account notifications (`"list_notifications"`).
  #[view(str = "list_notifications")]
  #[cfg_attr(feature = "serde", serde(rename = "list_notifications"))]
  ListNotifications,
  /// Update account notification preferences (`"update_notification_settings"`).
  #[view(str = "update_notification_settings")]
  #[cfg_attr(feature = "serde", serde(rename = "update_notification_settings"))]
  UpdateNotificationSettings,
  /// Mark account notifications as read (`"mark_notifications_read"`).
  #[view(str = "mark_notifications_read")]
  #[cfg_attr(feature = "serde", serde(rename = "mark_notifications_read"))]
  MarkNotificationsRead,
}

impl OperationType {
  fn from_str_inner(s: &str) -> Result<Self, ParseEnumError> {
    match s {
      "create_order" => Ok(Self::CreateOrder),
      "create_market_order" => Ok(Self::CreateMarketOrder),
      "create_stop_order" => Ok(Self::CreateStopOrder),
      "set_position_tpsl" => Ok(Self::SetPositionTpsl),
      "edit_order" => Ok(Self::EditOrder),
      "cancel_order" => Ok(Self::CancelOrder),
      "cancel_stop_order" => Ok(Self::CancelStopOrder),
      "cancel_all_orders" => Ok(Self::CancelAllOrders),
      "batch_order" => Ok(Self::BatchOrder),
      "create_order_strategy" => Ok(Self::CreateOrderStrategy),
      "edit_order_strategy" => Ok(Self::EditOrderStrategy),
      "cancel_order_strategy" => Ok(Self::CancelOrderStrategy),
      "create_twap_order" => Ok(Self::CreateTwapOrder),
      "cancel_twap_order" => Ok(Self::CancelTwapOrder),
      "create_print_order" => Ok(Self::CreatePrintOrder),
      "approve_builder_code" => Ok(Self::ApproveBuilderCode),
      "revoke_builder_code" => Ok(Self::RevokeBuilderCode),
      "bind_agent_wallet" => Ok(Self::BindAgentWallet),
      "revoke_agent_wallet" => Ok(Self::RevokeAgentWallet),
      "create_api_key" => Ok(Self::CreateApiKey),
      "revoke_api_key" => Ok(Self::RevokeApiKey),
      "list_api_keys" => Ok(Self::ListApiKeys),
      "update_account_settings" => Ok(Self::UpdateAccountSettings),
      "update_leverage" => Ok(Self::UpdateLeverage),
      "update_margin_mode" => Ok(Self::UpdateMarginMode),
      "update_isolated_margin" => Ok(Self::UpdateIsolatedMargin),
      "withdraw" => Ok(Self::Withdraw),
      "update_spot_settings" => Ok(Self::UpdateSpotSettings),
      "update_auto_lending" => Ok(Self::UpdateAutoLending),
      "spot_withdraw" => Ok(Self::SpotWithdraw),
      "claim_referral_code" => Ok(Self::ClaimReferralCode),
      "subaccount_initiate" => Ok(Self::SubaccountInitiate),
      "subaccount_confirm" => Ok(Self::SubaccountConfirm),
      "subaccount_transfer" => Ok(Self::SubaccountTransfer),
      "subaccount_spot_transfer" => Ok(Self::SubaccountSpotTransfer),
      "create_lake" => Ok(Self::CreateLake),
      "claim_lake_referral_code" => Ok(Self::ClaimLakeReferralCode),
      "deposit_lake" => Ok(Self::DepositLake),
      "claim_lake_manager" => Ok(Self::ClaimLakeManager),
      "withdraw_lake" => Ok(Self::WithdrawLake),
      "update_lake_deposit_cap" => Ok(Self::UpdateLakeDepositCap),
      "add_lake_whitelist" => Ok(Self::AddLakeWhitelist),
      "remove_lake_whitelist" => Ok(Self::RemoveLakeWhitelist),
      "add_lake_blacklist" => Ok(Self::AddLakeBlacklist),
      "remove_lake_blacklist" => Ok(Self::RemoveLakeBlacklist),
      "add_lake_max_leverage" => Ok(Self::AddLakeMaxLeverage),
      "remove_lake_max_leverage" => Ok(Self::RemoveLakeMaxLeverage),
      "close_lake" => Ok(Self::CloseLake),
      "two_factor_status" => Ok(Self::TwoFactorStatus),
      "setup_totp" => Ok(Self::SetupTotp),
      "verify_totp" => Ok(Self::VerifyTotp),
      "register_webauthn" => Ok(Self::RegisterWebauthn),
      "verify_webauthn" => Ok(Self::VerifyWebauthn),
      "remove_two_factor_factor" => Ok(Self::RemoveTwoFactorFactor),
      "generate_recovery_keys" => Ok(Self::GenerateRecoveryKeys),
      "list_notifications" => Ok(Self::ListNotifications),
      "update_notification_settings" => Ok(Self::UpdateNotificationSettings),
      "mark_notifications_read" => Ok(Self::MarkNotificationsRead),
      _ => Err(ParseEnumError::new("OperationType")),
    }
  }
}

closed_str_enum_impls!(OperationType, ParseEnumError);

/// Stable machine-readable Pacifica REST `error_id` string.
///
/// Match programmatically on `ErrorId` and numeric status/business codes rather than human-readable
/// `error` prose. Unrecognized future variants are preserved in [`Self::Other`] unless
/// `strict-serde` is enabled.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum ErrorId {
  /// Signature is not valid Base58 or has the wrong byte length (`"signature_malformed"`).
  SignatureMalformed,
  /// `timestamp + expiry_window` is before current server time (`"signature_expired"`).
  SignatureExpired,
  /// Ed25519 signature does not verify against the signer and payload (`"signature_verification_failed"`).
  SignatureVerificationFailed,
  /// Signed message payload has an invalid format (`"signed_message_invalid"`).
  SignedMessageInvalid,
  /// Signer public key is invalid or unauthorized (`"signer_invalid"`).
  SignerInvalid,
  /// Input field exceeds maximum allowed length (`"input_too_long"`).
  InputTooLong,
  /// One or more request fields failed schema validation (`"invalid_fields"`).
  InvalidFields,
  /// Unspecified error (`"unspecified"`).
  Unspecified,
  /// Credit rate limit exceeded (`"rate_limit_exceeded"`).
  RateLimitExceeded,
  /// Insufficient collateral or available balance (`"insufficient_balance"`).
  InsufficientBalance,
  /// Referenced order was not found (`"order_not_found"`).
  OrderNotFound,
  /// Referenced position was not found (`"position_not_found"`).
  PositionNotFound,
  /// Referenced account was not found (`"account_not_found"`).
  AccountNotFound,
  /// Requested market orderbook was not found (`"book_not_found"`).
  BookNotFound,
  /// Invalid or unapproved builder code (`"invalid_builder_code"`).
  InvalidBuilderCode,
  /// Builder codes are not supported on spot markets (`"builder_code_not_supported_for_spot"`).
  BuilderCodeNotSupportedForSpot,
  /// Open order cap per market reached (`"open_order_limit_reached"`).
  OpenOrderLimitReached,
  /// Request parameters failed schema validation (`"malformed_request"`).
  MalformedRequest,
  /// EIP-712 signature is malformed (`"eip712_signature_malformed"`).
  Eip712SignatureMalformed,
  /// Query or field contains an invalid character such as NUL (`"input_invalid_character"`).
  InputInvalidCharacter,
  /// Full equity components are temporarily unavailable (`"full_components_unavailable"`).
  FullComponentsUnavailable,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ErrorId {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::SignatureMalformed => "signature_malformed",
      Self::SignatureExpired => "signature_expired",
      Self::SignatureVerificationFailed => "signature_verification_failed",
      Self::SignedMessageInvalid => "signed_message_invalid",
      Self::SignerInvalid => "signer_invalid",
      Self::InputTooLong => "input_too_long",
      Self::InvalidFields => "invalid_fields",
      Self::Unspecified => "unspecified",
      Self::RateLimitExceeded => "rate_limit_exceeded",
      Self::InsufficientBalance => "insufficient_balance",
      Self::OrderNotFound => "order_not_found",
      Self::PositionNotFound => "position_not_found",
      Self::AccountNotFound => "account_not_found",
      Self::BookNotFound => "book_not_found",
      Self::InvalidBuilderCode => "invalid_builder_code",
      Self::BuilderCodeNotSupportedForSpot => "builder_code_not_supported_for_spot",
      Self::OpenOrderLimitReached => "open_order_limit_reached",
      Self::MalformedRequest => "malformed_request",
      Self::Eip712SignatureMalformed => "eip712_signature_malformed",
      Self::InputInvalidCharacter => "input_invalid_character",
      Self::FullComponentsUnavailable => "full_components_unavailable",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "signature_malformed" => Some(Self::SignatureMalformed),
      "signature_expired" => Some(Self::SignatureExpired),
      "signature_verification_failed" => Some(Self::SignatureVerificationFailed),
      "signed_message_invalid" => Some(Self::SignedMessageInvalid),
      "signer_invalid" => Some(Self::SignerInvalid),
      "input_too_long" => Some(Self::InputTooLong),
      "invalid_fields" => Some(Self::InvalidFields),
      "unspecified" => Some(Self::Unspecified),
      "rate_limit_exceeded" => Some(Self::RateLimitExceeded),
      "insufficient_balance" => Some(Self::InsufficientBalance),
      "order_not_found" => Some(Self::OrderNotFound),
      "position_not_found" => Some(Self::PositionNotFound),
      "account_not_found" => Some(Self::AccountNotFound),
      "book_not_found" => Some(Self::BookNotFound),
      "invalid_builder_code" => Some(Self::InvalidBuilderCode),
      "builder_code_not_supported_for_spot" => Some(Self::BuilderCodeNotSupportedForSpot),
      "open_order_limit_reached" => Some(Self::OpenOrderLimitReached),
      "malformed_request" => Some(Self::MalformedRequest),
      "eip712_signature_malformed" => Some(Self::Eip712SignatureMalformed),
      "input_invalid_character" => Some(Self::InputInvalidCharacter),
      "full_components_unavailable" => Some(Self::FullComponentsUnavailable),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(ErrorId, "a Pacifica error_id string");

/// Order lifecycle status reported on order history and WebSocket order updates.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderStatus {
  /// Resting on the orderbook (`"open"`).
  Open,
  /// Partially executed and still open (`"partially_filled"`).
  PartiallyFilled,
  /// Completely executed (`"filled"`).
  Filled,
  /// Cancelled prior to full execution (`"cancelled"`).
  Cancelled,
  /// Rejected by the matching engine (`"rejected"`).
  Rejected,
  /// Expired (`"expired"`).
  Expired,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Open => "open",
      Self::PartiallyFilled => "partially_filled",
      Self::Filled => "filled",
      Self::Cancelled => "cancelled",
      Self::Rejected => "rejected",
      Self::Expired => "expired",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "open" => Some(Self::Open),
      "partially_filled" => Some(Self::PartiallyFilled),
      "filled" => Some(Self::Filled),
      "cancelled" => Some(Self::Cancelled),
      "rejected" => Some(Self::Rejected),
      "expired" => Some(Self::Expired),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderStatus, "an order status string");

/// Order execution kind reported on open orders, order history, and WebSocket order updates.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderType {
  /// Standard limit order (`"limit"`).
  Limit,
  /// Standard market order (`"market"`).
  Market,
  /// Stop-limit order (`"stop_limit"`).
  StopLimit,
  /// Stop-market order (`"stop_market"`).
  StopMarket,
  /// Take-profit limit order (`"take_profit_limit"`).
  TakeProfitLimit,
  /// Take-profit market order (`"take_profit_market"`).
  TakeProfitMarket,
  /// Stop-loss limit order (`"stop_loss_limit"`).
  StopLossLimit,
  /// Stop-loss market order (`"stop_loss_market"`).
  StopLossMarket,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Limit => "limit",
      Self::Market => "market",
      Self::StopLimit => "stop_limit",
      Self::StopMarket => "stop_market",
      Self::TakeProfitLimit => "take_profit_limit",
      Self::TakeProfitMarket => "take_profit_market",
      Self::StopLossLimit => "stop_loss_limit",
      Self::StopLossMarket => "stop_loss_market",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "limit" => Some(Self::Limit),
      "market" => Some(Self::Market),
      "stop_limit" => Some(Self::StopLimit),
      "stop_market" => Some(Self::StopMarket),
      "take_profit_limit" => Some(Self::TakeProfitLimit),
      "take_profit_market" => Some(Self::TakeProfitMarket),
      "stop_loss_limit" => Some(Self::StopLossLimit),
      "stop_loss_market" => Some(Self::StopLossMarket),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderType, "an order type string");

/// Order lifecycle event emitted on WebSocket `account_order_updates` (`oe`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum OrderEvent {
  /// Resting order accepted onto the book (`"make"`).
  Make,
  /// Order cancelled (`"cancel"`).
  Cancel,
  /// Limit order fill (`"fulfill_limit"`).
  FulfillLimit,
  /// Market order fill (`"fulfill_market"`).
  FulfillMarket,
  /// Resting order adjusted (`"adjust"`).
  Adjust,
  /// Conditional stop order registered (`"stop_create"`).
  StopCreate,
  /// Conditional stop order triggered (`"stop_trigger"`).
  StopTrigger,
  /// Conditional stop order created (`"stop_created"`).
  StopCreated,
  /// TWAP order created (`"twap_created"`).
  TwapCreated,
  /// Parent order of an attached stop order filled (`"stop_parent_order_filled"`).
  StopParentOrderFilled,
  /// Conditional stop order triggered (`"stop_triggered"`).
  StopTriggered,
  /// Stop order upgraded (`"stop_upgrade"`).
  StopUpgrade,
  /// TWAP clip triggered (`"twap_triggered"`).
  TwapTriggered,
  /// Order force-cancelled by the engine (`"force_cancel"`).
  ForceCancel,
  /// Order expired (`"expired"`).
  Expired,
  /// Post-only order rejected (`"post_only_rejected"`).
  PostOnlyRejected,
  /// Order prevented by self-trade prevention (`"self_trade_prevented"`).
  SelfTradePrevented,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl OrderEvent {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Make => "make",
      Self::Cancel => "cancel",
      Self::FulfillLimit => "fulfill_limit",
      Self::FulfillMarket => "fulfill_market",
      Self::Adjust => "adjust",
      Self::StopCreate => "stop_create",
      Self::StopTrigger => "stop_trigger",
      Self::StopCreated => "stop_created",
      Self::TwapCreated => "twap_created",
      Self::StopParentOrderFilled => "stop_parent_order_filled",
      Self::StopTriggered => "stop_triggered",
      Self::StopUpgrade => "stop_upgrade",
      Self::TwapTriggered => "twap_triggered",
      Self::ForceCancel => "force_cancel",
      Self::Expired => "expired",
      Self::PostOnlyRejected => "post_only_rejected",
      Self::SelfTradePrevented => "self_trade_prevented",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "make" => Some(Self::Make),
      "cancel" => Some(Self::Cancel),
      "fulfill_limit" => Some(Self::FulfillLimit),
      "fulfill_market" => Some(Self::FulfillMarket),
      "adjust" => Some(Self::Adjust),
      "stop_create" => Some(Self::StopCreate),
      "stop_trigger" => Some(Self::StopTrigger),
      "stop_created" => Some(Self::StopCreated),
      "twap_created" => Some(Self::TwapCreated),
      "stop_parent_order_filled" => Some(Self::StopParentOrderFilled),
      "stop_triggered" => Some(Self::StopTriggered),
      "stop_upgrade" => Some(Self::StopUpgrade),
      "twap_triggered" => Some(Self::TwapTriggered),
      "force_cancel" => Some(Self::ForceCancel),
      "expired" => Some(Self::Expired),
      "post_only_rejected" => Some(Self::PostOnlyRejected),
      "self_trade_prevented" => Some(Self::SelfTradePrevented),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(OrderEvent, "an order event string");

/// Reference price source used for stop orders, TP/SL legs, and conditional order strategies.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TriggerPriceType {
  /// Mark price short tag used on order strategies (`"mark"`).
  Mark,
  /// Mark price tag used on stop / TP-SL orders (`"mark_price"`).
  MarkPrice,
  /// Last executed trade price (`"last_trade_price"`).
  LastTradePrice,
  /// Orderbook mid price (`"mid_price"`).
  MidPrice,
  /// Weighted spot oracle price (`"oracle"`).
  Oracle,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TriggerPriceType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Mark => "mark",
      Self::MarkPrice => "mark_price",
      Self::LastTradePrice => "last_trade_price",
      Self::MidPrice => "mid_price",
      Self::Oracle => "oracle",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "mark" => Some(Self::Mark),
      "mark_price" => Some(Self::MarkPrice),
      "last_trade_price" => Some(Self::LastTradePrice),
      "mid_price" => Some(Self::MidPrice),
      "oracle" => Some(Self::Oracle),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TriggerPriceType, "a trigger price type string");

/// Server-side automated order strategy type (`/api/v1/order_strategies/*`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum StrategyType {
  /// Orderbook top-of-book chase strategy (`"chase"`).
  Chase,
  /// Orderbook automatic chase strategy (`"auto_chase"`).
  AutoChase,
  /// Generic conditional strategy (`"conditional"`).
  Conditional,
  /// Conditional market execution strategy (`"conditional_market"`).
  ConditionalMarket,
  /// Conditional limit execution strategy (`"conditional_limit"`).
  ConditionalLimit,
  /// One-cancels-the-other bracket strategy (`"oco"`).
  Oco,
  /// Dynamic trailing stop strategy (`"trailing_stop"`).
  TrailingStop,
  /// Multi-order ladder / swarm strategy (`"swarm"`).
  Swarm,
  /// Triggered multi-order swarm strategy (`"trigger_swarm"`).
  TriggerSwarm,
  /// Atomic multi-leg execution strategy (`"atomic"`).
  Atomic,
  /// Time-weighted average price strategy (`"twap"`).
  Twap,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl StrategyType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Chase => "chase",
      Self::AutoChase => "auto_chase",
      Self::Conditional => "conditional",
      Self::ConditionalMarket => "conditional_market",
      Self::ConditionalLimit => "conditional_limit",
      Self::Oco => "oco",
      Self::TrailingStop => "trailing_stop",
      Self::Swarm => "swarm",
      Self::TriggerSwarm => "trigger_swarm",
      Self::Atomic => "atomic",
      Self::Twap => "twap",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "chase" => Some(Self::Chase),
      "auto_chase" => Some(Self::AutoChase),
      "conditional" => Some(Self::Conditional),
      "conditional_market" => Some(Self::ConditionalMarket),
      "conditional_limit" => Some(Self::ConditionalLimit),
      "oco" => Some(Self::Oco),
      "trailing_stop" => Some(Self::TrailingStop),
      "swarm" => Some(Self::Swarm),
      "trigger_swarm" => Some(Self::TriggerSwarm),
      "atomic" => Some(Self::Atomic),
      "twap" => Some(Self::Twap),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(StrategyType, "an order strategy type string");

/// Server-side order strategy lifecycle state.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum StrategyStatus {
  /// Strategy is actively executing (`"active"`).
  Active,
  /// Strategy is scheduled and waiting to start (`"pending"`).
  Pending,
  /// Strategy condition has been triggered (`"triggered"`).
  Triggered,
  /// Strategy completed all legs (`"completed"`).
  Completed,
  /// Strategy cancelled (`"cancelled"`).
  Cancelled,
  /// Strategy expired past its scheduled end time (`"expired"`).
  Expired,
  /// Strategy terminated due to an execution error (`"failed"`).
  Failed,
  /// Strategy is open (`"open"`).
  Open,
  /// Strategy is armed and waiting for its trigger (`"armed"`).
  Armed,
  /// Strategy is paused (`"paused"`).
  Paused,
  /// Strategy is actively executing clips or child orders (`"running"`).
  Running,
  /// Strategy trigger evaluation failed (`"trigger_failed"`).
  TriggerFailed,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl StrategyStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Active => "active",
      Self::Pending => "pending",
      Self::Triggered => "triggered",
      Self::Completed => "completed",
      Self::Cancelled => "cancelled",
      Self::Expired => "expired",
      Self::Failed => "failed",
      Self::Open => "open",
      Self::Armed => "armed",
      Self::Paused => "paused",
      Self::Running => "running",
      Self::TriggerFailed => "trigger_failed",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "active" => Some(Self::Active),
      "pending" => Some(Self::Pending),
      "triggered" => Some(Self::Triggered),
      "completed" => Some(Self::Completed),
      "cancelled" => Some(Self::Cancelled),
      "expired" => Some(Self::Expired),
      "failed" => Some(Self::Failed),
      "open" => Some(Self::Open),
      "armed" => Some(Self::Armed),
      "paused" => Some(Self::Paused),
      "running" => Some(Self::Running),
      "trigger_failed" => Some(Self::TriggerFailed),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(StrategyStatus, "an order strategy status string");

/// Lifecycle state of a server-side TWAP order.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum TwapStatus {
  /// TWAP is actively slicing clips (`"active"`).
  Active,
  /// All TWAP clips completed (`"completed"`).
  Completed,
  /// TWAP was cancelled (`"cancelled"`).
  Cancelled,
  /// TWAP reached its duration limit (`"expired"`).
  Expired,
  /// TWAP terminated due to an error (`"failed"`).
  Failed,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TwapStatus {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Active => "active",
      Self::Completed => "completed",
      Self::Cancelled => "cancelled",
      Self::Expired => "expired",
      Self::Failed => "failed",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "active" => Some(Self::Active),
      "completed" => Some(Self::Completed),
      "cancelled" => Some(Self::Cancelled),
      "expired" => Some(Self::Expired),
      "failed" => Some(Self::Failed),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(TwapStatus, "a TWAP status string");

/// Account visibility / privacy mode returned by `GET /api/v1/account/settings`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum PrivacyMode {
  /// Standard public visibility (`"none"`).
  None,
  /// Private leaderboard visibility (`"private"`).
  Private,
  /// Anonymized visibility (`"anonymous"`).
  Anonymous,
  /// Hidden from leaderboard (`"hidden"`).
  Hidden,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PrivacyMode {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::None => "none",
      Self::Private => "private",
      Self::Anonymous => "anonymous",
      Self::Hidden => "hidden",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "none" => Some(Self::None),
      "private" => Some(Self::Private),
      "anonymous" => Some(Self::Anonymous),
      "hidden" => Some(Self::Hidden),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(PrivacyMode, "a privacy mode string");

/// Account balance history event category (`/api/v1/account/balance/history`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum BalanceEventType {
  /// On-chain deposit (`"deposit"`).
  Deposit,
  /// Signed withdrawal (`"withdraw"`).
  Withdraw,
  /// Realized trade PnL or fee (`"trade"`).
  Trade,
  /// Hourly funding payment (`"funding"`).
  Funding,
  /// Liquidation adjustment (`"liquidation"`).
  Liquidation,
  /// Incoming subaccount transfer (`"transfer_in"`).
  TransferIn,
  /// Outgoing subaccount transfer (`"transfer_out"`).
  TransferOut,
  /// Fee rebate (`"rebate"`).
  Rebate,
  /// Builder Program fee (`"builder_fee"`).
  BuilderFee,
  /// Structured Print order settlement (`"print"`).
  Print,
  /// Lake vault deposit (`"lake_deposit"`).
  LakeDeposit,
  /// Lake vault withdrawal (`"lake_withdraw"`).
  LakeWithdraw,
  /// Release of previously pending deposit (`"deposit_release"`).
  DepositRelease,
  /// Liquidation by market orders (`"market_liquidation"`).
  MarketLiquidation,
  /// Liquidation by backstop liquidator (`"backstop_liquidation"`).
  BackstopLiquidation,
  /// Liquidation by auto-deleveraging (`"adl_liquidation"`).
  AdlLiquidation,
  /// Transfer between main account and subaccount (`"subaccount_transfer"`).
  SubaccountTransfer,
  /// Affiliate or program payout (`"payout"`).
  Payout,
  /// Money-market auto-lending interest payout (`"loan_interest_payout"`).
  LoanInterestPayout,
  /// Money-market loan interest payment (`"loan_interest_payment"`).
  LoanInterestPayment,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl BalanceEventType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Deposit => "deposit",
      Self::Withdraw => "withdraw",
      Self::Trade => "trade",
      Self::Funding => "funding",
      Self::Liquidation => "liquidation",
      Self::TransferIn => "transfer_in",
      Self::TransferOut => "transfer_out",
      Self::Rebate => "rebate",
      Self::BuilderFee => "builder_fee",
      Self::Print => "print",
      Self::LakeDeposit => "lake_deposit",
      Self::LakeWithdraw => "lake_withdraw",
      Self::DepositRelease => "deposit_release",
      Self::MarketLiquidation => "market_liquidation",
      Self::BackstopLiquidation => "backstop_liquidation",
      Self::AdlLiquidation => "adl_liquidation",
      Self::SubaccountTransfer => "subaccount_transfer",
      Self::Payout => "payout",
      Self::LoanInterestPayout => "loan_interest_payout",
      Self::LoanInterestPayment => "loan_interest_payment",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "deposit" => Some(Self::Deposit),
      "withdraw" => Some(Self::Withdraw),
      "trade" => Some(Self::Trade),
      "funding" => Some(Self::Funding),
      "liquidation" => Some(Self::Liquidation),
      "transfer_in" => Some(Self::TransferIn),
      "transfer_out" => Some(Self::TransferOut),
      "rebate" => Some(Self::Rebate),
      "builder_fee" => Some(Self::BuilderFee),
      "print" => Some(Self::Print),
      "lake_deposit" => Some(Self::LakeDeposit),
      "lake_withdraw" => Some(Self::LakeWithdraw),
      "deposit_release" => Some(Self::DepositRelease),
      "market_liquidation" => Some(Self::MarketLiquidation),
      "backstop_liquidation" => Some(Self::BackstopLiquidation),
      "adl_liquidation" => Some(Self::AdlLiquidation),
      "subaccount_transfer" => Some(Self::SubaccountTransfer),
      "payout" => Some(Self::Payout),
      "loan_interest_payout" => Some(Self::LoanInterestPayout),
      "loan_interest_payment" => Some(Self::LoanInterestPayment),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(BalanceEventType, "a balance event type string");

/// Liquidation classification reported on WebSocket `account_liquidations`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum LiquidationType {
  /// Market liquidation on the orderbook (`"market_liquidation"`).
  Market,
  /// Backstop liquidator takeover (`"backstop_liquidation"`).
  Backstop,
  /// Auto-deleveraging reduction (`"adl"`).
  Adl,
  /// Money-market pool-level spot collateral deleveraging (`"spot_deleverage"`).
  SpotDeleverage,
  /// Unrecognized wire value (rejected under `strict-serde`).
  Other(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl LiquidationType {
  /// Returns the wire-format string representation.
  #[inline]
  pub fn as_str(&self) -> &str {
    match self {
      Self::Market => "market_liquidation",
      Self::Backstop => "backstop_liquidation",
      Self::Adl => "adl",
      Self::SpotDeleverage => "spot_deleverage",
      Self::Other(s) => s.as_str(),
    }
  }

  fn from_known_str(s: &str) -> Option<Self> {
    match s {
      "market_liquidation" => Some(Self::Market),
      "backstop_liquidation" => Some(Self::Backstop),
      "adl" => Some(Self::Adl),
      "spot_deleverage" => Some(Self::SpotDeleverage),
      _ => None,
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
open_str_enum_impls!(LiquidationType, "a liquidation type string");
