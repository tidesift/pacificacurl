//! Core `HttpOperation` trait, CloudFront-safe `EncodedRequest` envelope, and uniform
//! `ApiResponse<T>` error/data decoders built on `tidecurl_utils`.

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use pacificacurl_types::{ApiResponse, Empty, EnvelopeError};
#[cfg(any(feature = "std", feature = "alloc"))]
use pacificacurl_types::{DeciCredits, Utf8Bytes};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use serde::de::DeserializeOwned;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{EncodedBody, HttpMethod};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use tidecurl_utils::{
  HttpStatusError, JsonCodec,
  http::{is_success_status, trim_ascii_whitespace},
};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::endpoints::Endpoints;
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use crate::error::{ApiErrorResponse, DecodeError, EncodeError};

/// Authentication class required by a Pacifica REST operation.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum AuthRequirement {
  /// Public or read-only account query (`GET` without signature; optional `PF-API-KEY` header for
  /// higher credit quotas).
  #[view(str = "public")]
  Public,
  /// Requires a single Ed25519 signature flattened into the JSON POST body (main wallet or bound
  /// delegated API Agent Key).
  #[view(str = "ed25519-signed")]
  SignedEd25519,
  /// Requires mutual Ed25519 signatures from both parent account (`subaccount_initiate`) and
  /// subaccount (`subaccount_confirm`).
  #[view(str = "dual-signed-subaccount")]
  DualSignedSubaccount,
}

/// Transport-blind serialized Pacifica HTTP request ready for transport dispatch.
///
/// All `GET` requests enforce [`EncodedBody::Empty`] (no `Content-Length` header or body) to
/// prevent CloudFront HTTP `403` rejections.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct EncodedRequest {
  /// HTTP method (`GET` or `POST`).
  method: HttpMethod,
  /// Relative path and optional query string joined onto `Endpoints::base_url_for(EndpointHost::Rest)`.
  #[view(get(const = false))]
  path_and_query: Utf8Bytes,
  /// Serialized HTTP request body (`EncodedBody::Empty` for all `GET`s, `EncodedBody::Json` for
  /// `POST`s).
  body: EncodedBody,
  /// Authentication requirement for this operation.
  auth: AuthRequirement,
  /// Rolling-window credit cost in [`DeciCredits`] (`10` = 1.0 credit, `5` = 0.5-credit cancel).
  credit_cost: DeciCredits,
  /// Whether retrying on transport ambiguity is safe without deduplication.
  idempotent: bool,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl EncodedRequest {
  /// Returns `true` if this request requires an Ed25519 signature in the body.
  #[inline]
  pub const fn requires_signature(&self) -> bool {
    !self.auth.is_public()
  }

  /// Resolves the complete REST URL against `endpoints`.
  #[inline]
  pub fn resolve_url(&self, endpoints: &Endpoints) -> Utf8Bytes {
    endpoints.resolve_rest_url(self.path_and_query.as_str())
  }
}

/// Transport-blind Pacifica REST operation encoding requests and decoding uniform
/// [`ApiResponse`] envelopes through a pluggable [`JsonCodec`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub trait HttpOperation {
  /// Strongly-typed response decoded on HTTP 2xx + `success: true`.
  type Response;

  /// Validates invariants and encodes this operation into an [`EncodedRequest`].
  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError>;

  /// Decodes an HTTP response `(status, body)` into [`Self::Response`] or a structured
  /// [`DecodeError`].
  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError>;
}

/// Decodes a non-2xx Pacifica REST response into [`DecodeError::Api`] (when the body matches
/// Pacifica's `{"success": false, ...}` envelope) or [`DecodeError::HttpStatus`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_pacifica_error<C: JsonCodec>(status: u16, body: &[u8], codec: &C) -> DecodeError {
  let trimmed = trim_ascii_whitespace(body);
  if !trimmed.is_empty()
    && let Ok(env) = codec.decode_slice::<ApiResponse<Empty>>(trimmed)
    && let Err(EnvelopeError::Api(api_err)) = env.into_optional_data()
  {
    return DecodeError::from(ApiErrorResponse::new(status, *api_err));
  }
  DecodeError::HttpStatus(HttpStatusError::from_bytes(status, body))
}

/// Decodes a Pacifica `ApiResponse<T>` and unwraps `data` (`T`), rejecting both non-2xx HTTP
/// statuses and `success: false` envelopes as [`DecodeError::Api`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_pacifica_response<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<T, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_pacifica_error(status, body, codec));
  }
  let env: ApiResponse<T> = codec.decode_slice(body)?;
  match env.into_data() {
    Ok(data) => Ok(data),
    Err(EnvelopeError::Api(api_err)) => {
      Err(DecodeError::from(ApiErrorResponse::new(status, *api_err)))
    }
    Err(other) => Err(DecodeError::Envelope(other)),
  }
}

/// Decodes a Pacifica `ApiResponse<T>` preserving top-level pagination and sequence metadata
/// (`last_order_id`, `next_cursor`, `has_more`), while still mapping `success: false` and non-2xx
/// responses to [`DecodeError::Api`].
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_pacifica_envelope<C: JsonCodec, T: DeserializeOwned>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<ApiResponse<T>, DecodeError> {
  if !is_success_status(status) {
    return Err(decode_pacifica_error(status, body, codec));
  }
  let env: ApiResponse<T> = codec.decode_slice(body)?;
  if env.is_err() {
    return match env.into_optional_data() {
      Err(EnvelopeError::Api(api_err)) => {
        Err(DecodeError::from(ApiErrorResponse::new(status, *api_err)))
      }
      Err(other) => Err(DecodeError::Envelope(other)),
      Ok(_) => unreachable!(),
    };
  }
  Ok(env)
}

/// Decodes a void Pacifica REST mutation (`success: true` with `data: null` or `{}`).
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub fn decode_pacifica_void<C: JsonCodec>(
  status: u16,
  body: &[u8],
  codec: &C,
) -> Result<(), DecodeError> {
  if !is_success_status(status) {
    return Err(decode_pacifica_error(status, body, codec));
  }
  let env: ApiResponse<Empty> = codec.decode_slice(body)?;
  match env.into_optional_data() {
    Ok(_) => Ok(()),
    Err(EnvelopeError::Api(api_err)) => {
      Err(DecodeError::from(ApiErrorResponse::new(status, *api_err)))
    }
    Err(other) => Err(DecodeError::Envelope(other)),
  }
}
