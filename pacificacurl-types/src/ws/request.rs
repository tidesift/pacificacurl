//! Outbound WebSocket subscription, heartbeat, and trading RPC request models (`/ws`).

use std::boxed::Box;

use packvec::ThinVec;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

use crate::{
  decimal::Decimal,
  enums::{CandleInterval, OperationType, OrderSide, TimeInForce},
  ids::{
    BuilderCode, ClientOrderId, OrderId, SolanaPubkey, SolanaSignature, Symbol, TimestampMs,
    WsRequestId,
  },
  rest::trading::OrderTpSl,
};

/// Single-symbol public subscription selector used by `bbo` and `trades`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsSymbolSubscription {
  /// Case-sensitive market symbol.
  symbol: Symbol,
}

/// Orderbook subscription selector (`source: "book"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsBookSubscription {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Optional price aggregation level (`1`, `10`, `100`, `1000`, `10000`, etc.).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  agg_level: Option<u32>,
}

/// Candlestick subscription selector used by `candle` and `mark_price_candle`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsCandleSubscription {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Candlestick interval (`1m`, `5m`, `1h`, `1d`, etc.).
  interval: CandleInterval,
}

/// Private account-keyed subscription selector shared by all 11 `account_*` channels.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsAccountSubscription {
  /// Main account Solana public key.
  account: SolanaPubkey,
}

/// Public (6) and private (11) WebSocket subscription source descriptors placed in `params`
/// on `subscribe` / `unsubscribe` requests and echoed on subscription ACKs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsSubscribeSource {
  // Public sources (6)
  /// All-symbol price snapshot stream (`source: "prices"`).
  Prices,
  /// Aggregated L2 orderbook stream (`source: "book"`).
  Book(WsBookSubscription),
  /// Best bid/offer top-of-book stream (`source: "bbo"`).
  Bbo(WsSymbolSubscription),
  /// Public executed trades stream (`source: "trades"`).
  Trades(WsSymbolSubscription),
  /// Trade-price candlestick stream (`source: "candle"`).
  Candle(WsCandleSubscription),
  /// Mark-price candlestick stream (`source: "mark_price_candle"`).
  MarkPriceCandle(WsCandleSubscription),

  // Private sources (11)
  /// Account margin mode updates (`source: "account_margin"`).
  AccountMargin(WsAccountSubscription),
  /// Account leverage updates (`source: "account_leverage"`).
  AccountLeverage(WsAccountSubscription),
  /// Account equity, balance, and unified collateral updates (`source: "account_info"`).
  AccountInfo(WsAccountSubscription),
  /// Open positions snapshot and updates (`source: "account_positions"`).
  AccountPositions(WsAccountSubscription),
  /// Order lifecycle updates (`source: "account_order_updates"`).
  AccountOrderUpdates(WsAccountSubscription),
  /// Server-side order strategy updates (`source: "account_order_strategy_updates"`).
  AccountOrderStrategyUpdates(WsAccountSubscription),
  /// Active TWAP orders stream (`source: "account_twap_orders"`).
  AccountTwapOrders(WsAccountSubscription),
  /// Incremental TWAP execution updates (`source: "account_twap_order_updates"`).
  AccountTwapOrderUpdates(WsAccountSubscription),
  /// Private trade fill stream (`source: "account_trades"`).
  AccountTrades(WsAccountSubscription),
  /// Deposits, withdrawals, and subaccount transfers stream (`source: "account_transfers"`).
  AccountTransfers(WsAccountSubscription),
  /// Liquidation and ADL events stream (`source: "account_liquidations"`).
  AccountLiquidations(WsAccountSubscription),
}

