//! Transport-blind Pacifica order, batch, strategy, TWAP, Print, and order-history REST
//! operations (`/api/v1/orders/*`, `/api/v1/order_strategies/*`, `/api/v1/print/*`).

use std::format;

use pacificacurl_types::{
  ApiError, ApiResponse, Cursor, DeciCredits, InvalidUuidError, OrderId, SolanaPubkey, StrategyId,
  StrategyType, Symbol, ThinVec, TimestampMs, Utf8Bytes,
  rest::trading::{
    AccountTrade, BatchOrderRequest, CancelAllOrders, CancelAllResponse, CancelOrder,
    CancelOrderStrategy, CancelStopOrder, CancelTwapOrder, CreateLimitOrder, CreateMarketOrder,
    CreateOrderStrategy, CreatePrintOrder, CreateStopOrder, CreateTwapOrder, EditOrder,
    EditOrderStrategy, OpenOrder, OpenTwapOrder, OrderCreatedResponse, OrderHistoryEvent,
    OrderHistoryItem, OrderStrategiesPage, OrderStrategy, OrderStrategyTimelineEvent, PositionTpSl,
    PrintOrder, SignedEnvelope, TwapOrder, TwapRecordsPage,
  },
};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use tidecurl_utils::{
  EncodedBody, HttpMethod, JsonCodec, QueryBuilder,
  http::{is_success_status, trim_ascii_whitespace},
  utf8_from_string,
};
use vitrina::View;

use crate::{
  auth::{encode_batch_orders_body, encode_signed_envelope_body},
  error::{ApiErrorResponse, DecodeError, EncodeError},
  http::{
    market::encode_bodyless_get,
    operation::{
      AuthRequirement, EncodedRequest, HttpOperation, decode_pacifica_envelope,
      decode_pacifica_response, decode_pacifica_void,
    },
  },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BareOrderCreated {
  #[serde(rename = "order_id")]
  _order_id: OrderId,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BareCancelAll {
  #[serde(rename = "cancelled_count")]
  _cancelled_count: u64,
}

fn decode_documented_ack<C: JsonCodec, T: DeserializeOwned, B: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<T, DecodeError> {
  match decode_pacifica_response(status, body, codec) {
    Err(err @ DecodeError::Json(_)) if is_success_status(status) => {
      if trim_ascii_whitespace(body).first() == Some(&b'{') && codec.decode_slice::<B>(body).is_ok()
      {
        codec.decode_slice(body).map_err(DecodeError::from)
      } else {
        Err(err)
      }
    }
    result => result,
  }
}

fn required_nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
  deserializer: D,
) -> Result<Option<T>, D::Error> {
  Option::<T>::deserialize(deserializer)
}

#[derive(Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
enum BatchResult {
  Object {
    success: bool,
    #[serde(rename = "order_id", deserialize_with = "required_nullable")]
    _order_id: Option<OrderId>,
    #[serde(deserialize_with = "required_nullable")]
    error: Option<Utf8Bytes>,
  },
}

#[derive(Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
enum BatchResults {
  Object { results: ThinVec<BatchResult> },
}

fn batch_response_error(status: u16, message: std::string::String) -> DecodeError {
  DecodeError::from(ApiErrorResponse::new(
    status,
    ApiError::new(utf8_from_string(message)),
  ))
}

pub(crate) fn encode_signed_post<T: Serialize, C: JsonCodec>(
  path: &'static str,
  envelope: &SignedEnvelope<T>,
  credit_cost: DeciCredits,
  codec: &C,
) -> Result<EncodedRequest, EncodeError> {
  let bytes = encode_signed_envelope_body(envelope, codec)?;
  Ok(EncodedRequest::new(
    HttpMethod::Post,
    Utf8Bytes::from_static(path),
    EncodedBody::Json(bytes),
    AuthRequirement::SignedEd25519,
    credit_cost,
    false,
  ))
}

/// Places a signed limit order (`POST /orders/create`, `type: "create_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateLimitOrder {
  /// Signed limit order envelope.
  envelope: SignedEnvelope<CreateLimitOrder>,
}

impl HttpOperation for PostCreateLimitOrder {
  type Response = OrderCreatedResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if data.symbol().as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "limit order symbol must not be empty",
      )));
    }
    if !data.price().is_positive() || !data.amount().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "limit order price and amount must be strictly positive",
      )));
    }
    encode_signed_post(
      "/orders/create",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_documented_ack::<_, _, BareOrderCreated>(status, body, codec)
  }
}

/// Places a signed market order (`POST /orders/create_market`, `type: "create_market_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateMarketOrder {
  /// Signed market order envelope.
  envelope: SignedEnvelope<CreateMarketOrder>,
}

