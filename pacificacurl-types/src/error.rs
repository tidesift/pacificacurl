//! Error codes, uniform Pacifica REST response envelopes, validation details, and parse errors.

use core::{fmt, str::FromStr};
#[cfg(any(feature = "std", feature = "alloc"))]
use std::boxed::Box;

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::{ThinVec, Utf8Bytes};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;
use vitrina::View;

use crate::decimal::Decimal;
#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{
  enums::ErrorId,
  ids::{Cursor, LastId},
};

/// Transparent numeric Pacifica HTTP 422 business logic error code (`u16`).
///
/// **Wire quirk:** per Pacifica's Error Codes specification, codes `114..=118` are each shared by
/// two distinct backend error variants. Check [`Self::is_ambiguous`] and disambiguate using the
/// stable `ErrorId` string in `ApiResponse::error_id`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct BusinessErrorCode(u16);

impl BusinessErrorCode {
  /// Generic internal / unknown engine error (`0`).
  pub const INTERNAL: Self = Self(0);
  /// Account does not exist (`1`).
  pub const ACCOUNT_NOT_FOUND: Self = Self(1);
  /// Orderbook for symbol was not found (`2`).
  pub const BOOK_NOT_FOUND: Self = Self(2);
  /// Order price is not a valid multiple of tick size (`3`).
  pub const INVALID_TICK_LEVEL: Self = Self(3);
  /// Insufficient balance or margin (`4`).
  pub const INSUFFICIENT_BALANCE: Self = Self(4);
  /// Target order was not found (`5`).
  pub const ORDER_NOT_FOUND: Self = Self(5);
  /// Requested withdrawal exceeds available withdrawable balance (`6`).
  pub const OVER_WITHDRAWAL: Self = Self(6);
  /// Leverage outside market bounds (`7`).
  pub const INVALID_LEVERAGE: Self = Self(7);
  /// Margin mode or isolated margin cannot be updated in current position state (`8`).
  pub const CANNOT_UPDATE_MARGIN: Self = Self(8);
  /// Target position was not found (`9`).
  pub const POSITION_NOT_FOUND: Self = Self(9);
  /// Open order cap per market reached (300 for Tier 1, 1,000 for Tier 2+ and MMs) (`10`).
  pub const OPEN_ORDER_LIMIT_REACHED: Self = Self(10);
  /// Position TP/SL limit exceeded (alias on legacy code `10`).
  pub const POSITION_TPSL_LIMIT_EXCEEDED: Self = Self(10);
  /// Unknown, unapproved, or invalid builder code (`50`).
  pub const INVALID_BUILDER_CODE: Self = Self(50);
  /// Builder codes are not supported on spot markets (`108`).
  pub const BUILDER_CODE_NOT_SUPPORTED_FOR_SPOT: Self = Self(108);

  // Shared backend codes 114..=118 (disambiguate with `error_id`)
  /// Invalid spot collateral limit (`114`; shared with [`Self::LAKE_SELF_DEPOSIT_NOT_ALLOWED`]).
  pub const INVALID_COLLATERAL_LIMIT: Self = Self(114);
  /// Lake manager self-deposit not allowed (`114`; shared with [`Self::INVALID_COLLATERAL_LIMIT`]).
  pub const LAKE_SELF_DEPOSIT_NOT_ALLOWED: Self = Self(114);
  /// Spot collateral limit breaches collateral requirement (`115`; shared with
  /// [`Self::LAKE_DEPOSITOR_NOT_WHITELISTED`]).
  pub const SPOT_COLLATERAL_LIMIT_BREACHES_COLLATERAL: Self = Self(115);
  /// Lake depositor is not on the vault whitelist (`115`; shared with
  /// [`Self::SPOT_COLLATERAL_LIMIT_BREACHES_COLLATERAL`]).
  pub const LAKE_DEPOSITOR_NOT_WHITELISTED: Self = Self(115);
  /// Daily spot withdrawal limit exceeded (`116`; shared with [`Self::RFQ_SELF_QUOTE_NOT_ALLOWED`]).
  pub const DAILY_SPOT_WITHDRAW_LIMIT_EXCEEDED: Self = Self(116);
  /// RFQ self-quote is not allowed (`116`; shared with [`Self::DAILY_SPOT_WITHDRAW_LIMIT_EXCEEDED`]).
  pub const RFQ_SELF_QUOTE_NOT_ALLOWED: Self = Self(116);
  /// Exchange-wide spot withdrawal limit reached (`117`; shared with
  /// [`Self::RFQ_NOT_SUPPORTED_FOR_SPOT`]).
  pub const EXCHANGE_SPOT_WITHDRAW_LIMIT_REACHED: Self = Self(117);
  /// RFQ execution is not supported for spot markets (`117`; shared with
  /// [`Self::EXCHANGE_SPOT_WITHDRAW_LIMIT_REACHED`]).
  pub const RFQ_NOT_SUPPORTED_FOR_SPOT: Self = Self(117);
  /// Invalid spot trading limit (`118`; shared with [`Self::RFQ_MISSING_CLIENT_ORDER_ID`]).
  pub const INVALID_SPOT_LIMIT: Self = Self(118);
  /// RFQ order requires `client_order_id` (`118`; shared with [`Self::INVALID_SPOT_LIMIT`]).
  pub const RFQ_MISSING_CLIENT_ORDER_ID: Self = Self(118);

