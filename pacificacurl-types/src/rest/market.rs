//! Public market data, spot collateral, bridge, and money-market REST models (`/api/v1/*`).

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

pub use crate::error::{ApiResponse, ErrorDetails, FieldLocSegment, InvalidField};
use crate::{
  decimal::Decimal,
  enums::{CandleInterval, ExecutionMode, InstrumentType, TradeCause, TradeEventType, TradeSide},
  ids::{LastId, SolanaPubkey, Symbol, TimestampMs},
};

/// Perpetual or spot market specification returned by `GET /api/v1/info`.
///
/// Symbols are strictly case-sensitive on Pacifica (for example, `BTC`, `ETH`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketInfo {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Minimum price increment.
  tick_size: Decimal,
  /// Minimum allowed order price.
  min_tick: Decimal,
  /// Maximum allowed order price.
  max_tick: Decimal,
  /// Minimum base-asset order quantity increment.
  lot_size: Decimal,
  /// Maximum allowed leverage for this market.
  max_leverage: u32,
  /// Whether this market strictly requires isolated margin mode.
  isolated_only: bool,
  /// Minimum order notional size in USD.
  min_order_size: Decimal,
  /// Maximum order notional size in USD.
  max_order_size: Decimal,
  /// Previous hourly funding rate.
  funding_rate: Decimal,
  /// Estimated funding rate for the upcoming hourly settlement.
  next_funding_rate: Decimal,
  /// Market listing timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Instrument category (`"perpetual"` or `"spot"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  instrument_type: Option<InstrumentType>,
  /// Underlying base asset symbol (for example, `ETH`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  base_asset: Option<Symbol>,
  /// Supported execution modes (for example, `["orderbook", "rfq"]`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  execution_modes: ThinVec<ExecutionMode>,
}

impl MarketInfo {
  /// Returns `true` if `execution_modes` includes [`ExecutionMode::Rfq`].
  #[inline]
  pub fn supports_rfq(&self) -> bool {
    self.execution_modes.contains(&ExecutionMode::Rfq)
  }

  /// Returns `true` if `instrument_type` is [`InstrumentType::Spot`].
  #[inline]
  pub const fn is_spot(&self) -> bool {
    matches!(self.instrument_type, Some(InstrumentType::Spot))
  }
}

/// Real-time market price, funding, open interest, and 24-hour volume snapshot returned by
/// `GET /api/v1/info/prices`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarketPrice {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Current mark price.
  mark: Decimal,
  /// Current orderbook mid price.
  mid: Decimal,
  /// Current weighted spot oracle price.
  oracle: Decimal,
  /// Last settled hourly funding rate.
  funding: Decimal,
  /// Estimated upcoming hourly funding rate.
  next_funding: Decimal,
  /// Current open interest.
  open_interest: Decimal,
  /// Rolling 24-hour trading volume.
  volume_24h: Decimal,
  /// Reference price from 24 hours ago.
  yesterday_price: Decimal,
  /// Snapshot timestamp in Unix milliseconds.
  timestamp: TimestampMs,
}

/// Single aggregated price level (`{"p", "a", "n"}`) in [`OrderBook`] and WebSocket book frames.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BookLevel {
  /// Price of this book level (wire key `"p"`).
  #[cfg_attr(feature = "serde", serde(rename = "p"))]
  price: Decimal,
  /// Aggregate resting quantity at this price (wire key `"a"`).
  #[cfg_attr(feature = "serde", serde(rename = "a"))]
  amount: Decimal,
  /// Number of individual orders resting at this price (wire key `"n"`).
  #[cfg_attr(feature = "serde", serde(rename = "n"))]
  order_count: u64,
}

