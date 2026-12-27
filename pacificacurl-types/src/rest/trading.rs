//! Order placement, editing, cancellation, batch actions, server-side order strategies,
//! TWAP orders, Print orders, and signed envelopes (`/api/v1/orders/*`, `/api/v1/order_strategies/*`,
//! `/api/v1/print/*`).

use std::boxed::Box;

use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

pub use crate::rest::account::{AccountInfo, BuilderApproval, Position};
use crate::{
  decimal::Decimal,
  enums::{
    InstrumentType, OperationType, OrderEvent, OrderSide, OrderStatus, OrderType, StrategyStatus,
    StrategyType, TimeInForce, TradeCause, TradeEventType, TradeSide, TriggerDirection,
    TriggerPriceType, TwapStatus,
  },
  error::InvalidBuilderFeeError,
  ids::{
    BuilderCode, ClientOrderId, Cursor, HistoryId, LastId, OrderId, SolanaPubkey, SolanaSignature,
    StrategyId, Symbol, TimestampMs, TwapId,
  },
};

/// Canonical pre-signature document hashed/signed with Ed25519
/// (`{"data": T, "expiry_window": u64, "timestamp": i64, "type": "<OperationType>"}`).
///
/// Field declaration order matches Pacifica's outer alphabetical canonical key ordering
/// (`data`, `expiry_window`, `timestamp`, `type`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SigningDocument<T> {
  /// Operation-specific payload signed inside `"data"`.
  #[view(get(by = ref))]
  data: T,
  /// Signature validity window in milliseconds (default `30_000` ms).
  expiry_window: u64,
  /// Signing timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Documented Pacifica signing operation type.
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  operation_type: OperationType,
}

/// Authenticated Layer 0 envelope pairing Solana Ed25519 signing metadata with an operation payload `T`.
///
/// Supports direct signing by the main wallet (`agent_wallet: None`) or delegated signing via a
/// bound API Agent Key (`agent_wallet: Some(agent_pubkey)`). `pacificacurl-proto` encodes this
/// envelope onto the wire by merging auth fields with the recursively key-sorted payload `data`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct SignedEnvelope<T> {
  /// Main Solana wallet public key that owns the account.
  account: SolanaPubkey,
  /// Base58-encoded 64-byte Ed25519 signature over the canonical signing document.
  signature: SolanaSignature,
  /// Request signing timestamp in Unix milliseconds.
  timestamp: TimestampMs,
  /// Operation payload.
  #[view(get(by = ref))]
  data: T,
  /// Optional delegated agent wallet public key when signing with a bound API Agent Key.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  agent_wallet: Option<SolanaPubkey>,
  /// Optional signature expiry window in milliseconds (defaults to `30_000` ms on the server).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expiry_window: Option<u64>,
}

impl<T> SignedEnvelope<T> {
  /// Consumes the envelope and returns its inner payload.
  #[inline]
  pub fn into_data(self) -> T {
    self.data
  }
}

/// First-class Pacifica Builder Program parameters attachable to orders, strategies, and Print
/// orders (`builder_code` + optional `fee_rate`).
///
/// Omitting `fee_rate` instructs Pacifica to use the builder's default fee rate; setting
/// `fee_rate` to `Decimal::ZERO` (`"0"`) explicitly waives the builder fee.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BuilderOrderParams {
  /// Approved Builder Program code.
  builder_code: BuilderCode,
  /// Optional per-order builder fee rate (`None` = builder default, `Some(0)` = waived).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_rate: Option<Decimal>,
}

impl BuilderOrderParams {
  /// Validates `fee_rate` against `max_fee_rate` (rejecting negative rates or rates above the cap)
  /// and constructs a [`BuilderOrderParams`].
  #[inline]
  pub fn try_with_fee_rate(
    builder_code: BuilderCode,
    fee_rate: Decimal,
    max_fee_rate: Decimal,
  ) -> Result<Self, InvalidBuilderFeeError> {
    if fee_rate.is_negative() || max_fee_rate.is_negative() || fee_rate > max_fee_rate {
      Err(InvalidBuilderFeeError::new(fee_rate, max_fee_rate))
    } else {
      Ok(Self {
        builder_code,
        fee_rate: Some(fee_rate),
      })
    }
  }
}

/// Take-profit or stop-loss trigger leg attached to limit/market orders or position TP/SL requests.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderTpSl {
  /// Price threshold that triggers this TP or SL leg.
  stop_price: Decimal,
  /// Optional limit execution price upon trigger (`None` executes as a market trigger).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  limit_price: Option<Decimal>,
  /// Optional reference price type (`mark_price`, `last_trade_price`, `mid_price`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price_type: Option<TriggerPriceType>,
  /// Optional client order identifier for the triggered child order.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
}