impl WsSubscribeSource {
  /// Returns the canonical wire `"source"` string for this subscription.
  #[inline]
  pub const fn source_name(&self) -> &'static str {
    match self {
      Self::Prices => "prices",
      Self::Book(_) => "book",
      Self::Bbo(_) => "bbo",
      Self::Trades(_) => "trades",
      Self::Candle(_) => "candle",
      Self::MarkPriceCandle(_) => "mark_price_candle",
      Self::AccountMargin(_) => "account_margin",
      Self::AccountLeverage(_) => "account_leverage",
      Self::AccountInfo(_) => "account_info",
      Self::AccountPositions(_) => "account_positions",
      Self::AccountOrderUpdates(_) => "account_order_updates",
      Self::AccountOrderStrategyUpdates(_) => "account_order_strategy_updates",
      Self::AccountTwapOrders(_) => "account_twap_orders",
      Self::AccountTwapOrderUpdates(_) => "account_twap_order_updates",
      Self::AccountTrades(_) => "account_trades",
      Self::AccountTransfers(_) => "account_transfers",
      Self::AccountLiquidations(_) => "account_liquidations",
    }
  }

  /// Returns `true` if this subscription targets an account-scoped private channel.
  #[inline]
  pub const fn is_private(&self) -> bool {
    matches!(
      self,
      Self::AccountMargin(_)
        | Self::AccountLeverage(_)
        | Self::AccountInfo(_)
        | Self::AccountPositions(_)
        | Self::AccountOrderUpdates(_)
        | Self::AccountOrderStrategyUpdates(_)
        | Self::AccountTwapOrders(_)
        | Self::AccountTwapOrderUpdates(_)
        | Self::AccountTrades(_)
        | Self::AccountTransfers(_)
        | Self::AccountLiquidations(_)
    )
  }
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use packvec::Utf8Bytes;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  const SOURCE_VARIANTS: &[&str] = &[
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

  #[cfg(feature = "strict-serde")]
  fn reject_extra<E: DeError>(
    present: bool,
    field: &'static str,
    expected: &'static [&'static str],
  ) -> Result<(), E> {
    if present {
      Err(E::unknown_field(field, expected))
    } else {
      Ok(())
    }
  }

  impl Serialize for WsSubscribeSource {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Prices => {
          let mut map = serializer.serialize_map(Some(1))?;
          map.serialize_entry("source", "prices")?;
          map.end()
        }
        Self::Book(sub) => {
          let len = if sub.agg_level().is_some() { 3 } else { 2 };
          let mut map = serializer.serialize_map(Some(len))?;
          map.serialize_entry("source", "book")?;
          map.serialize_entry("symbol", sub.symbol())?;
          if let Some(agg_level) = sub.agg_level() {
            map.serialize_entry("agg_level", &agg_level)?;
          }
          map.end()
        }
        Self::Bbo(sub) | Self::Trades(sub) => {
          let mut map = serializer.serialize_map(Some(2))?;
          map.serialize_entry("source", self.source_name())?;
          map.serialize_entry("symbol", sub.symbol())?;
          map.end()
        }
        Self::Candle(sub) | Self::MarkPriceCandle(sub) => {
          let mut map = serializer.serialize_map(Some(3))?;
          map.serialize_entry("source", self.source_name())?;
          map.serialize_entry("symbol", sub.symbol())?;
          map.serialize_entry("interval", &sub.interval())?;
          map.end()
        }
        Self::AccountMargin(sub)
        | Self::AccountLeverage(sub)
        | Self::AccountInfo(sub)
        | Self::AccountPositions(sub)
        | Self::AccountOrderUpdates(sub)
        | Self::AccountOrderStrategyUpdates(sub)
        | Self::AccountTwapOrders(sub)
        | Self::AccountTwapOrderUpdates(sub)
        | Self::AccountTrades(sub)
        | Self::AccountTransfers(sub)
        | Self::AccountLiquidations(sub) => {
          let mut map = serializer.serialize_map(Some(2))?;
          map.serialize_entry("source", self.source_name())?;
          map.serialize_entry("account", sub.account())?;
          map.end()
        }
      }
    }
  }

  impl<'de> Deserialize<'de> for WsSubscribeSource {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct SourceVisitor;

      impl<'de> Visitor<'de> for SourceVisitor {
        type Value = WsSubscribeSource;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Pacifica WebSocket subscription params object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut source: Option<Utf8Bytes> = None;
          let mut symbol: Option<Symbol> = None;
          let mut agg_level: Option<Option<u32>> = None;
          let mut interval: Option<CandleInterval> = None;
          let mut account: Option<SolanaPubkey> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "source" => {
                if source.is_some() {
                  return Err(A::Error::duplicate_field("source"));
                }
                source = Some(map.next_value()?);
              }
              "symbol" => {
                if symbol.is_some() {
                  return Err(A::Error::duplicate_field("symbol"));
                }
                symbol = Some(map.next_value()?);
              }
              "agg_level" => {
                if agg_level.is_some() {
                  return Err(A::Error::duplicate_field("agg_level"));
                }
                agg_level = Some(map.next_value()?);
              }
              "interval" => {
                if interval.is_some() {
                  return Err(A::Error::duplicate_field("interval"));
                }
                interval = Some(map.next_value()?);
              }
              "account" => {
                if account.is_some() {
                  return Err(A::Error::duplicate_field("account"));
                }
                account = Some(map.next_value()?);
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["source", "symbol", "agg_level", "interval", "account"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          let source = source.ok_or_else(|| A::Error::missing_field("source"))?;

          #[cfg(feature = "strict-serde")]
          {
            match source.as_str() {
              "prices" => {
                reject_extra::<A::Error>(symbol.is_some(), "symbol", &["source"])?;
                reject_extra::<A::Error>(agg_level.is_some(), "agg_level", &["source"])?;
                reject_extra::<A::Error>(interval.is_some(), "interval", &["source"])?;
                reject_extra::<A::Error>(account.is_some(), "account", &["source"])?;
              }
              "book" => {
                reject_extra::<A::Error>(
                  interval.is_some(),
                  "interval",
                  &["source", "symbol", "agg_level"],
                )?;
                reject_extra::<A::Error>(
                  account.is_some(),
                  "account",
                  &["source", "symbol", "agg_level"],
                )?;
              }
              "bbo" | "trades" => {
                reject_extra::<A::Error>(agg_level.is_some(), "agg_level", &["source", "symbol"])?;
                reject_extra::<A::Error>(interval.is_some(), "interval", &["source", "symbol"])?;
                reject_extra::<A::Error>(account.is_some(), "account", &["source", "symbol"])?;
              }
              "candle" | "mark_price_candle" => {
                reject_extra::<A::Error>(
                  agg_level.is_some(),
                  "agg_level",
                  &["source", "symbol", "interval"],
                )?;
                reject_extra::<A::Error>(
                  account.is_some(),
                  "account",
                  &["source", "symbol", "interval"],
                )?;
              }
              "account_margin"
              | "account_leverage"
              | "account_info"
              | "account_positions"
              | "account_order_updates"
              | "account_order_strategy_updates"
              | "account_twap_orders"
              | "account_twap_order_updates"
              | "account_trades"
              | "account_transfers"
              | "account_liquidations" => {
                reject_extra::<A::Error>(symbol.is_some(), "symbol", &["source", "account"])?;
                reject_extra::<A::Error>(agg_level.is_some(), "agg_level", &["source", "account"])?;
                reject_extra::<A::Error>(interval.is_some(), "interval", &["source", "account"])?;
              }
              other => return Err(A::Error::unknown_variant(other, SOURCE_VARIANTS)),
            }
          }

          match source.as_str() {
            "prices" => Ok(WsSubscribeSource::Prices),
            "book" => {
              let symbol = symbol.ok_or_else(|| A::Error::missing_field("symbol"))?;
              let mut sub = WsBookSubscription::new(symbol);
              if let Some(level) = agg_level.flatten() {
                sub = sub.with_agg_level(level);
              }
              Ok(WsSubscribeSource::Book(sub))
            }
            "bbo" => {
              let symbol = symbol.ok_or_else(|| A::Error::missing_field("symbol"))?;
              Ok(WsSubscribeSource::Bbo(WsSymbolSubscription::new(symbol)))
            }
            "trades" => {
              let symbol = symbol.ok_or_else(|| A::Error::missing_field("symbol"))?;
              Ok(WsSubscribeSource::Trades(WsSymbolSubscription::new(symbol)))
            }
            "candle" => {
              let symbol = symbol.ok_or_else(|| A::Error::missing_field("symbol"))?;
              let interval = interval.ok_or_else(|| A::Error::missing_field("interval"))?;
              Ok(WsSubscribeSource::Candle(WsCandleSubscription::new(
                symbol, interval,
              )))
            }
            "mark_price_candle" => {
              let symbol = symbol.ok_or_else(|| A::Error::missing_field("symbol"))?;
              let interval = interval.ok_or_else(|| A::Error::missing_field("interval"))?;
              Ok(WsSubscribeSource::MarkPriceCandle(
                WsCandleSubscription::new(symbol, interval),
              ))
            }
            "account_margin" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountMargin(
                WsAccountSubscription::new(account),
              ))
            }
            "account_leverage" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountLeverage(
                WsAccountSubscription::new(account),
              ))
            }
            "account_info" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountInfo(WsAccountSubscription::new(
                account,
              )))
            }
            "account_positions" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountPositions(
                WsAccountSubscription::new(account),
              ))
            }
            "account_order_updates" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountOrderUpdates(
                WsAccountSubscription::new(account),
              ))
            }
            "account_order_strategy_updates" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountOrderStrategyUpdates(
                WsAccountSubscription::new(account),
              ))
            }
            "account_twap_orders" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountTwapOrders(
                WsAccountSubscription::new(account),
              ))
            }
            "account_twap_order_updates" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountTwapOrderUpdates(
                WsAccountSubscription::new(account),
              ))
            }
            "account_trades" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountTrades(
                WsAccountSubscription::new(account),
              ))
            }
            "account_transfers" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountTransfers(
                WsAccountSubscription::new(account),
              ))
            }
            "account_liquidations" => {
              let account = account.ok_or_else(|| A::Error::missing_field("account"))?;
              Ok(WsSubscribeSource::AccountLiquidations(
                WsAccountSubscription::new(account),
              ))
            }
            other => Err(A::Error::unknown_variant(other, SOURCE_VARIANTS)),
          }
        }
      }

      deserializer.deserialize_map(SourceVisitor)
    }
  }
};

