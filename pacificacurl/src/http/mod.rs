//! Synchronous and asynchronous HTTP clients for Pacifica's REST `/api/v1` API built on
//! [`tidecurl_transport`] and [`pacificacurl_proto`].

use core::fmt;

use pacificacurl_proto::{
  DecodeError, EncodeError, EncodedRequest, EndpointConfigError, EndpointOptions, Endpoints,
  Environment, PacificaRateLimitHeaders, network::PF_API_KEY_HEADER,
};
#[cfg(feature = "serde")]
use pacificacurl_proto::{DefaultJsonCodec, HttpOperation, JsonCodec};
pub use tidecurl_transport::FailedResponse;
#[cfg(any(feature = "ureq", feature = "reqwest"))]
use tidecurl_transport::HttpClientOptions;
#[cfg(feature = "reqwest")]
use tidecurl_transport::ReqwestTransport;
#[cfg(feature = "ureq")]
use tidecurl_transport::UreqTransport;
#[cfg(feature = "serde")]
use tidecurl_transport::http_types::Response;
use tidecurl_transport::{
  AsyncHttpTransport, HttpOptionsError, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
  http_types::{HeaderMap, header::CONTENT_TYPE},
};
use vitrina::View;

/// Error returned by [`SyncHttpClient`] and [`AsyncHttpClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum HttpClientError<E> {
  /// Pacifica endpoint configuration validation failed.
  #[error("invalid Pacifica endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// HTTP transport option or header validation failed.
  #[error("invalid HTTP client options or header: {0}")]
  Options(#[from] HttpOptionsError),

  /// Encoding the Pacifica HTTP operation failed before any network I/O.
  #[error("failed to encode Pacifica HTTP request: {0}")]
  Encode(#[from] EncodeError),

  /// The backing HTTP transport failed (DNS, TCP, TLS, timeout, or I/O error).
  #[error("HTTP transport failed: {0}")]
  Transport(#[source] E),

  /// Decoding the HTTP response status or body failed, preserving the full [`RawHttpResponse`]
  /// inside [`FailedResponse`].
  #[error("failed to decode Pacifica HTTP response: {0}")]
  Decode(#[from] FailedResponse<DecodeError>),
}

/// Converts a protocol-layer [`EncodedRequest`] into a wire-ready [`RawHttpRequest`] targeting
/// `endpoints`.
///
/// Preserves bodyless `GET` requests (`EncodedBody::Empty` without a `Content-Type` header) to
/// satisfy Pacifica's CloudFront edge policy, attaches `Content-Type` for non-empty bodies, and
/// marks any `PF-API-KEY` header as sensitive so it is redacted in `Debug` output.
pub fn build_raw_request(
  endpoints: &Endpoints,
  request: &EncodedRequest,
  api_key: Option<&str>,
) -> Result<RawHttpRequest, HttpOptionsError> {
  let method = request.method();
  let url = request.resolve_url(endpoints);
  let body = request.body().clone();
  let content_type = body.content_type();

  let mut raw = RawHttpRequest::new(method, url.as_str()).with_body(body);
  if let Some(ct) = content_type {
    raw = raw.try_with_header(CONTENT_TYPE.as_str(), ct)?;
  }
  if let Some(key) = api_key {
    raw = raw.try_with_sensitive_header(PF_API_KEY_HEADER, key)?;
  }
  Ok(raw)
}

/// Parses Pacifica RFC `ratelimit`, `ratelimit-policy`, and `retry-after` headers from an HTTP
/// [`HeaderMap`].
///
/// Accepts `&HeaderMap` so callers can parse rate-limit headers uniformly from both successful
/// [`Response`](tidecurl_transport::http_types::Response) values and failed [`FailedResponse`]
/// responses.
pub fn parse_rate_limit_headers(headers: &HeaderMap) -> PacificaRateLimitHeaders {
  PacificaRateLimitHeaders::parse(
    headers
      .iter()
      .filter_map(|(name, value)| value.to_str().ok().map(|val| (name.as_str(), val))),
  )
}

/// Synchronous Pacifica HTTP client backed by any [`SyncHttpTransport`].
///
/// Any configured `PF-API-KEY` credential is redacted in `Debug` output.
#[derive(Clone)]
pub struct SyncHttpClient<T> {
  endpoints: Endpoints,
  api_key: Option<String>,
  transport: T,
}

impl<T: fmt::Debug> fmt::Debug for SyncHttpClient<T> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("SyncHttpClient")
      .field("endpoints", &self.endpoints)
      .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
      .field("transport", &self.transport)
      .finish()
  }
}

impl<T> SyncHttpClient<T> {
  /// Constructs a client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      api_key: None,
      transport,
    }
  }

  /// Constructs a client targeting the official URLs of `environment` using `transport`.
  #[inline]
  pub fn official(environment: Environment, transport: T) -> Self {
    Self::new(Endpoints::for_environment(environment), transport)
  }

  /// Validates `options` and constructs a client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Attaches a `PF-API-KEY` API Config Key header unlocking elevated credit rate-limit tiers.
  #[must_use]
  #[inline]
  pub fn with_api_key(mut self, api_key: impl Into<String>) -> Self {
    self.api_key = Some(api_key.into());
    self
  }

  /// Attaches an optional `PF-API-KEY` API Config Key header.
  #[must_use]
  #[inline]
  pub fn with_opt_api_key(mut self, api_key: Option<String>) -> Self {
    self.api_key = api_key;
    self
  }

  /// Returns the validated Pacifica [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns the configured `PF-API-KEY` credential, if any.
  #[inline]
  pub fn api_key(&self) -> Option<&str> {
    self.api_key.as_deref()
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: SyncHttpTransport> SyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] synchronously and returns the raw response.
  pub fn send_encoded(
    &self,
    request: &EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request, self.api_key.as_deref())?;
    self.transport.send(raw).map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using the default JSON codec,
  /// returning the decoded body wrapped in an HTTP [`Response`] with status, version, and headers
  /// preserved. Call `into_body()` to unwrap the decoded value.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self.execute_with_codec(operation, &DefaultJsonCodec::default())
  }

  /// Encodes, transmits, and decodes a typed [`HttpOperation`] using a custom [`JsonCodec`],
  /// returning the decoded body wrapped in an HTTP [`Response`] with status, version, and headers
  /// preserved. Call `into_body()` to unwrap the decoded value.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let response = self.send_encoded(&encoded)?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }
}