/// Request payload for `POST /api/v1/orders/create` (`type: "create_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateLimitOrder {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Limit price (must align to market `tick_size`).
  price: Decimal,
  /// Order quantity in base units (must align to market `lot_size`).
  amount: Decimal,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Time-in-force policy (`"GTC"`, `"IOC"`, `"ALO"`, `"TOB"`).
  tif: TimeInForce,
  /// Restrict order to only reducing an existing position.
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
  /// Optional Builder Program code (unsupported on spot markets; error `108`).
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

/// Request payload for `POST /api/v1/orders/create_market` (`type: "create_market_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateMarketOrder {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Order quantity in base units.
  amount: Decimal,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Maximum acceptable slippage percentage (for example, `"0.5"`).
  slippage_percent: Decimal,
  /// Restrict order to only reducing an existing position.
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

/// Request payload for `POST /api/v1/orders/stop/create` (`type: "create_stop_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct CreateStopOrder {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Order quantity in base units.
  amount: Decimal,
  /// Stop trigger price.
  stop_price: Decimal,
  /// Optional limit execution price upon trigger (`None` = stop-market).
  #[view(option, default(value = None))]
  price: Option<Decimal>,
  /// Optional reference price source for trigger evaluation.
  #[view(option, default(value = None))]
  trigger_price_type: Option<TriggerPriceType>,
  /// Restrict triggered order to only reducing an existing position.
  #[view(default(value = false))]
  reduce_only: bool,
  /// Optional client order identifier (UUID).
  #[view(option, default(value = None))]
  client_order_id: Option<ClientOrderId>,
  /// Optional Builder Program code.
  #[view(option, default(value = None))]
  builder_code: Option<BuilderCode>,
  /// Optional per-order builder fee rate override.
  #[view(option, default(value = None))]
  fee_rate: Option<Decimal>,
}

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, IgnoredAny},
    ser::SerializeMap,
  };

  #[derive(Serialize)]
  struct StopOrderRef<'a> {
    amount: &'a Decimal,
    stop_price: &'a Decimal,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit_price: Option<&'a Decimal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trigger_price_type: Option<&'a TriggerPriceType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_order_id: Option<&'a ClientOrderId>,
  }

  impl Serialize for CreateStopOrder {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let stop_order = StopOrderRef {
        amount: &self.amount,
        stop_price: &self.stop_price,
        limit_price: self.price.as_ref(),
        trigger_price_type: self.trigger_price_type.as_ref(),
        client_order_id: self.client_order_id.as_ref(),
      };
      let mut map = serializer.serialize_map(None)?;
      map.serialize_entry("symbol", &self.symbol)?;
      map.serialize_entry("side", &self.side)?;
      map.serialize_entry("stop_order", &stop_order)?;
      map.serialize_entry("reduce_only", &self.reduce_only)?;
      if let Some(builder_code) = &self.builder_code {
        map.serialize_entry("builder_code", builder_code)?;
      }
      if let Some(fee_rate) = &self.fee_rate {
        map.serialize_entry("fee_rate", fee_rate)?;
      }
      map.end()
    }
  }

  #[derive(Deserialize)]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct StopOrderInput {
    amount: Decimal,
    stop_price: Decimal,
    #[serde(default)]
    limit_price: Option<Decimal>,
    #[serde(default)]
    trigger_price_type: Option<TriggerPriceType>,
    #[serde(default)]
    client_order_id: Option<ClientOrderId>,
    #[serde(rename = "price", default, deserialize_with = "present")]
    legacy_price: Option<Option<IgnoredAny>>,
  }

  fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
  ) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(deserializer).map(Some)
  }

  #[derive(Deserialize)]
  #[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
  struct CreateStopOrderInput {
    symbol: Symbol,
    side: OrderSide,
    #[serde(default, deserialize_with = "present")]
    stop_order: Option<Option<StopOrderInput>>,
    #[serde(default, deserialize_with = "present")]
    amount: Option<Option<Decimal>>,
    #[serde(default, deserialize_with = "present")]
    stop_price: Option<Option<Decimal>>,
    #[serde(default, deserialize_with = "present")]
    price: Option<Option<Decimal>>,
    #[serde(rename = "limit_price", default, deserialize_with = "present")]
    root_limit_price: Option<Option<IgnoredAny>>,
    #[serde(default, deserialize_with = "present")]
    trigger_price_type: Option<Option<TriggerPriceType>>,
    #[serde(default, deserialize_with = "present")]
    client_order_id: Option<Option<ClientOrderId>>,
    #[serde(default)]
    reduce_only: bool,
    #[serde(default)]
    builder_code: Option<BuilderCode>,
    #[serde(default)]
    fee_rate: Option<Decimal>,
  }

  impl<'de> Deserialize<'de> for CreateStopOrder {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      let input = CreateStopOrderInput::deserialize(deserializer)?;
      if input.root_limit_price.is_some() {
        return Err(D::Error::custom("unexpected root limit_price"));
      }
      let stop = match input.stop_order {
        Some(nested) => {
          if input.amount.is_some()
            || input.stop_price.is_some()
            || input.price.is_some()
            || input.trigger_price_type.is_some()
            || input.client_order_id.is_some()
          {
            return Err(D::Error::custom(
              "stop order cannot mix nested and flat fields",
            ));
          }
          let nested = nested.ok_or_else(|| D::Error::custom("stop_order cannot be null"))?;
          if nested.legacy_price.is_some() {
            return Err(D::Error::custom(
              "stop order cannot use price inside stop_order",
            ));
          }
          nested
        }
        None => StopOrderInput {
          amount: input
            .amount
            .flatten()
            .ok_or_else(|| D::Error::missing_field("amount"))?,
          stop_price: input
            .stop_price
            .flatten()
            .ok_or_else(|| D::Error::missing_field("stop_price"))?,
          limit_price: input.price.flatten(),
          trigger_price_type: input.trigger_price_type.flatten(),
          client_order_id: input.client_order_id.flatten(),
          legacy_price: None,
        },
      };
      Ok(Self {
        symbol: input.symbol,
        side: input.side,
        amount: stop.amount,
        stop_price: stop.stop_price,
        price: stop.limit_price,
        trigger_price_type: stop.trigger_price_type,
        reduce_only: input.reduce_only,
        client_order_id: stop.client_order_id,
        builder_code: input.builder_code,
        fee_rate: input.fee_rate,
      })
    }
  }
};