/// Signed WebSocket `create_order` limit order parameters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(
    const,
    attrs(
      inline,
      allow(
        clippy::too_many_arguments,
        reason = "Pacifica WS create_order wire payload has 8 required fields"
      )
    )
  ),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsCreateOrderParams {
  /// Main Solana account public key.
  account: SolanaPubkey,
  /// Base58-encoded Ed25519 signature.
  signature: SolanaSignature,
  /// Signing timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Market symbol.
  symbol: Symbol,
  /// Limit price.
  price: Decimal,
  /// Base quantity.
  amount: Decimal,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Time-in-force policy (`"GTC"`, `"IOC"`, `"ALO"`, `"TOB"`).
  tif: TimeInForce,
  /// Optional delegated agent wallet public key.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  agent_wallet: Option<SolanaPubkey>,
  /// Optional signature expiry window in milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expiry_window: Option<u64>,
  /// Restrict order to reducing an existing position.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  reduce_only: bool,
  /// Optional client order identifier (UUID).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Optional attached take-profit leg.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  take_profit: Option<OrderTpSl>,
  /// Optional attached stop-loss leg.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_loss: Option<OrderTpSl>,
  /// Optional Builder Program code.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_code: Option<BuilderCode>,
  /// Optional per-order builder fee rate override.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_rate: Option<Decimal>,
}

