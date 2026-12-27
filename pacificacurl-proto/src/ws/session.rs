//! Transport-blind multiplexed Pacifica WebSocket (`/ws`) session state machine built on
//! `tidecurl_utils`.

// `packvec::Utf8Bytes` has immutable `Eq`/`Ord`/`Hash`; its internal `UnsafeCell` is layout-only.
#![allow(clippy::mutable_key_type)]

use std::{
  boxed::Box,
  collections::{BTreeMap, VecDeque},
  string::String,
  vec::Vec,
};

use pacificacurl_types::{
  LastId, Symbol, Utf8Bytes,
  ws::{
    RateLimitState, WsActionResponse, WsMessage, WsRequest, WsSubscribeSource, WsTradingRequest,
  },
};
use tidecurl_utils::{
  HeartbeatAction, HeartbeatConfig, HeartbeatTracker, JsonCodec, SubscriptionSet,
  http::trim_ascii_whitespace, utf8_from_string,
};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError, WsProtocolError},
  network::WS_MAX_SUBSCRIPTIONS_PER_CONN,
  rate_limit::CreditBudget,
};

const PING_FRAME: &str = r#"{"method":"ping"}"#;

/// Outbound transport action emitted by [`WsSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsOutbound {
  /// Send a UTF-8 JSON text frame (`subscribe`, `unsubscribe`, `{"method":"ping"}`, or trading RPC).
  SendText(Utf8Bytes),
  /// Send a WebSocket protocol Pong frame echoing the server's transport Ping payload.
  SendPong(Vec<u8>),
  /// Close the current transport socket and reconnect (pong timeout).
  Reconnect,
}

/// Configuration for [`WsSession`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(
  view = copy,
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct WsSessionConfig {
  /// Application `{"method":"ping"}` / `{"channel":"pong"}` heartbeat timing (defaults to 20 s
  /// ping / 10 s timeout, safely within Pacifica's 60 s idle disconnect window).
  #[view(new(init(value = HeartbeatConfig::new())))]
  heartbeat: HeartbeatConfig,
  /// Maximum active subscriptions permitted on a single connection (defaults to `500`).
  #[view(new(init(value = WS_MAX_SUBSCRIPTIONS_PER_CONN)))]
  max_subscriptions: usize,
}

