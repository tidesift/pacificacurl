//! Inbound WebSocket push channel payloads, heartbeat pongs, rate-limit telemetry, and trading
//! RPC responses (`/ws`).

use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{
    BalanceEventType, LiquidationType, OperationType, OrderEvent, OrderSide, OrderStatus,
    OrderType, StrategyStatus, StrategyType, TradeCause, TradeEventType, TradeSide,
    TriggerPriceType, TwapStatus,
  },
  error::WsErrorCode,
  ids::{
    ClientOrderId, DeciCredits, HistoryId, LastId, OrderId, SolanaPubkey, StrategyId, Symbol,
    TimestampMs, TwapId, WsRequestId,
  },
  rest::market::{Candle, MarkCandle, MarketPrice, OrderBook},
  ws::request::WsSubscribeSource,
};

/// Generic WebSocket channel envelope (`{"channel": "<name>", "data": T?}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsEnvelope<T> {
  /// Channel discriminator name (for example, `"bbo"`, `"book"`, `"pong"`).
  #[view(get(const = false))]
  channel: Utf8Bytes,
  /// Optional typed channel payload (omitted on `"pong"`).
  #[view(get(by = as_ref))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  data: Option<T>,
}

impl<T> WsEnvelope<T> {
  /// Constructs a [`WsEnvelope`] carrying a payload.
  #[inline]
  pub fn new(channel: impl Into<Utf8Bytes>, data: T) -> Self {
    Self {
      channel: channel.into(),
      data: Some(data),
    }
  }

  /// Consumes the envelope and returns its optional inner payload.
  #[inline]
  pub fn into_data(self) -> Option<T> {
    self.data
  }
}

/// Rate-limit credit telemetry returned inside WebSocket trading RPC responses
/// (`"rl": {"r": 9994, "q": 10000, "t": 1000}`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct RateLimitState {
  /// Remaining credits in the rolling window (scaled by `10x`, wire key `"r"`).
  #[cfg_attr(feature = "serde", serde(rename = "r"))]
  remaining: DeciCredits,
  /// Maximum rolling window credit quota (scaled by `10x`, wire key `"q"`).
  #[cfg_attr(feature = "serde", serde(rename = "q"))]
  quota: DeciCredits,
  /// Window reset interval / remaining time (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  reset_time: u64,
}

/// Best bid/offer snapshot pushed on channel `"bbo"`.
///
/// Uses uppercase `"B"` / `"A"` for sizes and lowercase `"b"` / `"a"` for prices, plus both `i`
/// (order ID) and `li` (monotonic per-symbol Last ID).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsBbo {
  /// Case-sensitive market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Order / message identifier (wire key `"i"`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  order_id: OrderId,
  /// Monotonic per-symbol Last ID for strict ordering and gap detection (wire key `"li"`).
  #[cfg_attr(feature = "serde", serde(rename = "li"))]
  last_id: LastId,
  /// Event timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
  /// Best bid price (wire key `"b"`).
  #[cfg_attr(feature = "serde", serde(rename = "b"))]
  bid_price: Decimal,
  /// Best bid size in base units (wire key `"B"`).
  #[cfg_attr(feature = "serde", serde(rename = "B"))]
  bid_amount: Decimal,
  /// Best ask price (wire key `"a"`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  ask_price: Decimal,
  /// Best ask size in base units (wire key `"A"`).
  #[cfg_attr(feature = "serde", serde(rename = "A"))]
  ask_amount: Decimal,
}

/// Public trade push item delivered on channel `"trades"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsTrade {
  /// Unique trade history identifier (wire key `"h"`).
  #[cfg_attr(feature = "serde", serde(rename = "h"))]
  history_id: HistoryId,
  /// Case-sensitive market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Executed base quantity (wire key `"a"`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  amount: Decimal,
  /// Execution price (wire key `"p"`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Four-way directional side (wire key `"d"`).
  #[cfg_attr(feature = "serde", serde(rename = "d"))]
  side: TradeSide,
  /// Trade execution cause (wire key `"tc"`).
  #[cfg_attr(feature = "serde", serde(rename = "tc"))]
  cause: TradeCause,
  /// Execution timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
  /// Monotonic per-symbol Last ID (wire key `"li"`).
  #[cfg_attr(feature = "serde", serde(rename = "li"))]
  last_id: LastId,
  /// Optional numeric instrument type indicator (wire key `"it"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "it", default, skip_serializing_if = "Option::is_none")
  )]
  instrument_type: Option<u8>,
}