/// Request payload for `POST /api/v1/positions/tpsl` (`type: "set_position_tpsl"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PositionTpSl {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Optional position side (`"bid"` or `"ask"`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  side: Option<OrderSide>,
  /// Optional take-profit trigger configuration.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  take_profit: Option<OrderTpSl>,
  /// Optional stop-loss trigger configuration.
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

/// Request payload for `POST /api/v1/orders/edit` (`type: "edit_order"`).
///
/// Provide either `order_id` or `client_order_id`. Editing cancels the existing order and creates
/// a replacement order with `TIF = ALO` (Post Only) and a new system `order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct EditOrder {
  /// Market symbol.
  symbol: Symbol,
  /// Replacement limit price.
  price: Decimal,
  /// Replacement order quantity.
  amount: Decimal,
  /// Target system order ID (required when `client_order_id` is omitted).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Target client order ID (required when `order_id` is omitted).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
}

/// Request payload for `POST /api/v1/orders/cancel` (`type: "cancel_order"`).
///
/// Provide either `order_id` or `client_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelOrder {
  /// Market symbol.
  symbol: Symbol,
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

/// Request payload for `POST /api/v1/orders/stop/cancel` (`type: "cancel_stop_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelStopOrder {
  /// Market symbol.
  symbol: Symbol,
  /// System stop order ID to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Client stop order ID to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
}

/// Request payload for `POST /api/v1/orders/cancel_all` (`type: "cancel_all_orders"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelAllOrders {
  /// Cancel open orders across every market when `true` (`symbol` must be set when `false`).
  all_symbols: bool,
  /// Keep reduce-only orders open when `true`.
  exclude_reduce_only: bool,
  /// Target market symbol when `all_symbols == false`.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  symbol: Option<Symbol>,
}

/// Individually signed action inside `POST /api/v1/orders/batch`.
///
/// REST batch requests carry **no outer operation type**; each entry is signed independently with
/// its own [`OperationType`] and executed atomically in sequence.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "data"))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
#[non_exhaustive]
pub enum BatchAction {
  /// Signed limit order creation (`"create_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "create_order"))]
  CreateLimit(Box<SignedEnvelope<CreateLimitOrder>>),
  /// Signed market order creation (`"create_market_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "create_market_order"))]
  CreateMarket(Box<SignedEnvelope<CreateMarketOrder>>),
  /// Signed order edit (`"edit_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "edit_order"))]
  Edit(Box<SignedEnvelope<EditOrder>>),
  /// Signed order cancel (`"cancel_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "cancel_order"))]
  Cancel(Box<SignedEnvelope<CancelOrder>>),
  /// Signed stop order cancel (`"cancel_stop_order"`).
  #[cfg_attr(feature = "serde", serde(rename = "cancel_stop_order"))]
  CancelStop(Box<SignedEnvelope<CancelStopOrder>>),
  /// Signed cancel-all action (`"cancel_all_orders"`).
  #[cfg_attr(feature = "serde", serde(rename = "cancel_all_orders"))]
  CancelAll(Box<SignedEnvelope<CancelAllOrders>>),
}

