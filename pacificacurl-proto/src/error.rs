//! Protocol encoding, decoding, signing, endpoint validation, and WebSocket errors for Pacifica.

#[cfg(any(feature = "std", feature = "alloc"))]
use std::boxed::Box;

#[cfg(any(feature = "std", feature = "alloc"))]
use pacificacurl_types::{
  ApiError, BusinessErrorCode, EnvelopeError, ErrorId, Utf8Bytes, ws::WsActionResponse,
};
use pacificacurl_types::{
  InvalidBuilderFeeError, InvalidSolanaPubkeyError, InvalidSolanaSignatureError, InvalidUuidError,
};
use thiserror::Error;
use tidecurl_utils::EndpointUrlError;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::HttpStatusError;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::JsonError;
use vitrina::View;

/// Identifies which Pacifica endpoint URL field failed strict RFC 3986 validation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointUrlField {
  /// REST API base URL (`/api/v1`).
  #[view(str = "rest_url")]
  Rest,
  /// Multiplexed WebSocket URL (`/ws`).
  #[view(str = "ws_url")]
  Ws,
}

impl core::fmt::Display for EndpointUrlField {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Invalid Pacifica endpoint URL configuration override.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("invalid {field}: {reason}")]
#[view(view = copy, new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EndpointConfigError {
  /// Endpoint field that failed validation.
  field: EndpointUrlField,
  /// Underlying strict RFC 3986 validation failure.
  #[source]
  reason: EndpointUrlError,
}