impl HttpOperation for PostCreateMarketOrder {
  type Response = OrderCreatedResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if data.symbol().as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "market order symbol must not be empty",
      )));
    }
    if !data.amount().is_positive() || data.slippage_percent().is_negative() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "market order requires positive amount and non-negative slippage_percent",
      )));
    }
    encode_signed_post(
      "/orders/create_market",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_documented_ack::<_, _, BareOrderCreated>(status, body, codec)
  }
}

/// Places a signed standalone stop order (`POST /orders/stop/create`, `type: "create_stop_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateStopOrder {
  /// Signed stop order envelope.
  envelope: SignedEnvelope<CreateStopOrder>,
}

impl HttpOperation for PostCreateStopOrder {
  type Response = OrderCreatedResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if data.symbol().as_str().is_empty()
      || !data.amount().is_positive()
      || !data.stop_price().is_positive()
    {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "stop order requires non-empty symbol and positive amount/stop_price",
      )));
    }
    encode_signed_post(
      "/orders/stop/create",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_documented_ack::<_, _, BareOrderCreated>(status, body, codec)
  }
}

/// Configures position take-profit and/or stop-loss triggers (`POST /positions/tpsl`,
/// `type: "set_position_tpsl"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostPositionTpSl {
  /// Signed position TP/SL envelope.
  envelope: SignedEnvelope<PositionTpSl>,
}

impl HttpOperation for PostPositionTpSl {
  type Response = ();

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if data.symbol().as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "position tpsl symbol must not be empty",
      )));
    }
    if data.side().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "position tpsl requires a side",
      )));
    }
    if data.take_profit().is_none() && data.stop_loss().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "position tpsl requires at least one of take_profit or stop_loss",
      )));
    }
    encode_signed_post(
      "/positions/tpsl",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_void(status, body, codec)
  }
}

/// Atomically cancel-replaces an open order (`POST /orders/edit`, `type: "edit_order"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostEditOrder {
  /// Signed order edit envelope.
  envelope: SignedEnvelope<EditOrder>,
}

impl HttpOperation for PostEditOrder {
  type Response = OrderCreatedResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if data.order_id().is_some() == data.client_order_id().is_some() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "edit_order requires exactly one of order_id or client_order_id",
      )));
    }
    if !data.price().is_positive() || !data.amount().is_positive() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "edit_order price and amount must be strictly positive",
      )));
    }
    encode_signed_post(
      "/orders/edit",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_documented_ack::<_, _, BareOrderCreated>(status, body, codec)
  }
}

/// Cancels an open order (`POST /orders/cancel`, `type: "cancel_order"`, costs `0.5` credits).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCancelOrder {
  /// Signed cancel order envelope.
  envelope: SignedEnvelope<CancelOrder>,
}

impl HttpOperation for PostCancelOrder {
  type Response = ();

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if data.order_id().is_none() && data.client_order_id().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_order requires either order_id or client_order_id",
      )));
    }
    encode_signed_post(
      "/orders/cancel",
      &self.envelope,
      DeciCredits::HALF_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_void(status, body, codec)
  }
}

/// Cancels a standalone stop order (`POST /orders/stop/cancel`, `type: "cancel_stop_order"`,
/// costs `0.5` credits).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCancelStopOrder {
  /// Signed stop order cancel envelope.
  envelope: SignedEnvelope<CancelStopOrder>,
}

impl HttpOperation for PostCancelStopOrder {
  type Response = ();

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if data.order_id().is_none() && data.client_order_id().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_stop_order requires either order_id or client_order_id",
      )));
    }
    encode_signed_post(
      "/orders/stop/cancel",
      &self.envelope,
      DeciCredits::HALF_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_void(status, body, codec)
  }
}

/// Cancels all open orders globally or for one symbol (`POST /orders/cancel_all`,
/// `type: "cancel_all_orders"`, costs `0.5` credits).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCancelAllOrders {
  /// Signed cancel-all envelope.
  envelope: SignedEnvelope<CancelAllOrders>,
}

impl HttpOperation for PostCancelAllOrders {
  type Response = CancelAllResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if !data.all_symbols() && data.symbol().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_all_orders requires symbol when all_symbols is false",
      )));
    }
    encode_signed_post(
      "/orders/cancel_all",
      &self.envelope,
      DeciCredits::HALF_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_documented_ack::<_, _, BareCancelAll>(status, body, codec)
  }
}

/// Submits an atomic sequential batch of individually signed order actions (`POST /orders/batch`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostBatchOrders {
  /// Batch request containing individually signed actions.
  request: BatchOrderRequest,
}