impl BatchAction {
  /// Returns the [`OperationType`] corresponding to this batch action.
  #[inline]
  pub const fn operation_type(&self) -> OperationType {
    match self {
      Self::CreateLimit(_) => OperationType::CreateOrder,
      Self::CreateMarket(_) => OperationType::CreateMarketOrder,
      Self::Edit(_) => OperationType::EditOrder,
      Self::Cancel(_) => OperationType::CancelOrder,
      Self::CancelStop(_) => OperationType::CancelStopOrder,
      Self::CancelAll(_) => OperationType::CancelAllOrders,
    }
  }
}

/// Request container for `POST /api/v1/orders/batch`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct BatchOrderRequest {
  /// Sequentially executed signed batch actions.
  #[view(get(const = false))]
  actions: ThinVec<BatchAction>,
}

/// Response `data` returned by order placement and edit endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderCreatedResponse {
  /// Exchange-assigned order ID.
  order_id: OrderId,
  /// Echoed client order ID when supplied.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
}

/// Response `data` returned by `POST /api/v1/orders/cancel_all`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelAllResponse {
  /// Number of open orders cancelled.
  cancelled_count: u64,
}

/// Open resting order returned by `GET /api/v1/orders`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenOrder {
  /// Exchange-assigned order ID.
  order_id: OrderId,
  /// Optional client order identifier.
  #[cfg_attr(feature = "serde", serde(default))]
  client_order_id: Option<ClientOrderId>,
  /// Optional parent strategy UUID for strategy-placed orders.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  parent_id: Option<StrategyId>,
  /// Market symbol.
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Limit price.
  price: Decimal,
  /// Original order quantity.
  initial_amount: Decimal,
  /// Cumulative filled quantity.
  filled_amount: Decimal,
  /// Cumulative cancelled quantity.
  cancelled_amount: Decimal,
  /// Optional stop trigger price.
  #[cfg_attr(feature = "serde", serde(default))]
  stop_price: Option<Decimal>,
  /// Order execution type (`"limit"`, `"stop_limit"`, etc.).
  order_type: OrderType,
  /// Optional parent order ID for attached stop / TP-SL orders.
  #[cfg_attr(feature = "serde", serde(default))]
  stop_parent_order_id: Option<OrderId>,
  /// Optional stop trigger reference price type.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price_type: Option<TriggerPriceType>,
  /// Whether this order is reduce-only.
  reduce_only: bool,
  /// Optional order expiration timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_expiry: Option<TimestampMs>,
  /// Optional market instrument category (`"perpetual"` or `"spot"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  instrument_type: Option<InstrumentType>,
  /// Creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Last-update timestamp in Unix milliseconds.
  updated_at: TimestampMs,
  /// Optional monotonic Last ID sequence number.
  #[cfg_attr(
    feature = "serde",
    serde(rename = "li", default, skip_serializing_if = "Option::is_none")
  )]
  last_id: Option<LastId>,
}

/// Summarized historical order record returned by `GET /api/v1/orders/history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderHistoryItem {
  /// Exchange-assigned order ID.
  order_id: OrderId,
  /// Optional client order identifier.
  #[cfg_attr(feature = "serde", serde(default))]
  client_order_id: Option<ClientOrderId>,
  /// Optional parent strategy UUID for strategy-placed orders.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  parent_id: Option<StrategyId>,
  /// Market symbol.
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Original submitted price.
  initial_price: Decimal,
  /// Volume-weighted average fill price (`"0"` if unfilled).
  average_filled_price: Decimal,
  /// Submitted quantity.
  amount: Decimal,
  /// Cumulative filled quantity.
  filled_amount: Decimal,
  /// Order lifecycle state (`"open"`, `"filled"`, `"cancelled"`, etc.).
  order_status: OrderStatus,
  /// Order execution type (`"limit"`, `"market"`, etc.).
  order_type: OrderType,
  /// Optional stop trigger price.
  #[cfg_attr(feature = "serde", serde(default))]
  stop_price: Option<Decimal>,
  /// Optional parent order ID for stop / TP-SL legs.
  #[cfg_attr(feature = "serde", serde(default))]
  stop_parent_order_id: Option<OrderId>,
  /// Whether this order was reduce-only.
  reduce_only: bool,
  /// Optional stop trigger reference price type.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price_type: Option<TriggerPriceType>,
  /// Optional cancellation or rejection reason string.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  reason: Option<Utf8Bytes>,
  /// Optional market instrument category (`"perpetual"` or `"spot"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  instrument_type: Option<InstrumentType>,
  /// Creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Last-update timestamp in Unix milliseconds.
  updated_at: TimestampMs,
}