/// Structured Pacifica REST API error response pairing HTTP status with [`ApiError`].
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[error("HTTP {status}: {error}")]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct ApiErrorResponse {
  /// Raw HTTP status code returned by Pacifica.
  status: u16,
  /// Structured error extracted from the `ApiResponse` envelope.
  #[source]
  error: ApiError,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl ApiErrorResponse {
  /// Returns the optional numeric error code.
  #[inline]
  pub const fn code(&self) -> Option<i32> {
    self.error.code()
  }

  /// Interprets `code` as a [`BusinessErrorCode`] if representable as `u16`.
  #[inline]
  pub fn business_error_code(&self) -> Option<BusinessErrorCode> {
    self.error.business_error_code()
  }

  /// Returns the stable machine-readable [`ErrorId`], if present.
  #[inline]
  pub const fn error_id(&self) -> Option<&ErrorId> {
    self.error.error_id()
  }

  /// Returns the human-readable error message.
  #[inline]
  pub fn message(&self) -> &str {
    self.error.message()
  }

  /// Returns `true` if this error indicates HTTP `429` rate limiting.
  #[inline]
  pub const fn is_rate_limit(&self) -> bool {
    self.status == 429
  }

  /// Returns `true` if this error indicates HTTP `401`/`403` or an Ed25519 signature/signer error.
  #[inline]
  pub const fn is_auth_error(&self) -> bool {
    self.status == 401
      || self.status == 403
      || matches!(
        self.error.error_id(),
        Some(
          ErrorId::SignatureMalformed
            | ErrorId::SignatureExpired
            | ErrorId::SignatureVerificationFailed
            | ErrorId::SignedMessageInvalid
            | ErrorId::SignerInvalid
        )
      )
  }

  /// Returns `true` if the server specifically reported `error_id == "signature_expired"`.
  #[inline]
  pub const fn is_signature_expired(&self) -> bool {
    matches!(self.error.error_id(), Some(ErrorId::SignatureExpired))
  }
}

/// Error returned while validating or encoding a Pacifica REST, WebSocket, or Anchor request.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum EncodeError {
  /// JSON serialization failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("json encode error: {0}")]
  Json(#[from] JsonError),
  /// Solana Base58 public key failed validation.
  #[error("{0}")]
  InvalidSolanaPubkey(#[from] InvalidSolanaPubkeyError),
  /// Solana Base58 Ed25519 signature failed validation.
  #[error("{0}")]
  InvalidSolanaSignature(#[from] InvalidSolanaSignatureError),
  /// Client order or WebSocket request UUID failed validation.
  #[error("{0}")]
  InvalidUuid(#[from] InvalidUuidError),
  /// Builder fee rate was negative or exceeded the allowed maximum.
  #[error("{0}")]
  InvalidBuilderFee(#[from] InvalidBuilderFeeError),
  /// Solana on-chain USDC deposit was below Pacifica's $10 minimum (`10_000_000` base units).
  #[error("USDC deposit {actual} base units is below minimum {minimum}")]
  DepositBelowMinimum {
    /// Supplied deposit amount in 6-decimal USDC base units.
    actual: u64,
    /// Minimum required deposit (`10_000_000` base units = 10 USDC).
    minimum: u64,
  },
  /// Request parameter violated a Pacifica protocol invariant.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid request parameter: {0}")]
  InvalidParameter(Utf8Bytes),
}

/// Error returned while decoding a Pacifica REST or WebSocket response.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum DecodeError {
  /// JSON deserialization failed.
  #[cfg(feature = "serde")]
  #[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
  #[error("json decode error: {0}")]
  Json(#[from] JsonError),
  /// Structured Pacifica REST API error response.
  #[error("{0}")]
  Api(#[from] Box<ApiErrorResponse>),
  /// `ApiResponse` envelope returned `success: false` or omitted required `data`.
  #[error("{0}")]
  Envelope(#[from] EnvelopeError),
  /// Non-2xx HTTP status with an unstructured response body.
  #[error("{0}")]
  HttpStatus(#[from] HttpStatusError),
  /// Expected UTF-8 payload contained invalid bytes.
  #[error("invalid UTF-8 payload: {0}")]
  InvalidUtf8(Utf8Bytes),
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<ApiErrorResponse> for DecodeError {
  #[inline]
  fn from(err: ApiErrorResponse) -> Self {
    Self::Api(Box::new(err))
  }
}

/// Error returned by the zero-crypto Pacifica canonical JSON and Ed25519 signing seam.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum SigningError {
  /// Canonical JSON serialization failed.
  #[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
  )]
  #[error("canonical json error: {0}")]
  Json(#[from] JsonError),
  /// Solana public key failed validation.
  #[error("{0}")]
  InvalidSolanaPubkey(#[from] InvalidSolanaPubkeyError),
  /// Signer returned an invalid Base58 64-byte Ed25519 signature.
  #[error("{0}")]
  InvalidSolanaSignature(#[from] InvalidSolanaSignatureError),
  /// Signature `expiry_window` must be strictly greater than zero milliseconds.
  #[error("signature expiry_window must be greater than zero milliseconds")]
  InvalidExpiryWindow,
  /// Signable payload violated a Pacifica invariant before signing.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("invalid signable payload: {0}")]
  InvalidParameter(Utf8Bytes),
  /// External cryptographic signer implementation returned an error.
  #[cfg(any(feature = "std", feature = "alloc"))]
  #[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
  #[error("signer failed: {0}")]
  SignerFailed(Utf8Bytes),
}

/// Error returned while driving `WsSession`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsProtocolError {
  /// Outbound frame failed validation or encoding.
  #[error("ws encode error: {0}")]
  Encode(#[from] EncodeError),
  /// Inbound frame failed UTF-8 or JSON decoding.
  #[error("ws decode error: {0}")]
  Decode(#[from] DecodeError),
  /// Server returned a non-200 WebSocket trading RPC response.
  #[error("ws action error (code={}): {}", .0.code(), .0.err().unwrap_or("unknown"))]
  ServerError(Box<WsActionResponse>),
  /// Active subscriptions reached Pacifica's per-connection limit (`500`).
  #[error("WebSocket subscription limit exceeded (max {max})")]
  SubscriptionLimitExceeded {
    /// Configured maximum active subscriptions per connection.
    max: usize,
  },
  /// Cannot transmit a trading RPC frame while disconnected.
  #[error("WebSocket session is not connected")]
  NotConnected,
}
