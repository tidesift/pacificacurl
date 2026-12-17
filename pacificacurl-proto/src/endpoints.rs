//! Validated Pacifica Mainnet/Testnet REST and WebSocket endpoint configuration built on
//! `tidecurl_utils::ValidatedEndpoint`.

use std::string::String;

use pacificacurl_types::Utf8Bytes;
use tidecurl_utils::{ValidatedEndpoint, utf8_from_string};
use vitrina::View;

use crate::{
  error::{EndpointConfigError, EndpointUrlField},
  network::{EndpointHost, Environment, WS_COMPRESS_DEFLATE_QUERY},
};

fn validate_rest(raw: &str) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_http_base(raw)
    .map_err(|reason| EndpointConfigError::new(EndpointUrlField::Rest, reason))
}

fn validate_ws(raw: &str) -> Result<ValidatedEndpoint, EndpointConfigError> {
  ValidatedEndpoint::parse_ws(raw)
    .map_err(|reason| EndpointConfigError::new(EndpointUrlField::Ws, reason))
}

/// Optional URL and compression overrides used to construct [`Endpoints`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(get(attrs(inline)))]
pub struct EndpointOptions {
  /// Target Pacifica environment (`Mainnet` or `Testnet`).
  #[view(get(const), with(attrs(inline)))]
  environment: Environment,
  /// Optional override for the REST `/api/v1` base URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  rest_url: Option<String>,
  /// Optional override for the multiplexed WebSocket `/ws` URL.
  #[view(option, skip(ref, ref_mut), with(into, attrs(inline)))]
  ws_url: Option<String>,
  /// Enable `?compress=deflate` raw-DEFLATE WebSocket stream negotiation.
  #[view(get(const), with(attrs(inline)))]
  compress_deflate: bool,
}

impl Default for EndpointOptions {
  #[inline]
  fn default() -> Self {
    Self::official(Environment::Mainnet)
  }
}

impl EndpointOptions {
  /// Creates options targeting canonical Pacifica URLs for `environment`.
  #[inline]
  pub const fn official(environment: Environment) -> Self {
    Self {
      environment,
      rest_url: None,
      ws_url: None,
      compress_deflate: false,
    }
  }

  /// Validates all overrides and constructs resolved [`Endpoints`].
  #[inline]
  pub fn resolve(&self) -> Result<Endpoints, EndpointConfigError> {
    Endpoints::from_options(self)
  }
}

/// Validated base URLs for Pacifica REST (`/api/v1`) and multiplexed WebSocket (`/ws`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Endpoints {
  environment: Environment,
  rest: ValidatedEndpoint,
  ws: ValidatedEndpoint,
  compress_deflate: bool,
}

impl Endpoints {
  /// Returns canonical Pacifica mainnet endpoints (uncompressed WebSocket).
  #[inline]
  pub fn mainnet() -> Self {
    Self::for_environment(Environment::Mainnet)
  }

  /// Returns canonical Pacifica testnet endpoints (uncompressed WebSocket).
  #[inline]
  pub fn testnet() -> Self {
    Self::for_environment(Environment::Testnet)
  }

  /// Returns canonical Pacifica endpoints for `environment`.
  pub fn for_environment(environment: Environment) -> Self {
    Self {
      environment,
      rest: ValidatedEndpoint::parse_http_base(environment.rest_url())
        .expect("canonical Pacifica REST URL is valid"),
      ws: ValidatedEndpoint::parse_ws(environment.ws_url())
        .expect("canonical Pacifica WS URL is valid"),
      compress_deflate: false,
    }
  }

  /// Validates and constructs [`Endpoints`] from [`EndpointOptions`].
  pub fn from_options(options: &EndpointOptions) -> Result<Self, EndpointConfigError> {
    let environment = options.environment();
    let rest = match options.rest_url() {
      Some(url) => validate_rest(url)?,
      None => validate_rest(environment.rest_url())?,
    };
    let ws = match options.ws_url() {
      Some(url) => validate_ws(url)?,
      None => validate_ws(environment.ws_url())?,
    };
    Ok(Self {
      environment,
      rest,
      ws,
      compress_deflate: options.compress_deflate(),
    })
  }

  /// Returns the target [`Environment`].
  #[inline]
  pub const fn environment(&self) -> Environment {
    self.environment
  }

  /// Returns `true` if `?compress=deflate` raw-DEFLATE WebSocket compression is enabled.
  #[inline]
  pub const fn compress_deflate(&self) -> bool {
    self.compress_deflate
  }

  /// Returns the validated endpoint for `host`.
  #[inline]
  pub const fn endpoint_for(&self, host: EndpointHost) -> &ValidatedEndpoint {
    match host {
      EndpointHost::Rest => &self.rest,
      EndpointHost::Ws => &self.ws,
    }
  }

  /// Returns the normalized base URL string for `host`.
  #[inline]
  pub fn base_url_for(&self, host: EndpointHost) -> &str {
    self.endpoint_for(host).as_str()
  }

  /// Joins the validated REST base URL with a relative `path_and_query`.
  #[inline]
  pub fn resolve_rest_url(&self, path_and_query: &str) -> Utf8Bytes {
    self.rest.join_path_and_query(path_and_query)
  }

  /// Returns the resolved WebSocket dial URL, appending `?compress=deflate` when enabled.
  pub fn ws_connect_url(&self) -> Utf8Bytes {
    let base = self.ws.as_str();
    if !self.compress_deflate || base.contains(WS_COMPRESS_DEFLATE_QUERY) {
      return Utf8Bytes::copy_from_str(base);
    }
    let sep = if base.contains('?') { '&' } else { '?' };
    let mut out = String::with_capacity(base.len() + 1 + WS_COMPRESS_DEFLATE_QUERY.len());
    out.push_str(base);
    out.push(sep);
    out.push_str(WS_COMPRESS_DEFLATE_QUERY);
    utf8_from_string(out)
  }
}

impl Default for Endpoints {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}