/// Per-event order lifecycle record returned by `GET /api/v1/orders/history_by_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderHistoryEvent {
  /// Unique history event identifier.
  history_id: HistoryId,
  /// Exchange-assigned order ID.
  order_id: OrderId,
  /// Optional client order identifier.
  #[cfg_attr(feature = "serde", serde(default))]
  client_order_id: Option<ClientOrderId>,
  /// Optional parent strategy UUID for strategy-placed orders.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  parent_id: Option<StrategyId>,
  /// Market symbol.
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Execution or limit price associated with this event.
  price: Decimal,
  /// Original order quantity.
  initial_amount: Decimal,
  /// Cumulative filled quantity as of this event.
  filled_amount: Decimal,
  /// Cumulative cancelled quantity as of this event.
  cancelled_amount: Decimal,
  /// Order lifecycle event category (`"make"`, `"cancel"`, `"fulfill_market"`, etc.).
  event_type: OrderEvent,
  /// Order execution type (`"limit"`, `"market"`, etc.).
  order_type: OrderType,
  /// Resulting order status (`"open"`, `"filled"`, `"cancelled"`, etc.).
  order_status: OrderStatus,
  /// Optional stop trigger price.
  #[cfg_attr(feature = "serde", serde(default))]
  stop_price: Option<Decimal>,
  /// Optional parent order ID for stop / TP-SL legs.
  #[cfg_attr(feature = "serde", serde(default))]
  stop_parent_order_id: Option<OrderId>,
  /// Whether this order is reduce-only.
  reduce_only: bool,
  /// Optional stop trigger reference price type.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price_type: Option<TriggerPriceType>,
  /// Optional market instrument category (`"perpetual"` or `"spot"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  instrument_type: Option<InstrumentType>,
  /// Event timestamp in Unix milliseconds.
  created_at: TimestampMs,
}

/// Private trade fill record returned by `GET /api/v1/trades/history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct AccountTrade {
  /// Unique trade history identifier.
  history_id: HistoryId,
  /// Associated exchange order ID.
  order_id: OrderId,
  /// Optional client order identifier.
  #[cfg_attr(feature = "serde", serde(default))]
  client_order_id: Option<ClientOrderId>,
  /// Optional parent strategy UUID for strategy-placed fills.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  parent_id: Option<StrategyId>,
  /// Market symbol.
  symbol: Symbol,
  /// Filled base quantity.
  amount: Decimal,
  /// Fill execution price.
  price: Decimal,
  /// Position average entry price at the time of fill.
  entry_price: Decimal,
  /// Trading fee charged on this fill.
  fee: Decimal,
  /// Optional native spot fee paid on spot-buy fills.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  spot_fee: Option<Decimal>,
  /// Realized PnL from this fill.
  pnl: Decimal,
  /// Maker or taker role (`"fulfill_maker"` or `"fulfill_taker"`).
  event_type: TradeEventType,
  /// Four-way directional side (`open_long`, `close_short`, etc.).
  side: TradeSide,
  /// Execution timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Execution cause (`"normal"`, `"liquidation"`, etc.).
  cause: TradeCause,
}

/// Strategy-specific parameter block inside [`CreateOrderStrategy`] and [`OrderStrategy`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  default,
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderStrategyParams {
  /// Optional target trading symbol.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  symbol: Option<Symbol>,
  /// Optional order direction (`"bid"` or `"ask"`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  side: Option<OrderSide>,
  /// Optional total order quantity.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  amount: Option<Decimal>,
  /// Optional limit price.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price: Option<Decimal>,
  /// Optional trigger reference symbol (for cross-symbol conditional strategies).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_symbol: Option<Symbol>,
  /// Optional trigger price source (`"mark"`, `"mark_price"`, `"last_trade_price"`, `"mid_price"`, `"oracle"`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price_type: Option<TriggerPriceType>,
  /// Optional trigger crossing direction (`"above"` or `"below"`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_direction: Option<TriggerDirection>,
  /// Optional trigger price threshold.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  trigger_price: Option<Decimal>,
  /// Optional trailing callback percentage (for `trailing_stop` strategies).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  callback_percent: Option<Decimal>,
  /// Optional chase tick offset from best bid/ask (for `chase` strategies).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  offset_ticks: Option<i64>,
  /// Optional maximum slippage percentage.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  slippage_percent: Option<Decimal>,
  /// Optional reduce-only constraint.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  reduce_only: Option<bool>,
}