  /// Oracle price feed unavailable (`119`).
  pub const ORACLE_NOT_AVAILABLE: Self = Self(119);
  /// Vault withdrawal is not currently allowed (`120`).
  pub const VAULT_WITHDRAWAL_NOT_ALLOWED: Self = Self(120);

  /// Creates a [`BusinessErrorCode`] from its raw numeric code.
  #[inline]
  pub const fn new(code: u16) -> Self {
    Self(code)
  }

  /// Returns the raw numeric business error code.
  #[inline]
  pub const fn get(self) -> u16 {
    self.0
  }

  /// Returns `true` if this numeric code (`114..=118`) is shared by two distinct backend variants
  /// and should be disambiguated via `error_id`.
  #[inline]
  pub const fn is_ambiguous(self) -> bool {
    matches!(self.0, 114..=118)
  }
}

impl From<u16> for BusinessErrorCode {
  #[inline]
  fn from(code: u16) -> Self {
    Self(code)
  }
}

impl From<BusinessErrorCode> for u16 {
  #[inline]
  fn from(code: BusinessErrorCode) -> Self {
    code.0
  }
}

impl fmt::Display for BusinessErrorCode {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for BusinessErrorCode {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u16>().map(Self)
  }
}

/// Transparent numeric Pacifica WebSocket response / error code (`u16`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct WsErrorCode(u16);

impl WsErrorCode {
  /// WebSocket trading request succeeded (`200`).
  pub const SUCCESS: Self = Self(200);
  /// Invalid request schema or parameters (`400`).
  pub const INVALID_REQUEST: Self = Self(400);
  /// Ed25519 signature verification failed (`401`).
  pub const INVALID_SIGNATURE: Self = Self(401);
  /// Signer public key is invalid or not bound as an agent wallet (`402`).
  pub const INVALID_SIGNER: Self = Self(402);
  /// Unauthorized request (`403`).
  pub const UNAUTHORIZED_REQUEST: Self = Self(403);
  /// Matching engine rejected the operation (`420`).
  pub const ENGINE_ERROR: Self = Self(420);
  /// Credit or subscription rate limit exceeded (`429`).
  pub const RATE_LIMIT_EXCEEDED: Self = Self(429);
  /// Unknown server error (`500`).
  pub const UNKNOWN_ERROR: Self = Self(500);

  /// Creates a [`WsErrorCode`] from its raw numeric code.
  #[inline]
  pub const fn new(code: u16) -> Self {
    Self(code)
  }

  /// Returns the raw numeric WebSocket status/error code.
  #[inline]
  pub const fn get(self) -> u16 {
    self.0
  }

  /// Returns `true` if this code equals [`Self::SUCCESS`] (`200`).
  #[inline]
  pub const fn is_success(self) -> bool {
    self.0 == 200
  }

  /// Returns `true` if this code indicates rate limiting (`429`).
  #[inline]
  pub const fn is_rate_limit(self) -> bool {
    self.0 == 429
  }

  /// Returns `true` if this code indicates an authentication or signature failure (`401..=403`).
  #[inline]
  pub const fn is_auth_error(self) -> bool {
    matches!(self.0, 401..=403)
  }
}

