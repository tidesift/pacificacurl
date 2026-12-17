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

/// Pure Pacifica wire data models, Solana Base58 primitives, and Anchor deposit constants.
pub use pacificacurl_types as types;

/// Zero-crypto recursive key-sorted canonical JSON signing, flattened `SignedEnvelope` encoding,
/// hardware-wallet off-chain framing, and external `PacificaSigner` boundary.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod auth;
/// Validated Mainnet/Testnet REST and WebSocket (with optional `?compress=deflate`) endpoint
/// configuration.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod endpoints;
/// Protocol encoding, decoding, signing, endpoint validation, and WebSocket errors.
pub mod error;
/// Transport-blind bodyless-GET and flattened-POST Pacifica REST operations.
pub mod http;
/// Pacifica environments, logical hosts, header constants, credit limits, and WebSocket bounds.
pub mod network;
/// RFC `ratelimit`/`ratelimit-policy` header parsing and `DeciCredits` sliding-window budgets.
pub mod rate_limit;
/// Pure zero-crypto Solana Anchor `deposit` instruction data and account-meta builder.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod solana;
/// Transport-blind multiplexed Pacifica WebSocket (`/ws`) session state machine and L2 order book.
pub mod ws;

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use auth::{PacificaSignRequest, PacificaSigner, frame_hardware_wallet_message};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use auth::{
  canonicalize_signing_document, encode_signed_envelope_body, sign_envelope, sign_subaccount_create,
};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use endpoints::{EndpointOptions, Endpoints};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use error::{ApiErrorResponse, DecodeError, WsProtocolError};
pub use error::{EncodeError, EndpointConfigError, EndpointUrlField, SigningError};
pub use http::{AuthRequirement, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use http::{DefaultJsonCodec, HttpOperation, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use http::{EncodedBody, EncodedRequest, QueryBuilder};
pub use network::{EndpointHost, Environment};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use rate_limit::CreditBudget;
pub use rate_limit::PacificaRateLimitHeaders;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use solana::{
  AnchorDepositInstruction, SolanaAccountMeta, build_deposit_instruction,
  encode_deposit_instruction_data,
};
pub use tidecurl_utils::{ClockOffsetTracker, SlidingWindowConfig};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use ws::{BookApplyOutcome, L2BookState};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use ws::{WsOutbound, WsSession, WsSessionConfig, WsSessionEvent};

#[cfg(test)]
mod tests;