/// Account margin mode update pushed on channel `"account_margin"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountMargin {
  /// Main account Solana public key (wire key `"u"`).
  #[cfg_attr(feature = "serde", serde(rename = "u"))]
  account: SolanaPubkey,
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Whether isolated margin mode is active (`false` = cross margin, wire key `"i"`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  isolated: bool,
  /// Update timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
}

/// Account leverage update pushed on channel `"account_leverage"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountLeverage {
  /// Main account Solana public key (wire key `"u"`).
  #[cfg_attr(feature = "serde", serde(rename = "u"))]
  account: SolanaPubkey,
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Updated leverage multiplier (wire key `"l"`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  leverage: u32,
  /// Update timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
}

/// Per-asset spot collateral balance entry inside [`WsAccountInfo::spot_balances`] (`sb`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSpotBalance {
  /// Spot asset symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Total spot asset balance (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  total: Decimal,
  /// Available unlocked spot balance (wire key `"a"`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  available: Decimal,
  /// Optional locked balance in resting orders or withdrawals (wire key `"l"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "l", default, skip_serializing_if = "Option::is_none")
  )]
  locked: Option<Decimal>,
}

/// Account equity, balance, margin, and spot collateral snapshot pushed on channel `"account_info"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountInfo {
  /// Account equity (wire key `"ae"`).
  #[cfg_attr(feature = "serde", serde(rename = "ae"))]
  account_equity: Decimal,
  /// Margin available to spend (wire key `"as"`).
  #[cfg_attr(feature = "serde", serde(rename = "as"))]
  available_to_spend: Decimal,
  /// Balance available to withdraw (wire key `"aw"`).
  #[cfg_attr(feature = "serde", serde(rename = "aw"))]
  available_to_withdraw: Decimal,
  /// Settled USDC balance (wire key `"b"`).
  #[cfg_attr(feature = "serde", serde(rename = "b"))]
  balance: Decimal,
  /// Account fee tier index (wire key `"f"`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  fee_level: u32,
  /// Optional total margin used (wire key `"mu"`; legacy `"mm"` is also accepted).
  #[cfg_attr(
    feature = "serde",
    serde(
      rename = "mu",
      alias = "mm",
      default,
      skip_serializing_if = "Option::is_none"
    )
  )]
  total_margin_used: Option<Decimal>,
  /// Optional cross maintenance margin requirement (wire key `"cm"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "cm", default, skip_serializing_if = "Option::is_none")
  )]
  cross_mmr: Option<Decimal>,
  /// Optional open order count (wire key `"oc"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "oc", default, skip_serializing_if = "Option::is_none")
  )]
  orders_count: Option<u64>,
  /// Optional open position count (wire key `"pc"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "pc", default, skip_serializing_if = "Option::is_none")
  )]
  positions_count: Option<u64>,
  /// Optional pending deposit/withdrawal balance (wire key `"pb"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "pb", default, skip_serializing_if = "Option::is_none")
  )]
  pending_balance: Option<Decimal>,
  /// Optional open stop order count (wire key `"sc"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "sc", default, skip_serializing_if = "Option::is_none")
  )]
  stop_orders_count: Option<u64>,
  /// Optional collateral account equity (wire key `"cae"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "cae", default, skip_serializing_if = "Option::is_none")
  )]
  collateral_account_equity: Option<Decimal>,
  /// Optional structured Print order equity (wire key `"poe"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "poe", default, skip_serializing_if = "Option::is_none")
  )]
  print_order_equity: Option<Decimal>,
  /// Optional aggregate total account equity (wire key `"tae"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "tae", default, skip_serializing_if = "Option::is_none")
  )]
  total_account_equity: Option<Decimal>,
  /// Optional unified-margin spot balances (wire key `"sb"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(rename = "sb", default, skip_serializing_if = "ThinVec::is_empty")
  )]
  spot_balances: ThinVec<WsSpotBalance>,
  /// Snapshot timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
}