impl HttpOperation for PostBatchOrders {
  type Response = ();

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let bytes = encode_batch_orders_body(&self.request, codec)?;
    let cost = u64::try_from(self.request.actions().len())
      .unwrap_or(1)
      .saturating_mul(DeciCredits::ONE_CREDIT.get());
    Ok(EncodedRequest::new(
      HttpMethod::Post,
      Utf8Bytes::from_static("/orders/batch"),
      EncodedBody::Json(bytes),
      AuthRequirement::SignedEd25519,
      DeciCredits::new(cost),
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    let BatchResults::Object { results } = decode_pacifica_response(status, body, codec)?;
    let expected = self.request.actions().len();
    if results.len() != expected {
      return Err(batch_response_error(
        status,
        format!(
          "batch response contained {} results for {expected} actions",
          results.len()
        ),
      ));
    }
    for (index, result) in results.iter().enumerate() {
      let BatchResult::Object { success, error, .. } = result;
      if !*success || error.is_some() {
        let reason = error
          .as_ref()
          .map(|message| message.as_str())
          .unwrap_or("unknown error");
        return Err(batch_response_error(
          status,
          format!("batch action {} of {expected} failed: {reason}", index + 1),
        ));
      }
    }
    Ok(())
  }
}

/// Creates a server-side order strategy (`POST /order_strategies/create`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateOrderStrategy {
  /// Signed strategy creation envelope.
  envelope: SignedEnvelope<CreateOrderStrategy>,
}

impl HttpOperation for PostCreateOrderStrategy {
  type Response = OrderStrategy;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_signed_post(
      "/order_strategies/create",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Edits an active server-side order strategy (`POST /order_strategies/edit`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostEditOrderStrategy {
  /// Signed strategy edit envelope.
  envelope: SignedEnvelope<EditOrderStrategy>,
}

impl HttpOperation for PostEditOrderStrategy {
  type Response = OrderStrategy;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_signed_post(
      "/order_strategies/edit",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Cancels an active server-side order strategy (`POST /order_strategies/cancel`, `0.5` credits).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCancelOrderStrategy {
  /// Signed strategy cancel envelope.
  envelope: SignedEnvelope<CancelOrderStrategy>,
}

impl HttpOperation for PostCancelOrderStrategy {
  type Response = ();

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_signed_post(
      "/order_strategies/cancel",
      &self.envelope,
      DeciCredits::HALF_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_void(status, body, codec)
  }
}

/// Creates a TWAP order (`POST /orders/twap/create`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateTwapOrder {
  /// Signed TWAP creation envelope.
  envelope: SignedEnvelope<CreateTwapOrder>,
}

impl HttpOperation for PostCreateTwapOrder {
  type Response = TwapOrder;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if !data.amount().is_positive() || data.duration_in_seconds() == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "twap order requires positive amount and non-zero duration_in_seconds",
      )));
    }
    encode_signed_post(
      "/orders/twap/create",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Cancels an active TWAP order (`POST /orders/twap/cancel`, `0.5` credits).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCancelTwapOrder {
  /// Signed TWAP cancellation envelope.
  envelope: SignedEnvelope<CancelTwapOrder>,
}

impl HttpOperation for PostCancelTwapOrder {
  type Response = ();

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if data.twap_order_id().is_none() && data.client_order_id().is_none() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "cancel_twap_order requires twap_order_id or client_order_id",
      )));
    }
    encode_signed_post(
      "/orders/twap/cancel",
      &self.envelope,
      DeciCredits::HALF_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_void(status, body, codec)
  }
}

/// Creates a structured Print order (`POST /print/create`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreatePrintOrder {
  /// Signed Print order creation envelope.
  envelope: SignedEnvelope<CreatePrintOrder>,
}

impl HttpOperation for PostCreatePrintOrder {
  type Response = PrintOrder;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    let data = self.envelope.data();
    if !data.amount().is_positive()
      || !data.target_price().is_positive()
      || data.cycle_duration_seconds() == 0
    {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "print order requires positive amount, target_price, and cycle_duration_seconds",
      )));
    }
    encode_signed_post(
      "/print/create",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Fetches open resting orders for `account` (`GET /orders?account=...`), preserving
/// `last_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOpenOrders {
  /// Target account Solana public key.
  account: SolanaPubkey,
}

impl HttpOperation for GetOpenOrders {
  type Response = ApiResponse<ThinVec<OpenOrder>>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/orders")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_envelope(status, body, codec)
  }
}