/// Asynchronous Pacifica HTTP client backed by any [`AsyncHttpTransport`].
///
/// Any configured `PF-API-KEY` credential is redacted in `Debug` output.
#[derive(Clone)]
pub struct AsyncHttpClient<T> {
  endpoints: Endpoints,
  api_key: Option<String>,
  transport: T,
}

impl<T: fmt::Debug> fmt::Debug for AsyncHttpClient<T> {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("AsyncHttpClient")
      .field("endpoints", &self.endpoints)
      .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
      .field("transport", &self.transport)
      .finish()
  }
}

impl<T> AsyncHttpClient<T> {
  /// Constructs an async client targeting validated `endpoints` using `transport`.
  #[inline]
  pub const fn new(endpoints: Endpoints, transport: T) -> Self {
    Self {
      endpoints,
      api_key: None,
      transport,
    }
  }

  /// Constructs an async client targeting the official URLs of `environment` using `transport`.
  #[inline]
  pub fn official(environment: Environment, transport: T) -> Self {
    Self::new(Endpoints::for_environment(environment), transport)
  }

  /// Validates `options` and constructs an async client using `transport`.
  #[inline]
  pub fn from_endpoint_options(
    options: &EndpointOptions,
    transport: T,
  ) -> Result<Self, EndpointConfigError> {
    Ok(Self::new(options.resolve()?, transport))
  }

  /// Attaches a `PF-API-KEY` API Config Key header unlocking elevated credit rate-limit tiers.
  #[must_use]
  #[inline]
  pub fn with_api_key(mut self, api_key: impl Into<String>) -> Self {
    self.api_key = Some(api_key.into());
    self
  }

  /// Attaches an optional `PF-API-KEY` API Config Key header.
  #[must_use]
  #[inline]
  pub fn with_opt_api_key(mut self, api_key: Option<String>) -> Self {
    self.api_key = api_key;
    self
  }