/// Signed WebSocket `create_market_order` parameters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsCreateMarketOrderParams {
  /// Main Solana account public key.
  account: SolanaPubkey,
  /// Base58-encoded Ed25519 signature.
  signature: SolanaSignature,
  /// Signing timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Market symbol.
  symbol: Symbol,
  /// Base quantity.
  amount: Decimal,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Maximum acceptable slippage percentage.
  slippage_percent: Decimal,
  /// Optional delegated agent wallet public key.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  agent_wallet: Option<SolanaPubkey>,
  /// Optional signature expiry window in milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expiry_window: Option<u64>,
  /// Restrict order to reducing an existing position.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  reduce_only: bool,
  /// Optional client order identifier (UUID).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Optional attached take-profit leg.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  take_profit: Option<OrderTpSl>,
  /// Optional attached stop-loss leg.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_loss: Option<OrderTpSl>,
  /// Optional Builder Program code.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_code: Option<BuilderCode>,
  /// Optional per-order builder fee rate override.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_rate: Option<Decimal>,
}

/// Signed WebSocket `edit_order` parameters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsEditOrderParams {
  /// Main Solana account public key.
  account: SolanaPubkey,
  /// Base58-encoded Ed25519 signature.
  signature: SolanaSignature,
  /// Signing timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Market symbol.
  symbol: Symbol,
  /// Replacement limit price.
  price: Decimal,
  /// Replacement base quantity.
  amount: Decimal,
  /// Optional delegated agent wallet public key.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  agent_wallet: Option<SolanaPubkey>,
  /// Optional signature expiry window in milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expiry_window: Option<u64>,
  /// System order ID to edit (provide either `order_id` or `client_order_id`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Client order ID to edit (provide either `order_id` or `client_order_id`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
}