/// Position update row pushed on channel `"account_positions"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountPosition {
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Position side (`"bid"` long, `"ask"` short, wire key `"d"`).
  #[cfg_attr(feature = "serde", serde(rename = "d"))]
  side: OrderSide,
  /// Position size in base units (wire key `"a"`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  amount: Decimal,
  /// Average entry price (wire key `"p"`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  entry_price: Decimal,
  /// Optional allocated isolated margin (wire key `"m"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "m", default, skip_serializing_if = "Option::is_none")
  )]
  margin: Option<Decimal>,
  /// Optional cumulative funding paid (wire key `"f"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "f", default, skip_serializing_if = "Option::is_none")
  )]
  funding: Option<Decimal>,
  /// Whether this position uses isolated margin (wire key `"i"`).
  #[cfg_attr(feature = "serde", serde(rename = "i", default))]
  isolated: bool,
  /// Optional estimated liquidation price (wire key `"l"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "l", default, skip_serializing_if = "Option::is_none")
  )]
  liquidation_price: Option<Decimal>,
  /// Optional realized PnL (wire key `"r"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "r", default, skip_serializing_if = "Option::is_none")
  )]
  realized_pnl: Option<Decimal>,
  /// Update timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
  /// Optional monotonic per-row Last ID (wire key `"li"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "li", default, skip_serializing_if = "Option::is_none")
  )]
  last_id: Option<LastId>,
}

/// Order lifecycle update row pushed on channel `"account_order_updates"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountOrderUpdate {
  /// Exchange order ID (wire key `"i"`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  order_id: OrderId,
  /// Optional client order identifier UUID (wire key `"I"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "I", default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Account Solana public key (wire key `"u"`).
  #[cfg_attr(feature = "serde", serde(rename = "u"))]
  account: SolanaPubkey,
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`, wire key `"d"`).
  #[cfg_attr(feature = "serde", serde(rename = "d"))]
  side: OrderSide,
  /// Average filled price (wire key `"p"`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  average_filled_price: Decimal,
  /// Initial submitted price (wire key `"ip"`).
  #[cfg_attr(feature = "serde", serde(rename = "ip"))]
  initial_price: Decimal,
  /// Optional most recent fill price (wire key `"lp"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "lp", default, skip_serializing_if = "Option::is_none")
  )]
  last_filled_price: Option<Decimal>,
  /// Original order quantity (wire key `"a"`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  original_amount: Decimal,
  /// Cumulative filled quantity (wire key `"f"`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  filled_amount: Decimal,
  /// Order event type (`"make"`, `"cancel"`, `"fulfill_limit"`, etc., wire key `"oe"`).
  #[cfg_attr(feature = "serde", serde(rename = "oe"))]
  order_event: OrderEvent,
  /// Order status (`"open"`, `"filled"`, `"cancelled"`, etc., wire key `"os"`).
  #[cfg_attr(feature = "serde", serde(rename = "os"))]
  order_status: OrderStatus,
  /// Order type (`"limit"`, `"market"`, `"stop_limit"`, etc., wire key `"ot"`).
  #[cfg_attr(feature = "serde", serde(rename = "ot"))]
  order_type: OrderType,
  /// Optional stop trigger price type (wire key `"tp"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "tp", default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price_type: Option<TriggerPriceType>,
  /// Optional stop trigger price (wire key `"sp"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "sp", default, skip_serializing_if = "Option::is_none")
  )]
  stop_price: Option<Decimal>,
  /// Reduce-only flag (wire key `"r"`).
  #[cfg_attr(feature = "serde", serde(rename = "r", default))]
  reduce_only: bool,
  /// Order creation timestamp in Unix milliseconds (wire key `"ct"`).
  #[cfg_attr(feature = "serde", serde(rename = "ct"))]
  created_at: TimestampMs,
  /// Order update timestamp in Unix milliseconds (wire key `"ut"`).
  #[cfg_attr(feature = "serde", serde(rename = "ut"))]
  updated_at: TimestampMs,
  /// Monotonic Last ID sequence number (wire key `"li"`).
  #[cfg_attr(feature = "serde", serde(rename = "li"))]
  last_id: LastId,
  /// Optional parent strategy ID for strategy-generated child orders (wire key `"pi"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "pi", default, skip_serializing_if = "Option::is_none")
  )]
  parent_id: Option<StrategyId>,
}

/// Server-side order strategy lifecycle push row on channel `"account_order_strategy_updates"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountOrderStrategyUpdate {
  /// Server-assigned strategy identifier.
  strategy_id: StrategyId,
  /// Strategy type (`chase`, `conditional`, `oco`, `trailing_stop`, `swarm`, `twap`, ...).
  strategy_type: StrategyType,
  /// Updated strategy lifecycle status.
  status: StrategyStatus,
  /// Optional primary symbol.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  symbol: Option<Symbol>,
  /// Optional terminal or transition reason string.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reason: Option<Utf8Bytes>,
  /// Event timestamp in Unix milliseconds.
  updated_at: TimestampMs,
}