impl From<u16> for WsErrorCode {
  #[inline]
  fn from(code: u16) -> Self {
    Self(code)
  }
}

impl From<WsErrorCode> for u16 {
  #[inline]
  fn from(code: WsErrorCode) -> Self {
    code.0
  }
}

impl fmt::Display for WsErrorCode {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for WsErrorCode {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u16>().map(Self)
  }
}

/// Empty payload placeholder for void REST mutations and parameterless JSON objects.
///
/// Accepts `null`, `{}`, or unit on deserialization and serializes as `{}`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy)]
pub struct Empty;

#[cfg(feature = "serde")]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, MapAccess, Visitor},
    ser::SerializeMap,
  };

  impl Serialize for Empty {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      let map = serializer.serialize_map(Some(0))?;
      map.end()
    }
  }

  impl<'de> Deserialize<'de> for Empty {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct EmptyVisitor;

      impl<'de> Visitor<'de> for EmptyVisitor {
        type Value = Empty;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("null or an empty JSON object")
        }

        fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
          Ok(Empty)
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
          #[cfg(feature = "strict-serde")]
          {
            struct RejectKey;

            impl Visitor<'_> for RejectKey {
              type Value = ();

              fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("no fields")
              }

              fn visit_str<E: DeError>(self, key: &str) -> Result<(), E> {
                Err(E::unknown_field(key, &[]))
              }
            }

            struct RejectKeySeed;

            impl<'de> serde::de::DeserializeSeed<'de> for RejectKeySeed {
              type Value = ();

              fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
                deserializer.deserialize_str(RejectKey)
              }
            }

            if map.next_key_seed(RejectKeySeed)?.is_some() {
              return Err(A::Error::custom("unexpected field in empty object"));
            }
          }
          #[cfg(not(feature = "strict-serde"))]
          while map
            .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
            .is_some()
          {}
          Ok(Empty)
        }
      }

      deserializer.deserialize_any(EmptyVisitor)
    }
  }
};

/// Single path segment in [`InvalidField::loc`] (either an object key or an array element index).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
pub enum FieldLocSegment {
  /// Object property key (for example, `"body"` or `"symbol"`).
  Key(Utf8Bytes),
  /// Sequence element index (for example, `0` inside a batch array).
  Index(u64),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl fmt::Display for FieldLocSegment {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::Key(key) => f.write_str(key.as_str()),
      Self::Index(idx) => fmt::Display::fmt(idx, f),
    }
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for FieldLocSegment {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      match self {
        Self::Key(key) => serializer.serialize_str(key.as_str()),
        Self::Index(idx) => serializer.serialize_u64(*idx),
      }
    }
  }

  impl<'de> Deserialize<'de> for FieldLocSegment {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct SegmentVisitor;

      impl Visitor<'_> for SegmentVisitor {
        type Value = FieldLocSegment;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a string field key or non-negative integer array index")
        }

        fn visit_str<E: DeError>(self, v: &str) -> Result<Self::Value, E> {
          Ok(FieldLocSegment::Key(Utf8Bytes::copy_from_str(v)))
        }

        fn visit_string<E: DeError>(self, v: std::string::String) -> Result<Self::Value, E> {
          Ok(FieldLocSegment::Key(crate::utf8_from_string(v)))
        }

        fn visit_u64<E: DeError>(self, v: u64) -> Result<Self::Value, E> {
          Ok(FieldLocSegment::Index(v))
        }

        fn visit_i64<E: DeError>(self, v: i64) -> Result<Self::Value, E> {
          u64::try_from(v)
            .map(FieldLocSegment::Index)
            .map_err(|_| E::custom(format_args!("negative field location index `{v}`")))
        }
      }

      deserializer.deserialize_any(SegmentVisitor)
    }
  }
};

/// Individual field validation failure inside [`ErrorDetails::fields`] on HTTP 400 responses.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct InvalidField {
  /// JSON path segments identifying the failing field (for example, `["body", "symbol"]`).
  #[view(get(const = false))]
  loc: ThinVec<FieldLocSegment>,
  /// Stable validation error identifier (for example, `"input_too_long"`).
  error_id: ErrorId,
  /// Human-readable validation explanation.
  #[view(get(const = false))]
  message: Utf8Bytes,
}

