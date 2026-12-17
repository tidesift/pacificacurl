//! Transport-blind Pacifica REST `/api/v1` operations.
//!
//! All `GET` operations strictly emit bodyless requests (`EncodedBody::Empty`) to satisfy
//! Pacifica's CloudFront edge policy (sending `Content-Length: 0` or a body on `GET` yields HTTP
//! `403`).

/// Private account, unified margin, Builder Program, agent key, API config key, subaccount, and
/// Lake vault operations.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod account;
/// Public market data, orderbook, trades, candles, funding history, fee tiers, money market, and
/// spot bridge operations.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod market;
/// Core `HttpOperation` trait, `EncodedRequest` envelope, and `ApiResponse` decoders.
pub mod operation;
/// Signed order placement, edit, cancel, batch, server-side strategy, TWAP, Print, and order
/// history operations.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod trading;

pub use operation::AuthRequirement;
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use operation::EncodedRequest;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use operation::{
  HttpOperation, decode_pacifica_envelope, decode_pacifica_error, decode_pacifica_response,
  decode_pacifica_void,
};
pub use tidecurl_utils::HttpMethod;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use tidecurl_utils::{DefaultJsonCodec, JsonCodec, SerdeJson};
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use tidecurl_utils::{EncodedBody, QueryBuilder};