/// Active TWAP order push row on channel `"account_twap_orders"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountTwapOrder {
  /// TWAP order identifier.
  twap_order_id: TwapId,
  /// Market symbol.
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Total target quantity.
  initial_amount: Decimal,
  /// Cumulative filled quantity.
  filled_amount: Decimal,
  /// Total duration in seconds.
  duration_seconds: u64,
  /// TWAP lifecycle status.
  status: TwapStatus,
  /// Creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Last-update timestamp in Unix milliseconds.
  updated_at: TimestampMs,
}

/// Incremental TWAP execution push row on channel `"account_twap_order_updates"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountTwapOrderUpdate {
  /// TWAP order identifier.
  twap_order_id: TwapId,
  /// Market symbol.
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Cumulative filled quantity.
  filled_amount: Decimal,
  /// Optional child clip order ID generated on this step.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  clip_order_id: Option<OrderId>,
  /// Updated TWAP lifecycle status.
  status: TwapStatus,
  /// Update timestamp in Unix milliseconds.
  updated_at: TimestampMs,
}

/// Private trade fill push row delivered on channel `"account_trades"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountTrade {
  /// Unique trade history ID (wire key `"h"`).
  #[cfg_attr(feature = "serde", serde(rename = "h"))]
  history_id: HistoryId,
  /// Associated exchange order ID (wire key `"i"`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  order_id: OrderId,
  /// Optional client order identifier (wire key `"I"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "I", default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Account Solana public key (wire key `"u"`).
  #[cfg_attr(feature = "serde", serde(rename = "u"))]
  account: SolanaPubkey,
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Execution price (wire key `"p"`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Executed base quantity (wire key `"a"`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  amount: Decimal,
  /// Trading fee charged (wire key `"f"`).
  #[cfg_attr(feature = "serde", serde(rename = "f"))]
  fee: Decimal,
  /// Realized PnL (wire key `"n"`).
  #[cfg_attr(feature = "serde", serde(rename = "n"))]
  pnl: Decimal,
  /// Maker/taker role (wire key `"te"`).
  #[cfg_attr(feature = "serde", serde(rename = "te"))]
  event_type: TradeEventType,
  /// Four-way directional side (wire key `"ts"`).
  #[cfg_attr(feature = "serde", serde(rename = "ts"))]
  side: TradeSide,
  /// Trade execution cause (wire key `"tc"`).
  #[cfg_attr(feature = "serde", serde(rename = "tc"))]
  cause: TradeCause,
  /// Execution timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
  /// Optional monotonic Last ID (wire key `"li"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "li", default, skip_serializing_if = "Option::is_none")
  )]
  last_id: Option<LastId>,
}

/// Deposit, withdrawal, or internal transfer push row on channel `"account_transfers"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountTransfer {
  /// Account Solana public key (wire key `"u"`).
  #[cfg_attr(feature = "serde", serde(rename = "u"))]
  account: SolanaPubkey,
  /// Optional transferred asset symbol (defaults to USDC when omitted, wire key `"s"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "s", default, skip_serializing_if = "Option::is_none")
  )]
  symbol: Option<Symbol>,
  /// Transferred amount (wire key `"a"`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  amount: Decimal,
  /// Transfer event category (wire key `"et"`).
  #[cfg_attr(feature = "serde", serde(rename = "et"))]
  event_type: BalanceEventType,
  /// Event timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
}

/// Liquidation or ADL notification push row on channel `"account_liquidations"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountLiquidation {
  /// Account Solana public key (wire key `"u"`).
  #[cfg_attr(feature = "serde", serde(rename = "u"))]
  account: SolanaPubkey,
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Liquidated position side (wire key `"d"`).
  #[cfg_attr(feature = "serde", serde(rename = "d"))]
  side: OrderSide,
  /// Liquidated base quantity (wire key `"a"`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  amount: Decimal,
  /// Liquidation execution price (wire key `"p"`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Liquidation classification (wire key `"lt"`).
  #[cfg_attr(feature = "serde", serde(rename = "lt"))]
  liquidation_type: LiquidationType,
  /// Liquidation timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
}

/// Typed `data` payload returned inside [`WsActionResponse`] on successful WS trading RPCs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsActionData {
  /// Exchange-assigned order ID (wire key `"i"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "i", default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Echoed client order ID UUID (wire key `"I"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "I", default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "s", default, skip_serializing_if = "Option::is_none")
  )]
  symbol: Option<Symbol>,
  /// Cancelled order count on `cancel_all_orders` responses.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  cancelled_count: Option<u64>,
}