/// Structured `details` payload attached to Pacifica error envelopes (`type: "invalid_fields"`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ErrorDetails {
  /// Discriminator naming the detail layout (typically `"invalid_fields"`).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(rename = "type"))]
  detail_type: Utf8Bytes,
  /// Per-field validation diagnostics when `detail_type == "invalid_fields"`.
  #[view(get(const = false))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "ThinVec::is_empty")
  )]
  fields: ThinVec<InvalidField>,
}

/// Structured error extracted from a failed [`ApiResponse`] envelope (`success == false`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("Pacifica API error (code={code:?}, error_id={error_id:?}): {message}")]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
pub struct ApiError {
  /// Optional numeric HTTP or 422 business error code.
  #[view(option, default(value = None))]
  code: Option<i32>,
  /// Optional stable machine-readable error identifier (`error_id`).
  #[view(option, default(value = None))]
  error_id: Option<ErrorId>,
  /// Human-readable server error message.
  #[view(new(into), get(const = false))]
  message: Utf8Bytes,
  /// Optional structured validation details.
  #[view(option, default(value = None))]
  details: Option<ErrorDetails>,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ApiError {
  /// Interprets `code` as a [`BusinessErrorCode`] if it fits in `u16`.
  #[inline]
  pub fn business_error_code(&self) -> Option<BusinessErrorCode> {
    self
      .code
      .and_then(|c| u16::try_from(c).ok())
      .map(BusinessErrorCode::new)
  }
}

/// Uniform Pacifica REST response envelope
/// (`{"success": bool, "data": T?, "error": ...?, "code": ...?, "error_id"?, "details"?, "last_order_id"?, "next_cursor"?, "has_more"?}`).
///
/// Success responses explicitly include `"error": null, "code": null` on the wire, and endpoints
/// such as `/api/v1/trades`, `/api/v1/orders`, `/api/v1/positions`, `/api/v1/orders/history`, and
/// `/api/v1/funding_rate/history` additionally emit top-level `last_order_id` or cursor pagination
/// fields (`next_cursor`, `has_more`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(const, attrs(inline)))]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(bound(deserialize = "T: Deserialize<'de>")))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct ApiResponse<T> {
  /// Whether the request succeeded.
  success: bool,
  /// Typed response payload when `success == true` (typically `null` on failure).
  #[view(get(by = as_ref))]
  #[cfg_attr(feature = "serde", serde(default))]
  data: Option<T>,
  /// Human-readable error prose (`null` on success).
  #[view(get(const = false))]
  #[cfg_attr(feature = "serde", serde(default))]
  error: Option<Utf8Bytes>,
  /// Numeric HTTP or 422 business error code (`null` on success).
  #[cfg_attr(feature = "serde", serde(default))]
  code: Option<i32>,
  /// Stable programmatic error identifier (present on error responses).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  error_id: Option<ErrorId>,
  /// Structured field validation details (present on HTTP 400 validation errors).
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  details: Option<ErrorDetails>,
  /// Exchange-wide monotonic sequence watermark emitted on `/trades`, `/orders`, and `/positions`.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  last_order_id: Option<LastId>,
  /// Opaque pagination cursor emitted on paginated history endpoints.
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  next_cursor: Option<Cursor>,
  /// Whether additional pages exist beyond [`Self::next_cursor`].
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  has_more: Option<bool>,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl<T> ApiResponse<T> {
  /// Constructs a successful response envelope containing `data`.
  #[inline]
  pub const fn ok(data: T) -> Self {
    Self {
      success: true,
      data: Some(data),
      error: None,
      code: None,
      error_id: None,
      details: None,
      last_order_id: None,
      next_cursor: None,
      has_more: None,
    }
  }

  /// Constructs an error response envelope (`success = false`).
  #[inline]
  pub fn err(
    code: Option<i32>,
    error: impl Into<Utf8Bytes>,
    error_id: Option<ErrorId>,
    details: Option<ErrorDetails>,
  ) -> Self {
    Self {
      success: false,
      data: None,
      error: Some(error.into()),
      code,
      error_id,
      details,
      last_order_id: None,
      next_cursor: None,
      has_more: None,
    }
  }

  /// Returns `true` if `success` is `true`.
  #[inline]
  pub const fn is_ok(&self) -> bool {
    self.success
  }

  /// Returns `true` if `success` is `false`.
  #[inline]
  pub const fn is_err(&self) -> bool {
    !self.success
  }

  /// Interprets `code` as a [`BusinessErrorCode`] if present and representable as `u16`.
  #[inline]
  pub fn business_error_code(&self) -> Option<BusinessErrorCode> {
    self
      .code
      .and_then(|c| u16::try_from(c).ok())
      .map(BusinessErrorCode::new)
  }

  /// Converts the envelope into `Ok(data)` when `success == true` and `data` is present, or
  /// [`EnvelopeError`] otherwise.
  #[inline]
  pub fn into_data(self) -> Result<T, EnvelopeError> {
    if self.success {
      self.data.ok_or(EnvelopeError::MissingData)
    } else {
      Err(EnvelopeError::Api(Box::new(ApiError {
        code: self.code,
        error_id: self.error_id,
        message: self
          .error
          .unwrap_or_else(|| Utf8Bytes::from_static("unknown Pacifica API error")),
        details: self.details,
      })))
    }
  }

  /// Converts the envelope into `Ok(Option<T>)` on success (supporting void mutations) or
  /// [`EnvelopeError`] on failure.
  #[inline]
  pub fn into_optional_data(self) -> Result<Option<T>, EnvelopeError> {
    if self.success {
      Ok(self.data)
    } else {
      Err(EnvelopeError::Api(Box::new(ApiError {
        code: self.code,
        error_id: self.error_id,
        message: self
          .error
          .unwrap_or_else(|| Utf8Bytes::from_static("unknown Pacifica API error")),
        details: self.details,
      })))
    }
  }
}

/// Error returned when extracting typed data from an [`ApiResponse`] envelope.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)), unwrap(attrs(inline)), try_unwrap(attrs(inline)))]
#[non_exhaustive]
pub enum EnvelopeError {
  /// The server returned `success: false` with an error description.
  #[error(transparent)]
  Api(#[from] Box<ApiError>),
  /// The server returned `success: true` with `data: null` where a payload was required.
  #[error("Pacifica API returned success=true with no data payload")]
  MissingData,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<ApiError> for EnvelopeError {
  #[inline]
  fn from(err: ApiError) -> Self {
    Self::Api(Box::new(err))
  }
}

/// Error returned when parsing a [`Decimal`] fails.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("invalid decimal value: {0}")]
pub struct ParseDecimalError(rust_decimal::Error);

impl ParseDecimalError {
  #[inline]
  pub(crate) const fn new(inner: rust_decimal::Error) -> Self {
    Self(inner)
  }
}

/// Error returned when parsing a closed enumeration from a wire string fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid value for {expected}")]
#[view(view = copy, get(const, attrs(inline)))]
pub struct ParseEnumError {
  /// Name of the target enumeration type.
  expected: &'static str,
}

impl ParseEnumError {
  /// Creates a [`ParseEnumError`] naming the expected enum type.
  #[inline]
  pub const fn new(expected: &'static str) -> Self {
    Self { expected }
  }
}

/// Error returned when parsing or validating a Base58 32-byte Solana public key fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid Solana public key: expected canonical Base58-encoded 32-byte key")]
#[view(view = copy)]
pub struct InvalidSolanaPubkeyError;

impl InvalidSolanaPubkeyError {
  /// Creates a new [`InvalidSolanaPubkeyError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when parsing or validating a Base58 64-byte Solana Ed25519 signature fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid Solana signature: expected canonical Base58-encoded 64-byte Ed25519 signature")]
#[view(view = copy)]
pub struct InvalidSolanaSignatureError;

impl InvalidSolanaSignatureError {
  /// Creates a new [`InvalidSolanaSignatureError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when parsing or validating a hyphenated 36-character UUID fails.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, Error, View)]
#[error("invalid UUID: expected hyphenated 36-character hexadecimal UUID")]
#[view(view = copy)]
pub struct InvalidUuidError;

impl InvalidUuidError {
  /// Creates a new [`InvalidUuidError`].
  #[inline]
  pub const fn new() -> Self {
    Self
  }
}

/// Error returned when a builder fee rate is negative or exceeds the configured maximum rate.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid builder fee rate {fee_rate}: must be between 0 and {max_fee_rate}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct InvalidBuilderFeeError {
  /// The rejected builder fee rate.
  fee_rate: Decimal,
  /// The maximum allowed builder fee rate.
  max_fee_rate: Decimal,
}