/// Signed WebSocket `cancel_order` parameters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsCancelOrderParams {
  /// Main Solana account public key.
  account: SolanaPubkey,
  /// Base58-encoded Ed25519 signature.
  signature: SolanaSignature,
  /// Signing timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Market symbol.
  symbol: Symbol,
  /// Optional delegated agent wallet public key.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  agent_wallet: Option<SolanaPubkey>,
  /// Optional signature expiry window in milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expiry_window: Option<u64>,
  /// System order ID to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Client order ID to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
}

/// Signed WebSocket `cancel_all_orders` parameters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsCancelAllOrdersParams {
  /// Main Solana account public key.
  account: SolanaPubkey,
  /// Base58-encoded Ed25519 signature.
  signature: SolanaSignature,
  /// Signing timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Cancel across all symbols when `true`.
  all_symbols: bool,
  /// Exclude reduce-only orders when `true`.
  exclude_reduce_only: bool,
  /// Optional delegated agent wallet public key.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  agent_wallet: Option<SolanaPubkey>,
  /// Optional signature expiry window in milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expiry_window: Option<u64>,
  /// Target market symbol when `all_symbols == false`.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  symbol: Option<Symbol>,
}

/// Single action entry inside [`WsBatchOrderParams::orders`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsBatchOrderItem {
  /// Operation kind (`"create_order"`, `"cancel_order"`, `"edit_order"`, etc.).
  action: OperationType,
  /// Market symbol.
  symbol: Symbol,
  /// Optional order side (`"bid"` or `"ask"`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  side: Option<OrderSide>,
  /// Optional limit price.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price: Option<Decimal>,
  /// Optional base quantity.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  amount: Option<Decimal>,
  /// Optional time-in-force policy.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  tif: Option<TimeInForce>,
  /// Optional reduce-only flag.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reduce_only: Option<bool>,
  /// Optional target order ID.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Optional client order identifier.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Optional slippage percentage for market actions.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  slippage_percent: Option<Decimal>,
  /// Optional Builder Program code.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_code: Option<BuilderCode>,
  /// Optional builder fee rate override.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_rate: Option<Decimal>,
}