/// Fetches paginated historical orders for `account` (`GET /orders/history`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetOrderHistory {
  /// Target account Solana public key.
  account: SolanaPubkey,
  /// Optional market symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetOrderHistory {
  type Response = ApiResponse<ThinVec<OrderHistoryItem>>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    if let Some(ref sym) = self.symbol {
      query.push_str("symbol", sym.as_str());
    }
    if let Some(ref cur) = self.cursor {
      query.push_str("cursor", cur.as_str());
    }
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/orders/history")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_envelope(status, body, codec)
  }
}

/// Fetches per-event order history records for a specific `order_id`
/// (`GET /orders/history_by_id`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrderHistoryById {
  /// Exchange order identifier.
  order_id: OrderId,
}

impl HttpOperation for GetOrderHistoryById {
  type Response = ThinVec<OrderHistoryEvent>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_u64("order_id", self.order_id.get());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/orders/history_by_id")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Fetches private trade fill history (`GET /trades/history`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetAccountTrades {
  /// Target account Solana public key.
  account: SolanaPubkey,
  /// Optional market symbol filter.
  #[view(option, default(value = None))]
  symbol: Option<Symbol>,
  /// Optional lower timestamp bound in Unix milliseconds.
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional upper timestamp bound in Unix milliseconds.
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetAccountTrades {
  type Response = ApiResponse<ThinVec<AccountTrade>>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    if let Some(ref sym) = self.symbol {
      query.push_str("symbol", sym.as_str());
    }
    if let Some(start) = self.start_time {
      query.push_i64("start_time", start.as_millis());
    }
    if let Some(end) = self.end_time {
      query.push_i64("end_time", end.as_millis());
    }
    if let Some(ref cur) = self.cursor {
      query.push_str("cursor", cur.as_str());
    }
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/trades/history")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_envelope(status, body, codec)
  }
}

/// Fetches active server-side order strategies (`GET /order_strategies`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetOpenOrderStrategies {
  /// Target account Solana public key.
  account: SolanaPubkey,
  /// Optional strategy type filter (`type` query parameter).
  #[view(option, default(value = None))]
  strategy_type: Option<StrategyType>,
  /// Optional page size limit (`1..=500`).
  #[view(option, default(value = None))]
  limit: Option<u32>,
  /// Optional offset for pagination.
  #[view(option, default(value = None))]
  offset: Option<u32>,
}

impl HttpOperation for GetOpenOrderStrategies {
  type Response = OrderStrategiesPage;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.limit == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "order strategies limit must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    if let Some(ref st) = self.strategy_type {
      query.push_str("type", st.as_str());
    }
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    if let Some(offset) = self.offset {
      query.push_u64("offset", u64::from(offset));
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/order_strategies")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Fetches a single order strategy by UUID (`GET /order_strategies/{strategy_id}?account=...`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrderStrategyById {
  /// Server-assigned strategy UUID.
  strategy_id: StrategyId,
  /// Account address that owns the strategy.
  account: SolanaPubkey,
}

impl HttpOperation for GetOrderStrategyById {
  type Response = OrderStrategy;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.strategy_id.is_valid_uuid() {
      return Err(EncodeError::InvalidUuid(InvalidUuidError::new()));
    }
    let path = format!("/order_strategies/{}", self.strategy_id.as_str());
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish(&path)),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Fetches execution timeline events for an order strategy
/// (`GET /order_strategies/{strategy_id}/timeline?account=...`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOrderStrategyTimeline {
  /// Server-assigned strategy UUID.
  strategy_id: StrategyId,
  /// Account address that owns the strategy.
  account: SolanaPubkey,
}

impl HttpOperation for GetOrderStrategyTimeline {
  type Response = ThinVec<OrderStrategyTimelineEvent>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if !self.strategy_id.is_valid_uuid() {
      return Err(EncodeError::InvalidUuid(InvalidUuidError::new()));
    }
    let path = format!("/order_strategies/{}/timeline", self.strategy_id.as_str());
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish(&path)),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Fetches active TWAP orders (`GET /orders/twap`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetOpenTwapOrders {
  /// Target account Solana public key.
  account: SolanaPubkey,
}

impl HttpOperation for GetOpenTwapOrders {
  type Response = ThinVec<OpenTwapOrder>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/orders/twap")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Fetches paginated unified TWAP record history (`GET /twaps/history`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetTwapRecordsHistory {
  /// Target account Solana public key.
  account: SolanaPubkey,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetTwapRecordsHistory {
  type Response = ApiResponse<TwapRecordsPage>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    if let Some(ref cur) = self.cursor {
      query.push_str("cursor", cur.as_str());
    }
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/twaps/history")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_envelope(status, body, codec)
  }
}
