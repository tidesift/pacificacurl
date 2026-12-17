//! Transport-blind multiplexed Pacifica WebSocket (`/ws`) session state machine and deterministic
//! L2 order book state.

/// Deterministic L2 order book state with monotonic `LastId` (`li`) tracking.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub mod book;
/// Sans-I/O multiplexed WebSocket session (`/ws`) with 60 s `ping`/`pong` keepalive, subscription
/// replay, `li` ordering checks, and low-latency trading RPC dispatch.
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub mod session;

pub use tidecurl_utils::{HeartbeatAction, HeartbeatConfig, HeartbeatTracker};

#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
pub use book::{BookApplyOutcome, L2BookState};
#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "serde", any(feature = "std", feature = "alloc"))))
)]
pub use session::{WsOutbound, WsSession, WsSessionConfig, WsSessionEvent};