/// Aggregated L2 orderbook snapshot returned by `GET /api/v1/book` (`{s, l: [bids, asks], t}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderBook {
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Two-element tuple array `[bids, asks]` (wire key `"l"`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  levels: [ThinVec<BookLevel>; 2],
  /// Snapshot timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  timestamp: TimestampMs,
  /// Optional monotonic per-symbol Last ID (wire key `"li"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "li", default, skip_serializing_if = "Option::is_none")
  )]
  last_id: Option<LastId>,
}

impl OrderBook {
  /// Returns the resting bid levels sorted best-to-worst.
  #[inline]
  pub fn bids(&self) -> &[BookLevel] {
    self.levels[0].as_slice()
  }

  /// Returns the resting ask levels sorted best-to-worst.
  #[inline]
  pub fn asks(&self) -> &[BookLevel] {
    self.levels[1].as_slice()
  }
}

/// Public executed trade row returned by `GET /api/v1/trades`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PublicTrade {
  /// Liquidity role (`"fulfill_taker"` or `"fulfill_maker"`).
  event_type: TradeEventType,
  /// Execution price.
  price: Decimal,
  /// Executed base quantity.
  amount: Decimal,
  /// Four-way trade direction (`open_long`, `open_short`, `close_long`, `close_short`).
  side: TradeSide,
  /// Execution cause (`normal`, `liquidation`, etc.).
  cause: TradeCause,
  /// Execution timestamp in Unix milliseconds.
  created_at: TimestampMs,
}

/// Trade-price OHLCV candlestick returned by `GET /api/v1/kline` and WebSocket `candle`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct Candle {
  /// Candle open timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  start_time: TimestampMs,
  /// Candle close timestamp in Unix milliseconds (wire key `"T"`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  end_time: TimestampMs,
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Candle interval (wire key `"i"`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  interval: CandleInterval,
  /// Opening price (wire key `"o"`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  open: Decimal,
  /// Closing price (wire key `"c"`).
  #[cfg_attr(feature = "serde", serde(rename = "c"))]
  close: Decimal,
  /// Highest price in the interval (wire key `"h"`).
  #[cfg_attr(feature = "serde", serde(rename = "h"))]
  high: Decimal,
  /// Lowest price in the interval (wire key `"l"`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  low: Decimal,
  /// Base-asset traded volume (wire key `"v"`).
  #[cfg_attr(feature = "serde", serde(rename = "v"))]
  volume: Decimal,
  /// Number of trades in the interval (wire key `"n"`).
  #[cfg_attr(feature = "serde", serde(rename = "n"))]
  trade_count: u64,
}

/// Mark-price OHLC candlestick returned by `GET /api/v1/kline/mark` and WebSocket `mark_price_candle`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct MarkCandle {
  /// Candle open timestamp in Unix milliseconds (wire key `"t"`).
  #[cfg_attr(feature = "serde", serde(rename = "t"))]
  start_time: TimestampMs,
  /// Candle close timestamp in Unix milliseconds (wire key `"T"`).
  #[cfg_attr(feature = "serde", serde(rename = "T"))]
  end_time: TimestampMs,
  /// Market symbol (wire key `"s"`).
  #[cfg_attr(feature = "serde", serde(rename = "s"))]
  symbol: Symbol,
  /// Candle interval (wire key `"i"`).
  #[cfg_attr(feature = "serde", serde(rename = "i"))]
  interval: CandleInterval,
  /// Opening mark price (wire key `"o"`).
  #[cfg_attr(feature = "serde", serde(rename = "o"))]
  open: Decimal,
  /// Closing mark price (wire key `"c"`).
  #[cfg_attr(feature = "serde", serde(rename = "c"))]
  close: Decimal,
  /// Highest mark price (wire key `"h"`).
  #[cfg_attr(feature = "serde", serde(rename = "h"))]
  high: Decimal,
  /// Lowest mark price (wire key `"l"`).
  #[cfg_attr(feature = "serde", serde(rename = "l"))]
  low: Decimal,
  /// Optional volume field when emitted on mark candles (wire key `"v"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "v", default, skip_serializing_if = "Option::is_none")
  )]
  volume: Option<Decimal>,
  /// Optional sample count when emitted on mark candles (wire key `"n"`).
  #[cfg_attr(
    feature = "serde",
    serde(rename = "n", default, skip_serializing_if = "Option::is_none")
  )]
  sample_count: Option<u64>,
}