/// Response frame emitted by Pacifica for WebSocket trading RPCs
/// (`create_order`, `create_market_order`, `edit_order`, `batch_order`, `cancel_order`,
/// `cancel_all_orders`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsActionResponse {
  /// WebSocket status/error code (`200` on success).
  code: WsErrorCode,
  /// Echoed client request correlation UUID.
  id: WsRequestId,
  /// Trading operation type (`"create_order"`, `"cancel_order"`, etc.).
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  operation_type: OperationType,
  /// Server response timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
  /// Action result payload (present when `code == 200`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  data: Option<WsActionData>,
  /// Error description string (present when `code != 200`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  err: Option<Utf8Bytes>,
  /// Rolling credit rate-limit telemetry (`rl`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "rl", default, skip_serializing_if = "Option::is_none")
  )]
  rate_limit: Option<RateLimitState>,
}

impl WsActionResponse {
  /// Returns `true` if `code` is [`WsErrorCode::SUCCESS`] (`200`).
  #[inline]
  pub const fn is_ok(&self) -> bool {
    self.code.is_success()
  }
}

/// Complete inbound Pacifica WebSocket message covering control frames, all 6 public market data
/// streams, all 11 private account streams, and low-latency trading RPC replies.
///
/// Deserialization streams directly when `"channel"` precedes `"data"` and transparently buffers
/// out-of-order JSON objects (`"data"` before `"channel"` or RPC fields in any order) using a
/// `no_std + alloc` buffer that preserves exact `strict-serde` checks.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsMessage {
  /// Subscription acknowledgement (`channel: "subscribe"`).
  SubscribeAck(WsSubscribeSource),
  /// Unsubscription acknowledgement (`channel: "unsubscribe"`).
  UnsubscribeAck(WsSubscribeSource),
  /// Keepalive reply (`{"channel": "pong"}`).
  Pong,
  /// All-market prices snapshot (`channel: "prices"`).
  Prices(ThinVec<MarketPrice>),
  /// Aggregated orderbook snapshot (`channel: "book"`).
  Book(OrderBook),
  /// Best bid/offer top-of-book push (`channel: "bbo"`).
  Bbo(Box<WsBbo>),
  /// Public executed trades batch (`channel: "trades"`).
  Trades(ThinVec<WsTrade>),
  /// Trade-price candle update (`channel: "candle"`).
  Candle(Box<Candle>),
  /// Mark-price candle update (`channel: "mark_price_candle"`).
  MarkCandle(Box<MarkCandle>),
  /// Private margin mode update (`channel: "account_margin"`).
  AccountMargin(WsAccountMargin),
  /// Private leverage update (`channel: "account_leverage"`).
  AccountLeverage(WsAccountLeverage),
  /// Private account equity/collateral update (`channel: "account_info"`).
  AccountInfo(Box<WsAccountInfo>),
  /// Private positions snapshot or delta (`channel: "account_positions"`).
  AccountPositions(ThinVec<WsAccountPosition>),
  /// Private order lifecycle updates (`channel: "account_order_updates"`).
  AccountOrderUpdates(ThinVec<WsAccountOrderUpdate>),
  /// Private order strategy updates (`channel: "account_order_strategy_updates"`).
  AccountOrderStrategyUpdates(ThinVec<WsAccountOrderStrategyUpdate>),
  /// Private active TWAP orders (`channel: "account_twap_orders"`).
  AccountTwapOrders(ThinVec<WsAccountTwapOrder>),
  /// Private TWAP execution updates (`channel: "account_twap_order_updates"`).
  AccountTwapOrderUpdates(ThinVec<WsAccountTwapOrderUpdate>),
  /// Private fill executions (`channel: "account_trades"`).
  AccountTrades(ThinVec<WsAccountTrade>),
  /// Private deposit/withdrawal/transfer events (`channel: "account_transfers"`).
  AccountTransfers(ThinVec<WsAccountTransfer>),
  /// Private liquidation / ADL events (`channel: "account_liquidations"`).
  AccountLiquidations(ThinVec<WsAccountLiquidation>),
  /// Trading RPC acknowledgement / error with `rl` rate-limit state.
  ActionResponse(Box<WsActionResponse>),
}