/// Request payload for `POST /api/v1/order_strategies/create` (`type: "create_order_strategy"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateOrderStrategy {
  /// Server-side strategy type (`chase`, `conditional`, `oco`, `trailing_stop`, `swarm`, etc.).
  strategy_type: StrategyType,
  /// Strategy configuration parameters.
  params: OrderStrategyParams,
  /// Optional scheduled activation time in Unix milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  scheduled_start_at: Option<TimestampMs>,
  /// Optional scheduled expiration time in Unix milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  scheduled_end_at: Option<TimestampMs>,
  /// Optional Builder Program code.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  builder_code: Option<BuilderCode>,
  /// Optional per-strategy builder fee rate override.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  fee_rate: Option<Decimal>,
}

/// Request payload for `POST /api/v1/order_strategies/edit` (`type: "edit_order_strategy"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct EditOrderStrategy {
  /// Target strategy identifier.
  strategy_id: StrategyId,
  /// Updated strategy parameters.
  params: OrderStrategyParams,
  /// Optional updated scheduled end timestamp in Unix milliseconds.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  scheduled_end_at: Option<TimestampMs>,
}

/// Request payload for `POST /api/v1/order_strategies/cancel` (`type: "cancel_order_strategy"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelOrderStrategy {
  /// Target strategy identifier to cancel.
  strategy_id: StrategyId,
}

/// Opaque JSON object placeholder for strategy-type-specific `params` and `state` objects inside
/// [`OrderStrategyDefinition`] and [`OrderStrategy`].
///
/// Validates that the wire value is a JSON object while tolerating strategy-specific keys under
/// `strict-serde` without requiring `serde_json::Value` in `no_std + alloc` builds.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct StrategyOpaqueObject;

#[cfg(feature = "serde")]
const _: () = {
  use core::fmt;

  use serde::{
    Deserializer, Serializer,
    de::{IgnoredAny, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for StrategyOpaqueObject {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let map = serializer.serialize_map(Some(0))?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for StrategyOpaqueObject {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct ObjectVisitor;

      impl<'de> Visitor<'de> for ObjectVisitor {
        type Value = StrategyOpaqueObject;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a JSON object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
          Ok(StrategyOpaqueObject)
        }
      }

      deserializer.deserialize_map(ObjectVisitor)
    }
  }
};

/// Strategy definition (`strategy_type` and strategy-specific `params`) returned inside
/// [`OrderStrategy::definition`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderStrategyDefinition {
  /// Strategy type discriminator.
  strategy_type: StrategyType,
  /// Strategy-type-specific parameter object.
  #[cfg_attr(feature = "serde", serde(default))]
  params: StrategyOpaqueObject,
}

/// Child order metadata tracked inside [`OrderStrategy::owned_orders`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderStrategyOwnedOrder {
  /// Exchange-assigned order ID.
  order_id: OrderId,
  /// Previous order ID replaced by this order (for example, during chase repricing).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  prev_order_id: Option<OrderId>,
  /// Whether this child order is currently open.
  is_open: bool,
  /// Optional client order identifier.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Optional client order identifier of an attached take-profit leg.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  take_profit_client_order_id: Option<ClientOrderId>,
  /// Optional client order identifier of an attached stop-loss leg.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  stop_loss_client_order_id: Option<ClientOrderId>,
}

/// Server-side order strategy read model returned by `GET /api/v1/order_strategies` and
/// `GET /api/v1/order_strategies/{strategy_id}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderStrategy {
  /// Server-assigned strategy UUID (also attached as `parent_id` on child orders).
  strategy_id: StrategyId,
  /// Definition revision counter, incremented on each edit.
  revision: u64,
  /// Owning account address.
  #[view(get(const = false))]
  account: Utf8Bytes,
  /// Strategy type (`auto_chase`, `conditional`, `oco`, `trailing_stop`, `swarm`, `twap`, ...).
  strategy_type: StrategyType,
  /// Strategy definition (`strategy_type` and strategy-specific `params`).
  definition: OrderStrategyDefinition,
  /// Current lifecycle state (`pending`, `open`, `paused`, `completed`, `cancelled`, `expired`, `failed`).
  lifecycle: StrategyStatus,
  /// Sub-phase while `lifecycle == open` (`armed` or `running`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  phase: Option<StrategyStatus>,
  /// Optional terminal reason when finished (`user_cancel`, `boundary_cancel`, etc.).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  terminal_reason: Option<Utf8Bytes>,
  /// Strategy-type-specific execution progress object.
  #[cfg_attr(feature = "serde", serde(default))]
  state: StrategyOpaqueObject,
  /// Last trade history ID processed by the strategy.
  #[cfg_attr(feature = "serde", serde(default))]
  applied_trade_history_id: u64,
  /// Last order history ID processed by the strategy.
  #[cfg_attr(feature = "serde", serde(default))]
  applied_order_history_id: u64,
  /// Optional expiry timestamp in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  expires_at_ms: Option<TimestampMs>,
  /// Optional scheduled start time in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  scheduled_start_at_ms: Option<TimestampMs>,
  /// Optional scheduled end time in Unix milliseconds.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  scheduled_end_at_ms: Option<TimestampMs>,
  /// Strategy creation timestamp in Unix milliseconds.
  created_at_ms: TimestampMs,
  /// Strategy last-update timestamp in Unix milliseconds.
  updated_at_ms: TimestampMs,
  /// Child orders placed by this strategy.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  owned_orders: ThinVec<OrderStrategyOwnedOrder>,
}