/// Signed WebSocket `batch_order` parameters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsBatchOrderParams {
  /// Main Solana account public key.
  account: SolanaPubkey,
  /// Base58-encoded Ed25519 signature.
  signature: SolanaSignature,
  /// Signing timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Sequential batch order actions.
  #[view(get(const = false))]
  orders: ThinVec<WsBatchOrderItem>,
  /// Optional delegated agent wallet public key.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  agent_wallet: Option<SolanaPubkey>,
  /// Optional signature expiry window in milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expiry_window: Option<u64>,
}

/// Externally-tagged `params` object inside a WebSocket trading RPC frame
/// (`{"create_order": ...}`, `{"create_market_order": ...}`, etc.).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[non_exhaustive]
pub enum WsTradingAction {
  /// Create a limit order (`"create_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "create_order"))]
  CreateOrder(Box<WsCreateOrderParams>),
  /// Create a market order (`"create_market_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "create_market_order"))]
  CreateMarketOrder(Box<WsCreateMarketOrderParams>),
  /// Edit an existing order (`"edit_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "edit_order"))]
  EditOrder(Box<WsEditOrderParams>),
  /// Cancel a single order (`"cancel_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "cancel_order"))]
  CancelOrder(Box<WsCancelOrderParams>),
  /// Cancel all open orders (`"cancel_all_orders"`).
  #[cfg_attr(feature = "serde", serde(rename = "cancel_all_orders"))]
  CancelAllOrders(Box<WsCancelAllOrdersParams>),
  /// Execute a sequential batch of order actions (`"batch_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "batch_order"))]
  BatchOrder(Box<WsBatchOrderParams>),
}

impl WsTradingAction {
  /// Returns the [`OperationType`] corresponding to this WebSocket trading action.
  #[inline]
  pub const fn operation_type(&self) -> OperationType {
    match self {
      Self::CreateOrder(_) => OperationType::CreateOrder,
      Self::CreateMarketOrder(_) => OperationType::CreateMarketOrder,
      Self::EditOrder(_) => OperationType::EditOrder,
      Self::CancelOrder(_) => OperationType::CancelOrder,
      Self::CancelAllOrders(_) => OperationType::CancelAllOrders,
      Self::BatchOrder(_) => OperationType::BatchOrder,
    }
  }
}

/// Low-latency WebSocket trading RPC frame (`{"id": "<uuid>", "params": { "<op>": { ... } }}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct WsTradingRequest {
  /// Client-assigned request correlation UUID echoed in [`crate::ws::WsActionResponse::id`].
  id: WsRequestId,
  /// Signed trading action payload.
  params: WsTradingAction,
}