impl WsMessage {
  /// Returns the `"channel"` name for push/control frames, or `None` for trading RPC
  /// [`Self::ActionResponse`] frames.
  #[inline]
  pub const fn channel_name(&self) -> Option<&'static str> {
    match self {
      Self::SubscribeAck(_) => Some("subscribe"),
      Self::UnsubscribeAck(_) => Some("unsubscribe"),
      Self::Pong => Some("pong"),
      Self::Prices(_) => Some("prices"),
      Self::Book(_) => Some("book"),
      Self::Bbo(_) => Some("bbo"),
      Self::Trades(_) => Some("trades"),
      Self::Candle(_) => Some("candle"),
      Self::MarkCandle(_) => Some("mark_price_candle"),
      Self::AccountMargin(_) => Some("account_margin"),
      Self::AccountLeverage(_) => Some("account_leverage"),
      Self::AccountInfo(_) => Some("account_info"),
      Self::AccountPositions(_) => Some("account_positions"),
      Self::AccountOrderUpdates(_) => Some("account_order_updates"),
      Self::AccountOrderStrategyUpdates(_) => Some("account_order_strategy_updates"),
      Self::AccountTwapOrders(_) => Some("account_twap_orders"),
      Self::AccountTwapOrderUpdates(_) => Some("account_twap_order_updates"),
      Self::AccountTrades(_) => Some("account_trades"),
      Self::AccountTransfers(_) => Some("account_transfers"),
      Self::AccountLiquidations(_) => Some("account_liquidations"),
      Self::ActionResponse(_) => None,
    }
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::{error::Empty, utils::serde::BufferedValue};

  const CHANNEL_VARIANTS: &[&str] = &[
    "subscribe",
    "unsubscribe",
    "pong",
    "prices",
    "book",
    "bbo",
    "trades",
    "candle",
    "mark_price_candle",
    "account_margin",
    "account_leverage",
    "account_info",
    "account_positions",
    "account_order_updates",
    "account_order_strategy_updates",
    "account_twap_orders",
    "account_twap_order_updates",
    "account_trades",
    "account_transfers",
    "account_liquidations",
  ];

  fn decode_buffered_channel<E: DeError>(
    channel: &str,
    raw: BufferedValue,
  ) -> Result<WsMessage, E> {
    match channel {
      "subscribe" => Ok(WsMessage::SubscribeAck(raw.deserialize_into()?)),
      "unsubscribe" => Ok(WsMessage::UnsubscribeAck(raw.deserialize_into()?)),
      "pong" => {
        let _: Empty = raw.deserialize_into()?;
        Ok(WsMessage::Pong)
      }
      "prices" => Ok(WsMessage::Prices(raw.deserialize_into()?)),
      "book" => Ok(WsMessage::Book(raw.deserialize_into()?)),
      "bbo" => Ok(WsMessage::Bbo(Box::new(raw.deserialize_into()?))),
      "trades" => Ok(WsMessage::Trades(raw.deserialize_into()?)),
      "candle" => Ok(WsMessage::Candle(Box::new(raw.deserialize_into()?))),
      "mark_price_candle" => Ok(WsMessage::MarkCandle(Box::new(raw.deserialize_into()?))),
      "account_margin" => Ok(WsMessage::AccountMargin(raw.deserialize_into()?)),
      "account_leverage" => Ok(WsMessage::AccountLeverage(raw.deserialize_into()?)),
      "account_info" => Ok(WsMessage::AccountInfo(Box::new(raw.deserialize_into()?))),
      "account_positions" => Ok(WsMessage::AccountPositions(raw.deserialize_into()?)),
      "account_order_updates" => Ok(WsMessage::AccountOrderUpdates(raw.deserialize_into()?)),
      "account_order_strategy_updates" => Ok(WsMessage::AccountOrderStrategyUpdates(
        raw.deserialize_into()?,
      )),
      "account_twap_orders" => Ok(WsMessage::AccountTwapOrders(raw.deserialize_into()?)),
      "account_twap_order_updates" => {
        Ok(WsMessage::AccountTwapOrderUpdates(raw.deserialize_into()?))
      }
      "account_trades" => Ok(WsMessage::AccountTrades(raw.deserialize_into()?)),
      "account_transfers" => Ok(WsMessage::AccountTransfers(raw.deserialize_into()?)),
      "account_liquidations" => Ok(WsMessage::AccountLiquidations(raw.deserialize_into()?)),
      other => Err(E::unknown_variant(other, CHANNEL_VARIANTS)),
    }
  }