/// Paginated wrapper returned by `GET /api/v1/order_strategies`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderStrategiesPage {
  /// Matching order strategies in this page.
  #[view(get(const = false))]
  strategies: ThinVec<OrderStrategy>,
  /// Total number of matching strategies.
  total: u64,
  /// Page limit applied by the server.
  limit: u32,
  /// Offset applied by the server.
  offset: u32,
  /// Whether more strategies exist past this page.
  has_more: bool,
}

/// Timeline event entry returned by `GET /api/v1/order_strategies/{strategy_id}/timeline`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OrderStrategyTimelineEvent {
  /// Entry discriminator (`"lifecycle"`, `"order"`, or `"trade"`).
  #[view(get(const = false))]
  kind: Utf8Bytes,
  /// Strategy lifecycle state (present when `kind == "lifecycle"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  lifecycle: Option<StrategyStatus>,
  /// Optional terminal reason (present when `kind == "lifecycle"`).
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  terminal_reason: Option<Utf8Bytes>,
  /// Child order ID (present when `kind` is `"order"` or `"trade"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<OrderId>,
  /// Child order status (present when `kind == "order"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_status: Option<OrderStatus>,
  /// Child order type (present when `kind == "order"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_type: Option<OrderType>,
  /// Order or trade execution price (present when `kind` is `"order"` or `"trade"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price: Option<Decimal>,
  /// Order or trade quantity (present when `kind` is `"order"` or `"trade"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  amount: Option<Decimal>,
  /// Event timestamp formatted as ISO 8601 (for example, `"2026-10-20T08:00:00Z"`).
  #[view(get(const = false))]
  created_at: Utf8Bytes,
}

/// Request payload for `POST /api/v1/orders/twap/create` (`type: "create_twap_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreateTwapOrder {
  /// Market symbol.
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Total target quantity across all TWAP clips.
  amount: Decimal,
  /// Maximum per-clip slippage percentage.
  slippage_percent: Decimal,
  /// Total TWAP execution duration in seconds.
  duration_in_seconds: u64,
  /// Restrict clips to reducing an existing position.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  reduce_only: bool,
  /// Randomize clip timing and sizing when `true`.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  randomize: bool,
  /// Optional hard price limit beyond which clips are skipped.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  price_limit: Option<Decimal>,
  /// Optional client order identifier (UUID).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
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

/// Request payload for `POST /api/v1/orders/twap/cancel` (`type: "cancel_twap_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CancelTwapOrder {
  /// Market symbol.
  symbol: Symbol,
  /// TWAP order identifier to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  twap_order_id: Option<TwapId>,
  /// Alternative client order identifier to cancel.
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
}

/// Active TWAP order returned by `GET /api/v1/orders/twap`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct OpenTwapOrder {
  /// Exchange-assigned TWAP order ID.
  order_id: TwapId,
  /// Optional client order identifier (UUID).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  client_order_id: Option<ClientOrderId>,
  /// Market symbol.
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Total target quantity across all sub-orders.
  initial_amount: Decimal,
  /// Cumulative filled quantity so far.
  filled_amount: Decimal,
  /// Whether sub-orders are reduce-only.
  reduce_only: bool,
  /// Maximum slippage per sub-order, in percent.
  slippage_percent: Decimal,
  /// Planned amount of each sub-order set at creation.
  planned_sub_order_amount: Decimal,
  /// Total number of planned sub-orders.
  planned_sub_order_count: u32,
  /// Number of planned sub-orders already processed.
  past_sub_order_count: u32,
  /// Total notional value (`price * amount`) filled across sub-orders.
  total_filled_value: Decimal,
  /// Expiration timestamp in Unix milliseconds.
  expiration: TimestampMs,
  /// Creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Last-update timestamp in Unix milliseconds.
  updated_at: TimestampMs,
}

