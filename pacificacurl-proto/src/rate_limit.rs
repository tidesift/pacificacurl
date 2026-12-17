//! Pacifica RFC `ratelimit`/`ratelimit-policy` header parser and deterministic `DeciCredits`
//! sliding-window rate-limit budget built on `tidecurl_utils::SlidingWindowBudget`.

use core::time::Duration;

use pacificacurl_types::DeciCredits;
#[cfg(any(feature = "std", feature = "alloc"))]
use pacificacurl_types::ws::RateLimitState;
use tidecurl_utils::parse_retry_after_secs;
#[cfg(any(feature = "std", feature = "alloc"))]
use tidecurl_utils::{SlidingWindowBudget, SlidingWindowConfig};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::network::{
  DEFAULT_RATE_LIMIT_WINDOW_MS, DEFAULT_TIER1_QUOTA_DECI_CREDITS,
  DEFAULT_UNIDENTIFIED_QUOTA_DECI_CREDITS,
};
use crate::network::{RATELIMIT_HEADER, RATELIMIT_POLICY_HEADER, RETRY_AFTER_HEADER};

fn parse_structured_u64(header: &str, param_key: &str) -> Option<u64> {
  for segment in header.split(';') {
    let trimmed = segment.trim();
    if let Some((k, v)) = trimmed.split_once('=')
      && k.trim().eq_ignore_ascii_case(param_key)
    {
      return v.trim().parse::<u64>().ok();
    }
  }
  None
}

/// Parsed Pacifica RFC `ratelimit` (`"credits";r=990;t=33`), `ratelimit-policy`
/// (`"credits";q=1000;w=60`), and `retry-after` headers.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, get(const, attrs(inline)))]
pub struct PacificaRateLimitHeaders {
  /// Remaining rolling-window credits scaled by `10x` (`r=` in `ratelimit`).
  remaining: Option<DeciCredits>,
  /// Seconds until window reset (`t=` in `ratelimit`).
  reset_secs: Option<u64>,
  /// Rolling-window credit quota scaled by `10x` (`q=` in `ratelimit-policy`).
  quota: Option<DeciCredits>,
  /// Rolling window duration in seconds (`w=` in `ratelimit-policy`).
  window_secs: Option<u64>,
  /// Optional retry-after backoff duration emitted on HTTP `429` responses.
  retry_after: Option<Duration>,
}

impl PacificaRateLimitHeaders {
  /// Parses Pacifica rate-limit headers from any `(name, value)` iterator using ASCII
  /// case-insensitive header name matching.
  pub fn parse<I, K, V>(headers: I) -> Self
  where
    I: IntoIterator<Item = (K, V)>,
    K: AsRef<str>,
    V: AsRef<str>,
  {
    let mut out = Self::default();
    for (name, value) in headers {
      let key = name.as_ref();
      let val = value.as_ref().trim();
      if key.eq_ignore_ascii_case(RATELIMIT_HEADER) {
        out.remaining = parse_structured_u64(val, "r").map(DeciCredits::new);
        out.reset_secs = parse_structured_u64(val, "t");
      } else if key.eq_ignore_ascii_case(RATELIMIT_POLICY_HEADER) {
        out.quota = parse_structured_u64(val, "q").map(DeciCredits::new);
        out.window_secs = parse_structured_u64(val, "w");
      } else if key.eq_ignore_ascii_case(RETRY_AFTER_HEADER) {
        out.retry_after = parse_retry_after_secs(val);
      }
    }
    out
  }
}

