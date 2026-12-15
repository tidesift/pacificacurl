#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, allow(unused_attributes))]
#![deny(missing_docs)]

#[cfg(all(not(feature = "std"), not(test), feature = "alloc"))]
extern crate alloc as std;

#[cfg(all(not(feature = "std"), test))]
#[allow(unused_extern_crates, reason = "unit tests use std in no_std builds")]
extern crate std;

/// The version of this crate, as `Cargo.toml` declares it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Converts an owned `String` into [`packvec::Utf8Bytes`], adopting the allocation zero-copy on
/// pointer-atomic targets and copying on non-atomic `alloc` targets.
#[cfg(any(feature = "std", feature = "alloc"))]
#[inline]
pub(crate) fn utf8_from_string(s: std::string::String) -> packvec::Utf8Bytes {
  #[cfg(target_has_atomic = "ptr")]
  {
    packvec::Utf8Bytes::from(s)
  }
  #[cfg(not(target_has_atomic = "ptr"))]
  {
    packvec::Utf8Bytes::copy_from_str(s.as_str())
  }
}

#[macro_use]
mod macros;

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod utils;

/// Exact base-10 decimal seam for Pacifica wire values.
pub mod decimal;

/// Closed and open protocol enumerations for Pacifica REST and WebSocket APIs.
pub mod enums;

/// Error codes, uniform REST response envelopes, validation details, and parse errors.
pub mod error;

/// Strongly-typed Pacifica identifiers, Solana Base58 primitives, timestamps, and rate-limit units.
pub mod ids;

/// REST `/api/v1` request and response wire models.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod rest;

/// Solana Anchor deposit program constants and deposit instruction parameter model.
pub mod solana;

/// WebSocket request, subscription, push channel, and trading RPC wire models (`/ws`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod ws;

pub use decimal::Decimal;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use enums::{
  BalanceEventType, ErrorId, LiquidationType, OrderEvent, OrderStatus, OrderType, PrivacyMode,
  StrategyStatus, StrategyType, TriggerPriceType, TwapStatus,
};
pub use enums::{
  CandleInterval, ExecutionMode, InstrumentType, OperationType, OrderSide, TimeInForce, TradeCause,
  TradeEventType, TradeSide, TriggerDirection, WsMethod,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{
  ApiError, ApiResponse, EnvelopeError, ErrorDetails, FieldLocSegment, InvalidField,
};
pub use error::{
  BusinessErrorCode, Empty, InvalidBuilderFeeError, InvalidSolanaPubkeyError,
  InvalidSolanaSignatureError, InvalidUuidError, ParseDecimalError, ParseEnumError, WsErrorCode,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ids::{
  BuilderCode, ClientOrderId, Cursor, SolanaPubkey, SolanaSignature, Symbol, WsRequestId,
};
pub use ids::{
  DEFAULT_EXPIRY_WINDOW_MS, DeciCredits, HistoryId, LastId, OrderId, StrategyId, TimestampMs,
  TwapId,
};
pub use packvec::{ThinVec, Utf8Bytes};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use solana::DepositInstructionParams;

#[cfg(test)]
mod tests;
