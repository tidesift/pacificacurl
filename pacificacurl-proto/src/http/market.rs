//! Public market data, orderbook, trades, candlesticks, funding history, fee tiers, money market,
//! and spot bridge REST operations (`GET /api/v1/*`, strictly bodyless for CloudFront).

use std::format;

use pacificacurl_types::{
  ApiResponse, CandleInterval, Cursor, DeciCredits, Symbol, ThinVec, TimestampMs, Utf8Bytes,
  rest::market::{
    BridgeInfo, Candle, FeeLevel, FundingHistoryItem, LoanPoolState, MarkCandle, MarketInfo,
    MarketPrice, OrderBook, PublicTrade, SpotAsset,
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::operation::{
    AuthRequirement, EncodedRequest, HttpOperation, decode_pacifica_envelope,
    decode_pacifica_response,
  },
};

pub(crate) fn encode_bodyless_get(
  path_and_query: Utf8Bytes,
  credit_cost: DeciCredits,
) -> EncodedRequest {
  EncodedRequest::new(
    HttpMethod::Get,
    path_and_query,
    EncodedBody::Empty,
    AuthRequirement::Public,
    credit_cost,
    true,
  )
}

/// Fetches all perpetual and spot market specifications (`GET /info`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetMarketInfo;

impl HttpOperation for GetMarketInfo {
  type Response = ThinVec<MarketInfo>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_bodyless_get(
      Utf8Bytes::from_static("/info"),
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

/// Fetches real-time mark, mid, oracle, funding, and 24 h volume across all markets
/// (`GET /info/prices`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetPrices;

impl HttpOperation for GetPrices {
  type Response = ThinVec<MarketPrice>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_bodyless_get(
      Utf8Bytes::from_static("/info/prices"),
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

/// Fetches an aggregated L2 orderbook snapshot (`GET /book?symbol=...[&agg_level=...]`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetOrderBook {
  /// Case-sensitive market symbol (for example, `BTC`).
  symbol: Symbol,
  /// Optional price aggregation level (`1`, `10`, `100`, `1000`, `10000`).
  #[view(option, default(value = None))]
  agg_level: Option<u32>,
}

impl HttpOperation for GetOrderBook {
  type Response = OrderBook;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.symbol.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "orderbook symbol must not be empty",
      )));
    }
    if self.agg_level == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "orderbook agg_level must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_str("symbol", self.symbol.as_str());
    if let Some(level) = self.agg_level {
      query.push_u64("agg_level", u64::from(level));
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/book")),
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

/// Fetches recent public trades (`GET /trades?symbol=...`), preserving the top-level
/// `last_order_id` sequence watermark on [`ApiResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetPublicTrades {
  /// Case-sensitive market symbol.
  symbol: Symbol,
}

impl HttpOperation for GetPublicTrades {
  type Response = ApiResponse<ThinVec<PublicTrade>>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.symbol.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "trades symbol must not be empty",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_str("symbol", self.symbol.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/trades")),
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

/// Fetches historical trade-price OHLCV candlesticks (`GET /kline`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetKlines {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Candlestick interval (`1m`, `5m`, `1h`, `1d`, etc.).
  interval: CandleInterval,
  /// Inclusive start timestamp in Unix milliseconds.
  start_time: TimestampMs,
  /// Optional inclusive end timestamp in Unix milliseconds.
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
}

impl HttpOperation for GetKlines {
  type Response = ThinVec<Candle>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.symbol.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "kline symbol must not be empty",
      )));
    }
    if let Some(end) = self.end_time
      && self.start_time > end
    {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "kline start_time must be <= end_time",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_str("symbol", self.symbol.as_str());
    query.push_str("interval", self.interval.as_str());
    query.push_i64("start_time", self.start_time.as_millis());
    if let Some(end) = self.end_time {
      query.push_i64("end_time", end.as_millis());
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/kline")),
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

/// Fetches historical mark-price OHLC candlesticks (`GET /kline/mark`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetMarkKlines {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Candlestick interval.
  interval: CandleInterval,
  /// Inclusive start timestamp in Unix milliseconds.
  start_time: TimestampMs,
  /// Optional inclusive end timestamp in Unix milliseconds.
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
}

impl HttpOperation for GetMarkKlines {
  type Response = ThinVec<MarkCandle>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.symbol.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "mark kline symbol must not be empty",
      )));
    }
    if let Some(end) = self.end_time
      && self.start_time > end
    {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "mark kline start_time must be <= end_time",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_str("symbol", self.symbol.as_str());
    query.push_str("interval", self.interval.as_str());
    query.push_i64("start_time", self.start_time.as_millis());
    if let Some(end) = self.end_time {
      query.push_i64("end_time", end.as_millis());
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/kline/mark")),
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

/// Fetches paginated historical hourly funding rates (`GET /funding_rate/history`), preserving
/// `next_cursor` and `has_more` on [`ApiResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetFundingRateHistory {
  /// Case-sensitive market symbol.
  symbol: Symbol,
  /// Optional pagination cursor from the previous response's `next_cursor`.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional maximum number of rows per page.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetFundingRateHistory {
  type Response = ApiResponse<ThinVec<FundingHistoryItem>>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.symbol.as_str().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "funding history symbol must not be empty",
      )));
    }
    if self.limit == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "funding history limit must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_str("symbol", self.symbol.as_str());
    if let Some(ref cursor) = self.cursor {
      query.push_str("cursor", cursor.as_str());
    }
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/funding_rate/history")),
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

/// Fetches 30-day rolling volume maker/taker fee tiers (`GET /info/fees`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetFeeLevels;

impl HttpOperation for GetFeeLevels {
  type Response = ThinVec<FeeLevel>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_bodyless_get(
      Utf8Bytes::from_static("/info/fees"),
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

/// Fetches unified-margin money-market pool utilization and borrow/lend rates (`GET /loan_pool`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetLoanPool;

impl HttpOperation for GetLoanPool {
  type Response = LoanPoolState;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_bodyless_get(
      Utf8Bytes::from_static("/loan_pool"),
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

/// Fetches spot collateral eligibility and haircut parameters (`GET /spot_assets`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetSpotAssets;

impl HttpOperation for GetSpotAssets {
  type Response = ThinVec<SpotAsset>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_bodyless_get(
      Utf8Bytes::from_static("/spot_assets"),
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

/// Fetches on-chain Solana bridge deposit/withdrawal parameters across all assets
/// (`GET /spot_assets/bridge/info`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetSpotBridgeInfo;

impl HttpOperation for GetSpotBridgeInfo {
  type Response = ThinVec<BridgeInfo>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_bodyless_get(
      Utf8Bytes::from_static("/spot_assets/bridge/info"),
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

/// Fetches on-chain Solana bridge parameters for a single asset
/// (`GET /spot_assets/bridge/parameters/{symbol}`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetSpotBridgeParameters {
  /// Case-sensitive asset symbol (for example, `USDC` or `SOL`).
  symbol: Symbol,
}

impl HttpOperation for GetSpotBridgeParameters {
  type Response = BridgeInfo;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let sym = self.symbol.as_str();
    if sym.is_empty()
      || sym
        .bytes()
        .any(|b| matches!(b, b'/' | b'?' | b'#' | b'\\') || b.is_ascii_whitespace())
    {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "bridge parameters symbol must be a non-empty path segment",
      )));
    }
    Ok(encode_bodyless_get(
      utf8_from_string(format!("/spot_assets/bridge/parameters/{sym}")),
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