impl Default for WsSessionConfig {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Inbound protocol event emitted by [`WsSession`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsSessionEvent {
  /// Transport connected and desired subscriptions queued for replay.
  Connected,
  /// Transport disconnected; desired subscriptions retained for replay on reconnect.
  Disconnected,
  /// Server confirmed subscription to a public or private source.
  Subscribed(WsSubscribeSource),
  /// Server confirmed unsubscription from a source.
  Unsubscribed(WsSubscribeSource),
  /// Server replied to an application `{"method":"ping"}` with `{"channel":"pong"}`.
  Pong,
  /// Per-symbol `li` (`LastId`) moved backward relative to the highest seen value on this stream.
  LastIdRegression {
    /// Affected market symbol.
    symbol: Symbol,
    /// Previous highest `LastId` observed for `symbol`.
    previous: LastId,
    /// Lower `LastId` observed on the incoming message.
    received: LastId,
  },
  /// Decoded market data or private account push frame.
  Push(Box<WsMessage>),
  /// Successful (`code == 200`) trading RPC response (carrying optional `rl` credit telemetry).
  ActionOk(Box<WsActionResponse>),
}

/// Deterministic, clock-free Sans-I/O session state machine for Pacifica's multiplexed `/ws`
/// endpoint (covering public streams, private account streams, 60 s JSON `ping`/`pong` keepalive,
/// per-symbol `li` ordering checks, reconnect subscription replay, and low-latency trading RPCs).
#[derive(Debug, Clone)]
pub struct WsSession {
  config: WsSessionConfig,
  connected: bool,
  heartbeat: HeartbeatTracker,
  subscriptions: SubscriptionSet<WsSubscribeSource>,
  last_ids: BTreeMap<Symbol, LastId>,
  last_rate_limit: Option<RateLimitState>,
  outbound: VecDeque<WsOutbound>,
  events: VecDeque<WsSessionEvent>,
}

impl WsSession {
  /// Creates a new disconnected [`WsSession`] with `config`.
  #[inline]
  pub const fn new(config: WsSessionConfig) -> Self {
    Self {
      config,
      connected: false,
      heartbeat: HeartbeatTracker::new(config.heartbeat(), 0),
      subscriptions: SubscriptionSet::new(),
      last_ids: BTreeMap::new(),
      last_rate_limit: None,
      outbound: VecDeque::new(),
      events: VecDeque::new(),
    }
  }

  /// Returns the active [`WsSessionConfig`].
  #[inline]
  pub const fn config(&self) -> WsSessionConfig {
    self.config
  }

  /// Returns `true` when the transport is marked connected.
  #[inline]
  pub const fn is_connected(&self) -> bool {
    self.connected
  }

  /// Returns all desired subscriptions (retained across disconnects for automatic replay).
  #[inline]
  pub fn desired_subscriptions(&self) -> &[WsSubscribeSource] {
    self.subscriptions.desired()
  }

  /// Returns subscriptions confirmed by a server `subscribe` acknowledgement on this connection.
  #[inline]
  pub fn confirmed_subscriptions(&self) -> &[WsSubscribeSource] {
    self.subscriptions.confirmed()
  }

  /// Returns the highest observed `li` (`LastId`) for `symbol` on this connection, if any.
  #[inline]
  pub fn last_id(&self, symbol: &Symbol) -> Option<LastId> {
    self.last_ids.get(symbol).copied()
  }

  /// Returns the most recent WebSocket trading RPC `rl` credit telemetry received, if any.
  #[inline]
  pub const fn last_rate_limit(&self) -> Option<RateLimitState> {
    self.last_rate_limit
  }

  /// Pops the next outbound transport action, if any.
  #[inline]
  pub fn poll_outbound(&mut self) -> Option<WsOutbound> {
    self.outbound.pop_front()
  }

  /// Pops the next decoded inbound protocol event, if any.
  #[inline]
  pub fn poll_event(&mut self) -> Option<WsSessionEvent> {
    self.events.pop_front()
  }

  fn enqueue_request<C: JsonCodec>(
    &mut self,
    req: &WsRequest,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    let bytes = codec.encode_vec(req).map_err(EncodeError::from)?;
    let text = String::from_utf8(bytes)
      .map_err(|_| DecodeError::InvalidUtf8(Utf8Bytes::from_static("non-UTF-8 WS frame")))?;
    self
      .outbound
      .push_back(WsOutbound::SendText(utf8_from_string(text)));
    Ok(())
  }

  /// Marks the WebSocket transport connected at `now_ms` and replays all desired subscriptions.
  pub fn on_connected<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.outbound.clear();
    self.connected = true;
    self.heartbeat.reset(now_ms);
    self.subscriptions.on_disconnected();
    self.last_ids.clear();
    self.events.push_back(WsSessionEvent::Connected);

    let desired: Vec<WsSubscribeSource> = self.subscriptions.desired().to_vec();
    for source in desired {
      self.enqueue_request(&WsRequest::Subscribe(source), codec)?;
    }
    Ok(())
  }

  /// Marks the WebSocket transport disconnected, clearing connection-local `li` and confirmed state
  /// while retaining desired subscriptions for reconnect replay.
  pub fn on_disconnected(&mut self) {
    self.outbound.clear();
    if !self.connected {
      return;
    }
    self.connected = false;
    self.subscriptions.on_disconnected();
    self.last_ids.clear();
    self.events.push_back(WsSessionEvent::Disconnected);
  }

  /// Registers `source` as desired and sends `{"method":"subscribe","params":...}` when connected.
  ///
  /// Returns `Ok(true)` if a new subscription was added (and queued when connected), or `Ok(false)`
  /// if already desired. Rejects with [`WsProtocolError::SubscriptionLimitExceeded`] once
  /// `config.max_subscriptions()` is reached.
  pub fn subscribe<C: JsonCodec>(
    &mut self,
    source: WsSubscribeSource,
    codec: &C,
  ) -> Result<bool, WsProtocolError> {
    if self.subscriptions.is_desired(&source) {
      return Ok(false);
    }
    if self.subscriptions.desired().len() >= self.config.max_subscriptions() {
      return Err(WsProtocolError::SubscriptionLimitExceeded {
        max: self.config.max_subscriptions(),
      });
    }
    self.subscriptions.add_desired(source.clone());
    if self.connected {
      self.enqueue_request(&WsRequest::Subscribe(source), codec)?;
    }
    Ok(true)
  }

  /// Removes `source` from desired subscriptions and sends `{"method":"unsubscribe","params":...}`
  /// when connected.
  pub fn unsubscribe<C: JsonCodec>(
    &mut self,
    source: &WsSubscribeSource,
    codec: &C,
  ) -> Result<bool, WsProtocolError> {
    if self.subscriptions.remove_desired(source).is_none() {
      return Ok(false);
    }
    if self.connected {
      self.enqueue_request(&WsRequest::Unsubscribe(source.clone()), codec)?;
    }
    Ok(true)
  }

  /// Encodes and queues a signed low-latency WebSocket trading RPC (`create_order`,
  /// `create_market_order`, `edit_order`, `cancel_order`, `cancel_all_orders`, or `batch_order`).
  pub fn send_action<C: JsonCodec>(
    &mut self,
    request: WsTradingRequest,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    if !self.connected {
      return Err(WsProtocolError::NotConnected);
    }
    self.enqueue_request(&WsRequest::Action(Box::new(request)), codec)
  }

  fn record_last_id(&mut self, symbol: &Symbol, li: LastId) {
    if let Some(&prev) = self.last_ids.get(symbol)
      && li < prev
    {
      self.events.push_back(WsSessionEvent::LastIdRegression {
        symbol: symbol.clone(),
        previous: prev,
        received: li,
      });
      return;
    }
    self.last_ids.insert(symbol.clone(), li);
  }

  /// Processes an inbound UTF-8 JSON text frame received at `now_ms`, optionally syncing `rl`
  /// rate-limit telemetry into `budget`.
  pub fn on_text_frame<C: JsonCodec>(
    &mut self,
    now_ms: u64,
    text: &str,
    budget: Option<&mut CreditBudget>,
    codec: &C,
  ) -> Result<(), WsProtocolError> {
    self.heartbeat.on_activity(now_ms);
    let trimmed = trim_ascii_whitespace(text.as_bytes());
    if trimmed.is_empty() {
      return Ok(());
    }
    let msg: WsMessage = codec.decode_slice(trimmed).map_err(DecodeError::from)?;
    match msg {
      WsMessage::SubscribeAck(src) => {
        self.subscriptions.mark_confirmed(src.clone());
        self.events.push_back(WsSessionEvent::Subscribed(src));
      }
      WsMessage::UnsubscribeAck(src) => {
        self.subscriptions.mark_unconfirmed(&src);
        self.events.push_back(WsSessionEvent::Unsubscribed(src));
      }
      WsMessage::Pong => {
        self.events.push_back(WsSessionEvent::Pong);
      }
      WsMessage::ActionResponse(resp) => {
        if let Some(rl) = resp.rate_limit() {
          self.last_rate_limit = Some(rl);
          if let Some(b) = budget {
            b.sync_from_ws_state(now_ms, &rl);
          }
        }
        if !resp.is_ok() {
          return Err(WsProtocolError::ServerError(resp));
        }
        self.events.push_back(WsSessionEvent::ActionOk(resp));
      }
      WsMessage::Book(book) => {
        if let Some(li) = book.last_id() {
          self.record_last_id(book.symbol(), li);
        }
        self
          .events
          .push_back(WsSessionEvent::Push(Box::new(WsMessage::Book(book))));
      }
      WsMessage::Bbo(bbo) => {
        self.record_last_id(bbo.symbol(), bbo.last_id());
        self
          .events
          .push_back(WsSessionEvent::Push(Box::new(WsMessage::Bbo(bbo))));
      }
      WsMessage::Trades(trades) => {
        for trade in trades.iter() {
          self.record_last_id(trade.symbol(), trade.last_id());
        }
        self
          .events
          .push_back(WsSessionEvent::Push(Box::new(WsMessage::Trades(trades))));
      }
      other => {
        self.events.push_back(WsSessionEvent::Push(Box::new(other)));
      }
    }
    Ok(())
  }

  /// Processes an inbound WebSocket transport Ping frame at `now_ms`, queuing a matching Pong.
  pub fn on_ping(&mut self, now_ms: u64, payload: &[u8]) {
    self.heartbeat.on_activity(now_ms);
    self
      .outbound
      .push_back(WsOutbound::SendPong(payload.to_vec()));
  }

  /// Processes an inbound WebSocket transport Pong frame at `now_ms`.
  #[inline]
  pub fn on_pong(&mut self, now_ms: u64) {
    self.heartbeat.on_activity(now_ms);
  }

  /// Advances keepalive timers at `now_ms`, emitting `{"method":"ping"}` or `Reconnect`.
  pub fn on_tick(&mut self, now_ms: u64) {
    if !self.connected {
      return;
    }
    match self.heartbeat.tick(now_ms) {
      HeartbeatAction::None => {}
      HeartbeatAction::SendPing => self
        .outbound
        .push_back(WsOutbound::SendText(Utf8Bytes::from_static(PING_FRAME))),
      HeartbeatAction::Reconnect => {
        self.outbound.clear();
        self.outbound.push_back(WsOutbound::Reconnect);
      }
    }
  }
}