/// Complete outbound Pacifica WebSocket frame (subscription, unsubscription, ping, or trading RPC).
///
/// Deserialization supports arbitrary JSON key order (`params` before `method` or `id`) by
/// streaming when the tag precedes `params` and falling back to an internal `no_std + alloc`
/// buffer otherwise.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum WsRequest {
  /// Subscribe to a public or private channel (`{"method": "subscribe", "params": ...}`).
  Subscribe(WsSubscribeSource),
  /// Unsubscribe from a channel (`{"method": "unsubscribe", "params": ...}`).
  Unsubscribe(WsSubscribeSource),
  /// 60-second keepalive heartbeat (`{"method": "ping"}`).
  Ping,
  /// Signed low-latency trading RPC (`{"id": "...", "params": { "<op>": ... }}`).
  Action(Box<WsTradingRequest>),
}

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;
  use packvec::Utf8Bytes;
  #[cfg(not(feature = "strict-serde"))]
  use serde::de::IgnoredAny;
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  use crate::{enums::WsMethod, error::Empty, utils::serde::BufferedValue};

  impl Serialize for WsRequest {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Subscribe(src) => {
          let mut map = serializer.serialize_map(Some(2))?;
          map.serialize_entry("method", "subscribe")?;
          map.serialize_entry("params", src)?;
          map.end()
        }
        Self::Unsubscribe(src) => {
          let mut map = serializer.serialize_map(Some(2))?;
          map.serialize_entry("method", "unsubscribe")?;
          map.serialize_entry("params", src)?;
          map.end()
        }
        Self::Ping => {
          let mut map = serializer.serialize_map(Some(1))?;
          map.serialize_entry("method", "ping")?;
          map.end()
        }
        Self::Action(req) => req.serialize(serializer),
      }
    }
  }

  impl<'de> Deserialize<'de> for WsRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct RequestVisitor;

      impl<'de> Visitor<'de> for RequestVisitor {
        type Value = WsRequest;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a Pacifica WebSocket request object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          let mut method: Option<WsMethod> = None;
          let mut id: Option<WsRequestId> = None;
          let mut sub_params: Option<WsSubscribeSource> = None;
          let mut action_params: Option<WsTradingAction> = None;
          let mut ping_params_seen = false;
          let mut raw_params: Option<BufferedValue> = None;

          while let Some(key) = map.next_key::<Utf8Bytes>()? {
            match key.as_str() {
              "method" => {
                if method.is_some() {
                  return Err(A::Error::duplicate_field("method"));
                }
                if id.is_some() {
                  return Err(A::Error::custom(
                    "WebSocket request cannot specify both `method` and `id`",
                  ));
                }
                method = Some(map.next_value()?);
              }
              "id" => {
                if id.is_some() {
                  return Err(A::Error::duplicate_field("id"));
                }
                if method.is_some() {
                  return Err(A::Error::custom(
                    "WebSocket request cannot specify both `method` and `id`",
                  ));
                }
                id = Some(map.next_value()?);
              }
              "params" => {
                if sub_params.is_some()
                  || action_params.is_some()
                  || ping_params_seen
                  || raw_params.is_some()
                {
                  return Err(A::Error::duplicate_field("params"));
                }
                if let Some(m) = method {
                  match m {
                    WsMethod::Subscribe | WsMethod::Unsubscribe => {
                      sub_params = Some(map.next_value()?);
                    }
                    WsMethod::Ping => {
                      let _: Empty = map.next_value()?;
                      ping_params_seen = true;
                    }
                  }
                } else if id.is_some() {
                  action_params = Some(map.next_value()?);
                } else {
                  raw_params = Some(map.next_value()?);
                }
              }
              unknown => {
                #[cfg(feature = "strict-serde")]
                return Err(A::Error::unknown_field(
                  unknown,
                  &["method", "id", "params"],
                ));
                #[cfg(not(feature = "strict-serde"))]
                {
                  let _ = unknown;
                  let _: IgnoredAny = map.next_value()?;
                }
              }
            }
          }

          if let Some(m) = method {
            match m {
              WsMethod::Ping => {
                if let Some(raw) = raw_params {
                  let _: Empty = raw.deserialize_into()?;
                }
                Ok(WsRequest::Ping)
              }
              WsMethod::Subscribe => {
                let src = match (sub_params, raw_params) {
                  (Some(s), None) => s,
                  (None, Some(raw)) => raw.deserialize_into()?,
                  (None, None) => return Err(A::Error::missing_field("params")),
                  (Some(_), Some(_)) => unreachable!(),
                };
                Ok(WsRequest::Subscribe(src))
              }
              WsMethod::Unsubscribe => {
                let src = match (sub_params, raw_params) {
                  (Some(s), None) => s,
                  (None, Some(raw)) => raw.deserialize_into()?,
                  (None, None) => return Err(A::Error::missing_field("params")),
                  (Some(_), Some(_)) => unreachable!(),
                };
                Ok(WsRequest::Unsubscribe(src))
              }
            }
          } else if let Some(req_id) = id {
            let params = match (action_params, raw_params) {
              (Some(a), None) => a,
              (None, Some(raw)) => raw.deserialize_into()?,
              (None, None) => return Err(A::Error::missing_field("params")),
              (Some(_), Some(_)) => unreachable!(),
            };
            Ok(WsRequest::Action(Box::new(WsTradingRequest::new(
              req_id, params,
            ))))
          } else {
            Err(A::Error::missing_field("method"))
          }
        }
      }

      deserializer.deserialize_map(RequestVisitor)
    }
  }
};