  /// Returns the validated Pacifica [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns the configured `PF-API-KEY` credential, if any.
  #[inline]
  pub fn api_key(&self) -> Option<&str> {
    self.api_key.as_deref()
  }

  /// Returns a shared reference to the backing transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }
}

impl<T: AsyncHttpTransport> AsyncHttpClient<T> {
  /// Dispatches an already-encoded [`EncodedRequest`] asynchronously and returns the raw response.
  pub async fn send_encoded(
    &self,
    request: &EncodedRequest,
  ) -> Result<RawHttpResponse, HttpClientError<T::Error>> {
    let raw = build_raw_request(&self.endpoints, request, self.api_key.as_deref())?;
    self
      .transport
      .send(raw)
      .await
      .map_err(HttpClientError::Transport)
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using the default
  /// JSON codec, returning the decoded body wrapped in an HTTP [`Response`] with status, version,
  /// and headers preserved. Call `into_body()` to unwrap the decoded value.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute<Op: HttpOperation>(
    &self,
    operation: &Op,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    self
      .execute_with_codec(operation, &DefaultJsonCodec::default())
      .await
  }

  /// Encodes, transmits asynchronously, and decodes a typed [`HttpOperation`] using a custom
  /// [`JsonCodec`], returning the decoded body wrapped in an HTTP [`Response`] with status,
  /// version, and headers preserved. Call `into_body()` to unwrap the decoded value.
  #[cfg(feature = "serde")]
  #[cfg_attr(
    docsrs,
    doc(cfg(all(feature = "std", feature = "transport", feature = "serde")))
  )]
  pub async fn execute_with_codec<Op: HttpOperation, C: JsonCodec>(
    &self,
    operation: &Op,
    codec: &C,
  ) -> Result<Response<Op::Response>, HttpClientError<T::Error>> {
    let encoded = operation.encode(codec)?;
    let response = self.send_encoded(&encoded).await?;
    Ok(response.decode_with(|raw| operation.decode(raw.status_code(), raw.body(), codec))?)
  }
}

/// Blocking Pacifica HTTP client backed by [`tidecurl_transport::UreqTransport`].
#[cfg(feature = "ureq")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "ureq"))))]
pub type UreqHttpClient = SyncHttpClient<UreqTransport>;

#[cfg(feature = "ureq")]
impl UreqHttpClient {
  /// Creates a blocking `ureq` client targeting Pacifica Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Creates a blocking `ureq` client targeting Pacifica Testnet with default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_environment(Environment::Testnet)
  }

  /// Creates a blocking `ureq` client targeting `environment` with default transport settings.
  #[inline]
  pub fn for_environment(environment: Environment) -> Self {
    Self::official(environment, UreqTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `ureq` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = UreqTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}

/// Asynchronous Pacifica HTTP client backed by [`tidecurl_transport::ReqwestTransport`].
#[cfg(feature = "reqwest")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "std", feature = "reqwest"))))]
pub type ReqwestHttpClient = AsyncHttpClient<ReqwestTransport>;

#[cfg(feature = "reqwest")]
impl ReqwestHttpClient {
  /// Creates an async `reqwest` client targeting Pacifica Mainnet with default transport settings.
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Creates an async `reqwest` client targeting Pacifica Testnet with default transport settings.
  #[inline]
  pub fn testnet() -> Self {
    Self::for_environment(Environment::Testnet)
  }

  /// Creates an async `reqwest` client targeting `environment` with default transport settings.
  #[inline]
  pub fn for_environment(environment: Environment) -> Self {
    Self::official(environment, ReqwestTransport::new())
  }

  /// Validates both `endpoints` and `http` options and constructs a configured `reqwest` client.
  pub fn from_options(
    endpoints: &EndpointOptions,
    http: &HttpClientOptions,
  ) -> Result<Self, HttpClientError<core::convert::Infallible>> {
    let endpoints = endpoints.resolve()?;
    let transport = ReqwestTransport::from_options(http)?;
    Ok(Self::new(endpoints, transport))
  }
}