/// Deterministic sliding-window credit budget operating natively in [`DeciCredits`] (`10x` scale
/// so `0.5`-credit cancels are accounted as exact weight `5`).
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreditBudget {
  inner: SlidingWindowBudget,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl CreditBudget {
  /// Creates a [`CreditBudget`] with a custom [`SlidingWindowConfig`] (weights in deci-credits).
  #[inline]
  pub const fn new(config: SlidingWindowConfig) -> Self {
    Self {
      inner: SlidingWindowBudget::new(config),
    }
  }

  /// Creates the default unidentified-IP credit budget (`1_000` deci-credits = `100.0` credits / 60 s).
  #[inline]
  pub const fn unidentified_default() -> Self {
    Self::new(SlidingWindowConfig::new(
      DEFAULT_UNIDENTIFIED_QUOTA_DECI_CREDITS,
      DEFAULT_RATE_LIMIT_WINDOW_MS,
    ))
  }

  /// Creates the API Config Key Tier 1 credit budget (`3_000` deci-credits = `300.0` credits / 60 s).
  #[inline]
  pub const fn tier1_default() -> Self {
    Self::new(SlidingWindowConfig::new(
      DEFAULT_TIER1_QUOTA_DECI_CREDITS,
      DEFAULT_RATE_LIMIT_WINDOW_MS,
    ))
  }

  /// Returns the active [`SlidingWindowConfig`].
  #[inline]
  pub const fn config(&self) -> SlidingWindowConfig {
    self.inner.config()
  }

  /// Returns currently consumed credits in the active window at `now_ms`.
  #[inline]
  pub fn used(&mut self, now_ms: u64) -> DeciCredits {
    DeciCredits::new(u64::from(self.inner.used(now_ms)))
  }

  /// Returns remaining available credits at `now_ms`.
  #[inline]
  pub fn remaining(&mut self, now_ms: u64) -> DeciCredits {
    DeciCredits::new(u64::from(self.inner.remaining(now_ms)))
  }

  /// Returns `true` if `cost` can be acquired immediately at `now_ms`.
  #[inline]
  pub fn can_acquire(&mut self, now_ms: u64, cost: DeciCredits) -> bool {
    let weight = u32::try_from(cost.get()).unwrap_or(u32::MAX);
    self.inner.can_acquire(now_ms, weight)
  }

  /// Returns `None` if `cost` is immediately available at `now_ms`, or `Some(wait)` otherwise.
  #[inline]
  pub fn retry_after(&mut self, now_ms: u64, cost: DeciCredits) -> Option<Duration> {
    let weight = u32::try_from(cost.get()).unwrap_or(u32::MAX);
    self.inner.retry_after(now_ms, weight)
  }

  /// Attempts to consume `cost` deci-credits at `now_ms`.
  #[inline]
  pub fn try_acquire(&mut self, now_ms: u64, cost: DeciCredits) -> Result<(), Duration> {
    let weight = u32::try_from(cost.get()).unwrap_or(u32::MAX);
    self.inner.try_acquire(now_ms, weight)
  }

  /// Reconciles local credit accounting with authoritative HTTP `ratelimit` / `ratelimit-policy` /
  /// `retry-after` headers at `now_ms`.
  pub fn sync_from_headers(&mut self, now_ms: u64, headers: &PacificaRateLimitHeaders) {
    if let Some(quota) = headers.quota()
      && let Ok(max_w) = u32::try_from(quota.get())
      && max_w > 0
    {
      self.inner.set_max_weight(max_w);
    }
    if let Some(retry) = headers.retry_after() {
      self.inner.block_for_secs(now_ms, retry.as_secs());
    }
    if let Some(remaining) = headers.remaining() {
      let rem_u32 = u32::try_from(remaining.get()).unwrap_or(u32::MAX);
      let reset_epoch_ms = headers
        .reset_secs()
        .map(|secs| now_ms.saturating_add(secs.saturating_mul(1_000)));
      self
        .inner
        .reconcile_server_remaining(now_ms, rem_u32, reset_epoch_ms);
    }
  }

  /// Reconciles local credit accounting with authoritative WebSocket `rl` telemetry at `now_ms`.
  pub fn sync_from_ws_state(&mut self, now_ms: u64, state: &RateLimitState) {
    if let Ok(max_w) = u32::try_from(state.quota().get())
      && max_w > 0
    {
      self.inner.set_max_weight(max_w);
    }
    let rem_u32 = u32::try_from(state.remaining().get()).unwrap_or(u32::MAX);
    let reset_epoch_ms = Some(now_ms.saturating_add(state.reset_time()));
    self
      .inner
      .reconcile_server_remaining(now_ms, rem_u32, reset_epoch_ms);
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Default for CreditBudget {
  #[inline]
  fn default() -> Self {
    Self::unidentified_default()
  }
}
