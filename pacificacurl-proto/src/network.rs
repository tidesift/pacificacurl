//! Pacifica environments, logical service hosts, header constants, credit rate-limit defaults,
//! and WebSocket connection limits.

use vitrina::View;

/// Canonical Pacifica mainnet REST API base URL.
pub const MAINNET_REST_URL: &str = "https://api.pacifica.fi/api/v1";

/// Canonical Pacifica testnet REST API base URL.
pub const TESTNET_REST_URL: &str = "https://test-api.pacifica.fi/api/v1";

/// Canonical Pacifica mainnet WebSocket URL.
pub const MAINNET_WS_URL: &str = "wss://ws.pacifica.fi/ws";

/// Canonical Pacifica mainnet raw-DEFLATE compressed WebSocket URL.
pub const MAINNET_DEFLATE_WS_URL: &str = "wss://ws.pacifica.fi/ws?compress=deflate";

/// Canonical Pacifica testnet WebSocket URL.
pub const TESTNET_WS_URL: &str = "wss://test-ws.pacifica.fi/ws";

/// Canonical Pacifica testnet raw-DEFLATE compressed WebSocket URL.
pub const TESTNET_DEFLATE_WS_URL: &str = "wss://test-ws.pacifica.fi/ws?compress=deflate";

/// Optional API Config Key HTTP header unlocking elevated credit rate-limit tiers (`PF-API-KEY`).
pub const PF_API_KEY_HEADER: &str = "PF-API-KEY";

/// RFC structured rate-limit remaining/reset header (`ratelimit: "credits";r=990;t=33`).
pub const RATELIMIT_HEADER: &str = "ratelimit";

/// RFC structured rate-limit policy quota/window header (`ratelimit-policy: "credits";q=1000;w=60`).
pub const RATELIMIT_POLICY_HEADER: &str = "ratelimit-policy";

/// Standard HTTP `retry-after` backoff header emitted on HTTP `429` responses.
pub const RETRY_AFTER_HEADER: &str = "retry-after";

/// Query parameter enabling raw DEFLATE WebSocket compression (`compress=deflate`).
pub const WS_COMPRESS_DEFLATE_QUERY: &str = "compress=deflate";

/// Solana off-chain message prefix used by hardware wallets (`\xffsolana offchain`).
pub const SOLANA_OFFCHAIN_MESSAGE_PREFIX: &[u8] = b"\xffsolana offchain";

/// Default rolling credit window duration in milliseconds (`60_000` ms = 60 seconds).
pub const DEFAULT_RATE_LIMIT_WINDOW_MS: u64 = 60_000;

/// Default unidentified-IP rolling credit ceiling in deci-credits (`1_000` = `100.0` credits / 60 s).
pub const DEFAULT_UNIDENTIFIED_QUOTA_DECI_CREDITS: u32 = 1_000;

/// Default API Config Key Tier 1 credit ceiling in deci-credits (`3_000` = `300.0` credits / 60 s).
pub const DEFAULT_TIER1_QUOTA_DECI_CREDITS: u32 = 3_000;

/// Standard REST / WS operation credit cost in deci-credits (`10` = `1.0` credit).
pub const STANDARD_OP_COST_DECI_CREDITS: u64 = 10;

/// Order cancellation credit cost in deci-credits (`5` = `0.5` credits).
pub const CANCEL_OP_COST_DECI_CREDITS: u64 = 5;

/// Heavy GET endpoint credit cost with an API key (`40` = `4.0` credits max).
pub const HEAVY_GET_KEYED_COST_DECI_CREDITS: u64 = 40;

/// Heavy GET endpoint credit cost without an API key (`120` = `12.0` credits max).
pub const HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS: u64 = 120;

/// Server idle disconnect timeout on `/ws` in milliseconds (`60_000` ms).
pub const WS_IDLE_TIMEOUT_MS: u64 = 60_000;

/// Default client WebSocket ping cadence in milliseconds (`25_000` ms, safely under the 60 s idle timeout).
pub const DEFAULT_WS_PING_INTERVAL_MS: u64 = 25_000;

/// Default client WebSocket pong timeout in milliseconds (`15_000` ms).
pub const DEFAULT_WS_PONG_TIMEOUT_MS: u64 = 15_000;

/// Documented maximum concurrent WebSocket connections per IP (`255`).
pub const WS_MAX_CONNECTIONS_PER_IP: usize = 255;

/// Documented maximum subscriptions per WebSocket connection (`500`).
pub const WS_MAX_SUBSCRIPTIONS_PER_CONN: usize = 500;

/// Documented maximum distinct accounts per WebSocket connection (`500`).
pub const WS_MAX_ACCOUNTS_PER_CONN: usize = 500;

/// Documented maximum subscribe/unsubscribe control messages per minute per connection (`200`).
pub const WS_MAX_CONTROL_MSGS_PER_MIN: u32 = 200;

/// Target Pacifica deployment environment.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum Environment {
  /// Production Solana mainnet environment (`api.pacifica.fi` / `ws.pacifica.fi`).
  #[default]
  #[view(str = "mainnet")]
  Mainnet,
  /// Public testnet environment (`test-api.pacifica.fi` / `test-ws.pacifica.fi`).
  #[view(str = "testnet")]
  Testnet,
}

impl Environment {
  /// Returns the canonical REST API base URL for this environment.
  #[inline]
  pub const fn rest_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_REST_URL,
      Self::Testnet => TESTNET_REST_URL,
    }
  }

  /// Returns the canonical uncompressed WebSocket URL for this environment.
  #[inline]
  pub const fn ws_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_WS_URL,
      Self::Testnet => TESTNET_WS_URL,
    }
  }

  /// Returns the canonical raw-DEFLATE compressed WebSocket URL (`?compress=deflate`).
  #[inline]
  pub const fn deflate_ws_url(self) -> &'static str {
    match self {
      Self::Mainnet => MAINNET_DEFLATE_WS_URL,
      Self::Testnet => TESTNET_DEFLATE_WS_URL,
    }
  }
}

impl core::fmt::Display for Environment {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}

/// Logical Pacifica HTTP or WebSocket service host.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(view = copy, as_str(attrs(inline)), is(attrs(inline)))]
#[non_exhaustive]
pub enum EndpointHost {
  /// REST `/api/v1` host (`https://api.pacifica.fi/api/v1` or testnet).
  #[view(str = "rest")]
  Rest,
  /// Multiplexed WebSocket `/ws` host (`wss://ws.pacifica.fi/ws` or testnet).
  #[view(str = "ws")]
  Ws,
}

impl EndpointHost {
  /// Returns `true` if this host uses a WebSocket scheme (`ws://` / `wss://`).
  #[inline]
  pub const fn is_websocket(self) -> bool {
    matches!(self, Self::Ws)
  }

  /// Returns the canonical official base URL for `env`.
  #[inline]
  pub const fn default_url(self, env: Environment) -> &'static str {
    match self {
      Self::Rest => env.rest_url(),
      Self::Ws => env.ws_url(),
    }
  }
}

impl core::fmt::Display for EndpointHost {
  #[inline]
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.write_str(self.as_str())
  }
}