/// Historical hourly funding settlement record returned by `GET /api/v1/funding_rate/history`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FundingHistoryItem {
  /// Oracle price at funding settlement.
  oracle_price: Decimal,
  /// Bid-side impact price used in the premium index.
  bid_impact_price: Decimal,
  /// Ask-side impact price used in the premium index.
  ask_impact_price: Decimal,
  /// Settled hourly funding rate.
  funding_rate: Decimal,
  /// Estimated funding rate for the next epoch.
  next_funding_rate: Decimal,
  /// Settlement timestamp in Unix milliseconds.
  created_at: TimestampMs,
}

/// Rolling 30-day volume fee tier returned by `GET /api/v1/info/fee_levels`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct FeeLevel {
  /// Numeric fee tier level (Tier 1..VIP3).
  tier: u32,
  /// Optional display label for the fee tier.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  name: Option<Utf8Bytes>,
  /// Minimum 30-day rolling USD volume threshold for this tier.
  min_volume_30d: Decimal,
  /// Maker fee rate fraction.
  maker_fee: Decimal,
  /// Taker fee rate fraction.
  taker_fee: Decimal,
}

/// Unified-margin money-market loan pool snapshot returned by `GET /api/v1/loan_pool`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct LoanPoolState {
  /// Optional pool asset symbol (defaults to USDC when omitted).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  asset: Option<Symbol>,
  /// Total liquidity supplied to the money-market pool.
  total_supplied: Decimal,
  /// Total liquidity currently borrowed from the pool.
  total_borrowed: Decimal,
  /// Pool utilization ratio (`total_borrowed / total_supplied`).
  utilization_rate: Decimal,
  /// Current annualized borrow interest rate.
  borrow_rate: Decimal,
  /// Current annualized auto-lending supply rate.
  lend_rate: Decimal,
  /// Optional pool state update timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  updated_at: Option<TimestampMs>,
}

/// Spot collateral asset specification returned by `GET /api/v1/spot/assets`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SpotAsset {
  /// Spot asset symbol (for example, `SOL`, `BTC`).
  symbol: Symbol,
  /// Optional SPL token mint public key on Solana.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mint: Option<SolanaPubkey>,
  /// On-chain SPL token decimal precision.
  decimals: u8,
  /// Whether this spot asset counts toward unified margin collateral.
  collateral_eligible: bool,
  /// Collateral valuation haircut applied under unified margin.
  haircut: Decimal,
  /// Optional loan-to-value ratio.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  ltv: Option<Decimal>,
  /// Optional per-account or exchange-wide collateral cap.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  max_collateral_limit: Option<Decimal>,
}

/// On-chain bridge deposit/withdrawal parameters returned by `GET /api/v1/spot/bridge/info` and
/// `GET /api/v1/spot/bridge/parameters`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BridgeInfo {
  /// Asset symbol (for example, `USDC`, `SOL`).
  symbol: Symbol,
  /// Optional Solana bridge / deposit Anchor program address.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  program_id: Option<SolanaPubkey>,
  /// Optional Solana vault token account address.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  vault: Option<SolanaPubkey>,
  /// Optional SPL token mint address.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mint: Option<SolanaPubkey>,
  /// Minimum on-chain deposit amount.
  min_deposit: Decimal,
  /// Flat withdrawal fee denominated in the asset.
  withdraw_fee: Decimal,
  /// Optional minimum withdrawal amount.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  min_withdraw: Option<Decimal>,
  /// Optional daily withdrawal limit for this asset.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  daily_withdraw_limit: Option<Decimal>,
}