  impl Serialize for WsMessage {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Pong => {
          let mut map = serializer.serialize_map(Some(1))?;
          map.serialize_entry("channel", "pong")?;
          map.end()
        }
        Self::ActionResponse(resp) => resp.serialize(serializer),
        other => {
          let channel = other.channel_name().unwrap_or("");
          let mut map = serializer.serialize_map(Some(2))?;
          map.serialize_entry("channel", channel)?;
          match other {
            Self::SubscribeAck(v) | Self::UnsubscribeAck(v) => map.serialize_entry("data", v)?,
            Self::Prices(v) => map.serialize_entry("data", v)?,
            Self::Book(v) => map.serialize_entry("data", v)?,
            Self::Bbo(v) => map.serialize_entry("data", v)?,
            Self::Trades(v) => map.serialize_entry("data", v)?,
            Self::Candle(v) => map.serialize_entry("data", v)?,
            Self::MarkCandle(v) => map.serialize_entry("data", v)?,
            Self::AccountMargin(v) => map.serialize_entry("data", v)?,
            Self::AccountLeverage(v) => map.serialize_entry("data", v)?,
            Self::AccountInfo(v) => map.serialize_entry("data", v)?,
            Self::AccountPositions(v) => map.serialize_entry("data", v)?,
            Self::AccountOrderUpdates(v) => map.serialize_entry("data", v)?,
            Self::AccountOrderStrategyUpdates(v) => map.serialize_entry("data", v)?,
            Self::AccountTwapOrders(v) => map.serialize_entry("data", v)?,
            Self::AccountTwapOrderUpdates(v) => map.serialize_entry("data", v)?,
            Self::AccountTrades(v) => map.serialize_entry("data", v)?,
            Self::AccountTransfers(v) => map.serialize_entry("data", v)?,
            Self::AccountLiquidations(v) => map.serialize_entry("data", v)?,
            Self::Pong | Self::ActionResponse(_) => unreachable!(),
          }
          map.end()
        }
      }
    }
  }

  impl<'de> Deserialize<'de> for WsMessage {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct MessageVisitor;

      impl<'de> Visitor<'de> for MessageVisitor {
        type Value = WsMessage;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Pacifica WebSocket message object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut channel: Option<Utf8Bytes> = None;
          let mut channel_msg: Option<WsMessage> = None;
          let mut raw_data: Option<BufferedValue> = None;

          let mut code: Option<WsErrorCode> = None;
          let mut id: Option<WsRequestId> = None;
          let mut operation_type: Option<OperationType> = None;
          let mut timestamp: Option<TimestampMs> = None;
          let mut action_data: Option<Option<WsActionData>> = None;
          let mut err: Option<Option<Utf8Bytes>> = None;
          let mut rate_limit: Option<Option<RateLimitState>> = None;
          let mut saw_rpc_field = false;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "channel" => {
                if channel.is_some() {
                  return Err(A::Error::duplicate_field("channel"));
                }
                if saw_rpc_field {
                  return Err(A::Error::custom(
                    "WebSocket message cannot mix `channel` with RPC action response fields",
                  ));
                }
                channel = Some(map.next_value()?);
              }
              "data" => {
                if channel_msg.is_some() || action_data.is_some() || raw_data.is_some() {
                  return Err(A::Error::duplicate_field("data"));
                }
                if let Some(ref ch) = channel {
                  let parsed = match ch.as_str() {
                    "subscribe" => WsMessage::SubscribeAck(map.next_value()?),
                    "unsubscribe" => WsMessage::UnsubscribeAck(map.next_value()?),
                    "pong" => {
                      let _: Empty = map.next_value()?;
                      WsMessage::Pong
                    }
                    "prices" => WsMessage::Prices(map.next_value()?),
                    "book" => WsMessage::Book(map.next_value()?),
                    "bbo" => WsMessage::Bbo(Box::new(map.next_value()?)),
                    "trades" => WsMessage::Trades(map.next_value()?),
                    "candle" => WsMessage::Candle(Box::new(map.next_value()?)),
                    "mark_price_candle" => WsMessage::MarkCandle(Box::new(map.next_value()?)),
                    "account_margin" => WsMessage::AccountMargin(map.next_value()?),
                    "account_leverage" => WsMessage::AccountLeverage(map.next_value()?),
                    "account_info" => WsMessage::AccountInfo(Box::new(map.next_value()?)),
                    "account_positions" => WsMessage::AccountPositions(map.next_value()?),
                    "account_order_updates" => WsMessage::AccountOrderUpdates(map.next_value()?),
                    "account_order_strategy_updates" => {
                      WsMessage::AccountOrderStrategyUpdates(map.next_value()?)
                    }
                    "account_twap_orders" => WsMessage::AccountTwapOrders(map.next_value()?),
                    "account_twap_order_updates" => {
                      WsMessage::AccountTwapOrderUpdates(map.next_value()?)
                    }
                    "account_trades" => WsMessage::AccountTrades(map.next_value()?),
                    "account_transfers" => WsMessage::AccountTransfers(map.next_value()?),
                    "account_liquidations" => WsMessage::AccountLiquidations(map.next_value()?),
                    other => return Err(A::Error::unknown_variant(other, CHANNEL_VARIANTS)),
                  };
                  channel_msg = Some(parsed);
                } else if saw_rpc_field {
                  action_data = Some(map.next_value()?);
                } else {
                  raw_data = Some(map.next_value()?);
                }
              }
              "code" => {
                if code.is_some() {
                  return Err(A::Error::duplicate_field("code"));
                }
                if channel.is_some() {
                  return Err(A::Error::custom(
                    "WebSocket message cannot mix `channel` with `code`",
                  ));
                }
                saw_rpc_field = true;
                code = Some(map.next_value()?);
              }
              "id" => {
                if id.is_some() {
                  return Err(A::Error::duplicate_field("id"));
                }
                if channel.is_some() {
                  return Err(A::Error::custom(
                    "WebSocket message cannot mix `channel` with `id`",
                  ));
                }
                saw_rpc_field = true;
                id = Some(map.next_value()?);
              }
              "type" => {
                if operation_type.is_some() {
                  return Err(A::Error::duplicate_field("type"));
                }
                if channel.is_some() {
                  return Err(A::Error::custom(
                    "WebSocket message cannot mix `channel` with `type`",
                  ));
                }
                saw_rpc_field = true;
                operation_type = Some(map.next_value()?);
              }
              "t" => {
                if timestamp.is_some() {
                  return Err(A::Error::duplicate_field("t"));
                }
                if channel.is_some() {
                  return Err(A::Error::custom(
                    "WebSocket message cannot mix `channel` with `t`",
                  ));
                }
                saw_rpc_field = true;
                timestamp = Some(map.next_value()?);
              }
              "err" => {
                if err.is_some() {
                  return Err(A::Error::duplicate_field("err"));
                }
                if channel.is_some() {
                  return Err(A::Error::custom(
                    "WebSocket message cannot mix `channel` with `err`",
                  ));
                }
                saw_rpc_field = true;
                err = Some(map.next_value()?);
              }
              "rl" => {
                if rate_limit.is_some() {
                  return Err(A::Error::duplicate_field("rl"));
                }
                if channel.is_some() {
                  return Err(A::Error::custom(
                    "WebSocket message cannot mix `channel` with `rl`",
                  ));
                }
                saw_rpc_field = true;
                rate_limit = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["channel", "data", "code", "id", "type", "t", "err", "rl"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          if let Some(ch) = channel {
            match (ch.as_str(), channel_msg, raw_data) {
              ("pong", None, None) => Ok(WsMessage::Pong),
              (_, Some(msg), None) => Ok(msg),
              (name, None, Some(raw)) => decode_buffered_channel(name, raw),
              (name, None, None) => {
                if CHANNEL_VARIANTS.contains(&name) {
                  Err(A::Error::missing_field("data"))
                } else {
                  Err(A::Error::unknown_variant(name, CHANNEL_VARIANTS))
                }
              }
              (_, Some(_), Some(_)) => unreachable!(),
            }
          } else if saw_rpc_field {
            let code = code.ok_or_else(|| A::Error::missing_field("code"))?;
            let id = id.ok_or_else(|| A::Error::missing_field("id"))?;
            let operation_type = operation_type.ok_or_else(|| A::Error::missing_field("type"))?;
            let timestamp = timestamp.ok_or_else(|| A::Error::missing_field("t"))?;
            let data = match (action_data, raw_data) {
              (Some(d), None) => d,
              (None, Some(raw)) => raw.deserialize_into()?,
              (None, None) => None,
              (Some(_), Some(_)) => unreachable!(),
            };
            Ok(WsMessage::ActionResponse(Box::new(WsActionResponse {
              code,
              id,
              operation_type,
              timestamp,
              data,
              err: err.flatten(),
              rate_limit: rate_limit.flatten(),
            })))
          } else {
            Err(A::Error::missing_field("channel"))
          }
        }
      }

      deserializer.deserialize_map(MessageVisitor)
    }
  }
};