/// Identity object nested inside TWAP record responses (`identity: { kind, ... }`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TwapRecordIdentity {
  /// Identity kind (`"order"` or `"strategy"`).
  #[view(get(const = false))]
  kind: Utf8Bytes,
  /// Exchange-assigned TWAP order ID (present when `kind == "order"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  order_id: Option<TwapId>,
  /// Order strategy UUID (present when `kind == "strategy"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  strategy_id: Option<StrategyId>,
  /// Strategy revision number (present when `kind == "strategy"`).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  revision: Option<u64>,
}

/// TWAP order record returned by `GET /api/v1/twaps/history` and TWAP creation endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TwapOrder {
  /// Nested identity object on unified TWAP record endpoints.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  identity: Option<TwapRecordIdentity>,
  /// Direct TWAP order ID on legacy `/orders/twap` endpoints.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  twap_order_id: Option<TwapId>,
  /// Market symbol.
  symbol: Symbol,
  /// Order side (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Total target quantity.
  initial_amount: Decimal,
  /// Cumulative filled quantity.
  filled_amount: Decimal,
  /// Volume-weighted average fill price across executed clips.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  average_fill_price: Option<Decimal>,
  /// Whether clips are reduce-only.
  reduce_only: bool,
  /// Configured duration in seconds.
  duration_seconds: u64,
  /// Whether clip schedule/size is randomized.
  #[cfg_attr(feature = "serde", serde(default))]
  randomize: bool,
  /// Optional maximum per-clip slippage percentage (`None` on strategy-backed TWAPs).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  slippage_percent: Option<Decimal>,
  /// Optional hard price limit.
  #[cfg_attr(feature = "serde", serde(default))]
  price_limit: Option<Decimal>,
  /// Total planned clip count.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  number_of_clips: Option<u32>,
  /// Number of clips already placed.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  placed_clip_count: Option<u32>,
  /// Lifecycle status (`"active"`, `"completed"`, `"cancelled"`, `"expired"`, `"failed"`).
  status: TwapStatus,
  /// Optional terminal explanation when stopped early.
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  terminal_reason: Option<Utf8Bytes>,
  /// Creation timestamp in Unix milliseconds.
  created_at_ms: TimestampMs,
  /// Last-update timestamp in Unix milliseconds.
  updated_at_ms: TimestampMs,
  /// Supported action capability labels advertised for this TWAP record.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  capabilities: ThinVec<Utf8Bytes>,
}

/// Paginated wrapper returned inside `data` by `GET /api/v1/twaps/history`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct TwapRecordsPage {
  /// TWAP records in this page.
  #[view(get(const = false))]
  records: ThinVec<TwapOrder>,
  /// Cursor for the next page, if any.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next_cursor: Option<Cursor>,
  /// Whether additional pages exist.
  #[cfg_attr(feature = "serde", serde(default))]
  has_more: bool,
}

/// Request payload for `POST /api/v1/print/create` (`type: "create_print_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct CreatePrintOrder {
  /// Market symbol.
  symbol: Symbol,
  /// Print direction (`"bid"` for Print Long, `"ask"` for Print Short).
  side: OrderSide,
  /// Collateral deposit amount allocated to the Print order.
  amount: Decimal,
  /// Target execution price.
  target_price: Decimal,
  /// Leverage multiplier.
  leverage: u32,
  /// Cycle duration in seconds (for example, `86_400` for 24 h).
  cycle_duration_seconds: u64,
  /// Automatically roll over across cycles until target price is hit.
  #[view(default(value = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  auto_rollover: bool,
  /// Optional Builder Program code (routes builder share of premiums).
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

/// Structured Print order read model returned by Print endpoints.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct PrintOrder {
  /// Exchange-assigned Print order ID.
  order_id: OrderId,
  /// Market symbol.
  symbol: Symbol,
  /// Print direction (`"bid"` or `"ask"`).
  side: OrderSide,
  /// Collateral amount committed.
  amount: Decimal,
  /// Target strike / fill price.
  target_price: Decimal,
  /// Leverage multiplier.
  leverage: u32,
  /// Cumulative yield / premium earned.
  premium_earned: Decimal,
  /// Current status string.
  #[view(get(const = false))]
  status: Utf8Bytes,
  /// Creation timestamp in Unix milliseconds.
  created_at: TimestampMs,
  /// Last-update timestamp in Unix milliseconds.
  updated_at: TimestampMs,
}
