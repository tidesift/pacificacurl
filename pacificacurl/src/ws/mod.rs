//! Synchronous and asynchronous WebSocket clients for Pacifica's multiplexed `/ws` API built on
//! [`tidecurl_transport`] and [`pacificacurl_proto::ws`].

use core::{fmt, time::Duration};
use std::time::Instant;

use pacificacurl_proto::{
  CreditBudget, DecodeError, DefaultJsonCodec, EndpointConfigError, EndpointOptions, Endpoints,
  Environment, JsonCodec, WsOutbound, WsProtocolError, WsSession, WsSessionConfig, WsSessionEvent,
  network::PF_API_KEY_HEADER, ws::HeartbeatConfig,
};
use pacificacurl_types::{
  Utf8Bytes,
  ws::{WsSubscribeSource, WsTradingRequest},
};
use tidecurl_transport::{
  AsyncWsConnector, AsyncWsTransport, ResolvedWsConnectOptions, SyncWsConnector, SyncWsTransport,
  WsConnectOptions, WsFrame, WsOptionsError,
};
#[cfg(feature = "tokio-tungstenite")]
use tidecurl_transport::{TokioTungsteniteConnector, TokioTungsteniteTransport};
#[cfg(feature = "tungstenite")]
use tidecurl_transport::{TungsteniteConnector, TungsteniteTransport};
use vitrina::View;

/// Error returned by [`SyncWsClient`] and [`AsyncWsClient`].
#[derive(Debug, thiserror::Error, View)]
#[view(is(attrs(inline)))]
#[non_exhaustive]
pub enum WsClientError<E> {
  /// Pacifica endpoint configuration validation failed.
  #[error("invalid Pacifica endpoint configuration: {0}")]
  EndpointConfig(#[from] EndpointConfigError),

  /// WebSocket connection option validation failed.
  #[error("invalid WebSocket connection options: {0}")]
  Options(#[from] WsOptionsError),

  /// Pacifica WebSocket protocol state, encoding, decoding, or server RPC error.
  #[error("Pacifica WebSocket protocol error: {0}")]
  Protocol(#[from] WsProtocolError),

  /// The backing WebSocket transport failed.
  #[error("WebSocket transport failed: {0}")]
  Transport(#[source] E),

  /// Keepalive pong timeout elapsed; the caller should close and reconnect.
  #[error("WebSocket keepalive pong timeout; reconnect required")]
  HeartbeatTimeout,

  /// The WebSocket stream closed cleanly or reached EOF.
  #[error("WebSocket connection closed")]
  Closed,
}

/// Configuration bundle for connecting a [`SyncWsClient`] or [`AsyncWsClient`] to Pacifica `/ws`.
///
/// Redacts any configured `PF-API-KEY` credential in `Debug` output.
#[derive(Clone, PartialEq, Eq)]
pub struct WsClientOptions {
  endpoints: EndpointOptions,
  connect: WsConnectOptions,
  session: WsSessionConfig,
  api_key: Option<String>,
}

impl fmt::Debug for WsClientOptions {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("WsClientOptions")
      .field("endpoints", &self.endpoints)
      .field("connect", &self.connect)
      .field("session", &self.session)
      .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
      .finish()
  }
}

impl Default for WsClientOptions {
  #[inline]
  fn default() -> Self {
    Self::mainnet()
  }
}

impl WsClientOptions {
  /// Creates WebSocket client options targeting Pacifica Mainnet.
  #[inline]
  pub fn mainnet() -> Self {
    Self::official(Environment::Mainnet)
  }

  /// Creates WebSocket client options targeting Pacifica Testnet.
  #[inline]
  pub fn testnet() -> Self {
    Self::official(Environment::Testnet)
  }

  /// Creates WebSocket client options targeting `environment`.
  #[inline]
  pub fn official(environment: Environment) -> Self {
    Self {
      endpoints: EndpointOptions::official(environment),
      connect: WsConnectOptions::new(environment.ws_url()),
      session: WsSessionConfig::default(),
      api_key: None,
    }
  }

  /// Replaces the endpoint configuration options.
  #[must_use]
  #[inline]
  pub fn with_endpoints(mut self, endpoints: EndpointOptions) -> Self {
    self.endpoints = endpoints;
    self
  }

  /// Replaces the underlying [`WsConnectOptions`] (timeouts, handshake headers, reconnect policy).
  ///
  /// The target URL on `connect` is overwritten during [`resolve`](Self::resolve) with the
  /// resolved Pacifica `/ws` URL (including `?compress=deflate` when enabled), and any configured
  /// `PF-API-KEY` header is attached as a sensitive handshake header.
  #[must_use]
  #[inline]
  pub fn with_connect_options(mut self, connect: WsConnectOptions) -> Self {
    self.connect = connect;
    self
  }

  /// Replaces the Sans-I/O [`WsSessionConfig`].
  #[must_use]
  #[inline]
  pub const fn with_session_config(mut self, session: WsSessionConfig) -> Self {
    self.session = session;
    self
  }

  /// Toggles `?compress=deflate` raw-DEFLATE query negotiation on the endpoint URL.
  ///
  /// Note that [`SyncWsClient`] and [`AsyncWsClient`] decode binary frames as UTF-8; callers
  /// enabling raw-DEFLATE compression should pair it with a decompressing transport adapter.
  #[must_use]
  #[inline]
  pub fn with_compress_deflate(mut self, enabled: bool) -> Self {
    self.endpoints = self.endpoints.with_compress_deflate(enabled);
    self
  }

  /// Attaches a `PF-API-KEY` API Config Key handshake header for elevated rate-limit tiers.
  #[must_use]
  #[inline]
  pub fn with_api_key(mut self, api_key: impl Into<String>) -> Self {
    self.api_key = Some(api_key.into());
    self
  }

  /// Attaches an optional `PF-API-KEY` API Config Key handshake header.
  #[must_use]
  #[inline]
  pub fn with_opt_api_key(mut self, api_key: Option<String>) -> Self {
    self.api_key = api_key;
    self
  }

  /// Returns the endpoint options.
  #[inline]
  pub const fn endpoints(&self) -> &EndpointOptions {
    &self.endpoints
  }

  /// Returns the transport connection options.
  #[inline]
  pub const fn connect_options(&self) -> &WsConnectOptions {
    &self.connect
  }

  /// Returns the Sans-I/O session configuration.
  #[inline]
  pub const fn session_config(&self) -> WsSessionConfig {
    self.session
  }

  /// Returns the configured `PF-API-KEY` credential, if any.
  #[inline]
  pub fn api_key(&self) -> Option<&str> {
    self.api_key.as_deref()
  }

  /// Validates endpoints and transport connection options into resolved descriptors.
  pub fn resolve(
    &self,
  ) -> Result<
    (Endpoints, ResolvedWsConnectOptions, WsSessionConfig),
    WsClientError<core::convert::Infallible>,
  > {
    resolve_connect_parts(self)
  }
}

fn resolve_connect_parts<E>(
  options: &WsClientOptions,
) -> Result<(Endpoints, ResolvedWsConnectOptions, WsSessionConfig), WsClientError<E>> {
  let endpoints = options.endpoints.resolve()?;
  let url = endpoints.ws_connect_url();
  let mut connect = options.connect.clone().with_url(url.as_str());
  if let Some(ref key) = options.api_key {
    connect = connect.try_with_sensitive_header(PF_API_KEY_HEADER, key.as_str())?;
  }
  let resolved = connect.resolve()?;
  Ok((endpoints, resolved, options.session))
}

fn elapsed_ms(started_at: Instant) -> u64 {
  u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn text_from_bytes(bytes: Vec<u8>) -> Result<String, WsProtocolError> {
  String::from_utf8(bytes).map_err(|_| {
    WsProtocolError::Decode(DecodeError::InvalidUtf8(Utf8Bytes::from_static(
      "non-UTF-8 WebSocket frame",
    )))
  })
}

/// Mirrors `WsSession`'s internal `HeartbeatTracker` deadlines so clients can bound transport read
/// timeouts without polling busy-loops.
#[derive(Debug, Copy, Clone)]
struct HeartbeatClock {
  last_activity_ms: u64,
  awaiting_pong_since_ms: Option<u64>,
}

impl HeartbeatClock {
  const fn new() -> Self {
    Self {
      last_activity_ms: 0,
      awaiting_pong_since_ms: None,
    }
  }

  const fn record_activity(&mut self, now_ms: u64) {
    self.last_activity_ms = now_ms;
    self.awaiting_pong_since_ms = None;
  }

  const fn on_tick(&mut self, now_ms: u64, hb: HeartbeatConfig) {
    if let Some(sent_at) = self.awaiting_pong_since_ms {
      if now_ms.saturating_sub(sent_at) >= hb.pong_timeout_ms() {
        self.awaiting_pong_since_ms = None;
      }
    } else if hb.ping_interval_ms() > 0
      && now_ms.saturating_sub(self.last_activity_ms) >= hb.ping_interval_ms()
    {
      self.awaiting_pong_since_ms = Some(now_ms);
    }
  }

  const fn next_delay(&self, now_ms: u64, hb: HeartbeatConfig) -> Option<Duration> {
    let deadline_ms = if let Some(sent_at) = self.awaiting_pong_since_ms {
      sent_at.saturating_add(hb.pong_timeout_ms())
    } else if hb.ping_interval_ms() > 0 {
      self.last_activity_ms.saturating_add(hb.ping_interval_ms())
    } else {
      return None;
    };
    Some(Duration::from_millis(deadline_ms.saturating_sub(now_ms)))
  }
}

/// Synchronous Pacifica WebSocket client driving [`WsSession`] over any [`SyncWsTransport`].
#[derive(Debug)]
pub struct SyncWsClient<T> {
  endpoints: Endpoints,
  session: WsSession,
  transport: T,
  started_at: Instant,
  heartbeat: HeartbeatClock,
}

impl<T> SyncWsClient<T> {
  /// Returns the resolved Pacifica [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session(&self) -> &WsSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the duration until the next keepalive ping or pong-timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    if !self.session.is_connected() {
      return None;
    }
    self.heartbeat.next_delay(
      elapsed_ms(self.started_at),
      self.session.config().heartbeat(),
    )
  }

  fn tick_heartbeat(&mut self, now_ms: u64) {
    if !self.session.is_connected() {
      return;
    }
    self
      .heartbeat
      .on_tick(now_ms, self.session.config().heartbeat());
    self.session.on_tick(now_ms);
  }
}

impl<T: SyncWsTransport> SyncWsClient<T> {
  /// Establishes a synchronous Pacifica WebSocket connection using `connector` and `options`.
  pub fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: SyncWsConnector<Transport = T>,
  {
    let (endpoints, resolved, session_cfg) = resolve_connect_parts(options)?;
    let transport = connector
      .connect(&resolved)
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let mut session = WsSession::new(session_cfg);
    session.on_connected(0, &DefaultJsonCodec::default())?;
    let mut client = Self {
      endpoints,
      session,
      transport,
      started_at,
      heartbeat: HeartbeatClock::new(),
    };
    client.flush_outbound()?;
    Ok(client)
  }

  /// Flushes all ready outbound frames from [`WsSession`] through the transport.
  ///
  /// Returns [`WsClientError::HeartbeatTimeout`] if [`WsSession`] signals
  /// [`WsOutbound::Reconnect`].
  pub fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          if let Err(err) = self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
          {
            self.session.on_disconnected();
            return Err(WsClientError::Transport(err));
          }
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          if let Err(err) = self.transport.send_frame(WsFrame::Pong(payload)) {
            self.session.on_disconnected();
            return Err(WsClientError::Transport(err));
          }
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Registers a channel subscription using the default JSON codec and flushes its outbound
  /// `subscribe` frame.
  pub fn subscribe(&mut self, source: WsSubscribeSource) -> Result<bool, WsClientError<T::Error>> {
    self.subscribe_with_codec(source, &DefaultJsonCodec::default())
  }

  /// Registers a channel subscription using a custom [`JsonCodec`] and flushes its outbound
  /// `subscribe` frame.
  pub fn subscribe_with_codec<C: JsonCodec>(
    &mut self,
    source: WsSubscribeSource,
    codec: &C,
  ) -> Result<bool, WsClientError<T::Error>> {
    let added = self.session.subscribe(source, codec)?;
    self.flush_outbound()?;
    Ok(added)
  }

  /// Removes a tracked subscription using the default JSON codec and flushes its outbound
  /// `unsubscribe` frame.
  pub fn unsubscribe(
    &mut self,
    source: &WsSubscribeSource,
  ) -> Result<bool, WsClientError<T::Error>> {
    self.unsubscribe_with_codec(source, &DefaultJsonCodec::default())
  }

  /// Removes a tracked subscription using a custom [`JsonCodec`] and flushes its outbound
  /// `unsubscribe` frame.
  pub fn unsubscribe_with_codec<C: JsonCodec>(
    &mut self,
    source: &WsSubscribeSource,
    codec: &C,
  ) -> Result<bool, WsClientError<T::Error>> {
    let removed = self.session.unsubscribe(source, codec)?;
    self.flush_outbound()?;
    Ok(removed)
  }

  /// Sends a signed low-latency WebSocket trading RPC using the default JSON codec.
  pub fn send_action(&mut self, request: WsTradingRequest) -> Result<(), WsClientError<T::Error>> {
    self.send_action_with_codec(request, &DefaultJsonCodec::default())
  }

  /// Sends a signed low-latency WebSocket trading RPC using a custom [`JsonCodec`].
  pub fn send_action_with_codec<C: JsonCodec>(
    &mut self,
    request: WsTradingRequest,
    codec: &C,
  ) -> Result<(), WsClientError<T::Error>> {
    self.session.send_action(request, codec)?;
    self.flush_outbound()?;
    Ok(())
  }

  /// Advances keepalive timers, flushes outbound frames, and waits up to `read_timeout` for the
  /// next application-level [`WsSessionEvent`].
  ///
  /// Returns `Ok(None)` when `read_timeout` (or a non-event heartbeat tick) elapses without an
  /// event ready. Automatically replies to RFC 6455 Ping frames.
  pub fn next_event(
    &mut self,
    read_timeout: Option<Duration>,
  ) -> Result<Option<WsSessionEvent>, WsClientError<T::Error>> {
    self.next_event_with_codec(read_timeout, None, &DefaultJsonCodec::default())
  }

  /// Same as [`next_event`](Self::next_event), reconciling any inbound WebSocket trading RPC `rl`
  /// credit telemetry into `budget`.
  pub fn next_event_with_budget(
    &mut self,
    read_timeout: Option<Duration>,
    budget: &mut CreditBudget,
  ) -> Result<Option<WsSessionEvent>, WsClientError<T::Error>> {
    self.next_event_with_codec(read_timeout, Some(budget), &DefaultJsonCodec::default())
  }

  /// Same as [`next_event`](Self::next_event) using a custom [`JsonCodec`] and optional
  /// [`CreditBudget`] reconciliation.
  pub fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    read_timeout: Option<Duration>,
    mut budget: Option<&mut CreditBudget>,
    codec: &C,
  ) -> Result<Option<WsSessionEvent>, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(Some(ev));
      }
      self.tick_heartbeat(elapsed_ms(self.started_at));
      self.flush_outbound()?;

      let effective_timeout = match (read_timeout, self.next_timeout_delay()) {
        (Some(user), Some(session)) => Some(user.min(session)),
        (Some(user), None) => Some(user),
        (None, Some(session)) => Some(session),
        (None, None) => None,
      };

      match self
        .transport
        .read_frame(effective_timeout)
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          let now = elapsed_ms(self.started_at);
          self.heartbeat.record_activity(now);
          self
            .session
            .on_text_frame(now, &text, budget.as_deref_mut(), codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          let now = elapsed_ms(self.started_at);
          self.heartbeat.record_activity(now);
          self
            .session
            .on_text_frame(now, &text, budget.as_deref_mut(), codec)?;
          self.flush_outbound()?;
        }
        Some(WsFrame::Ping(payload)) => {
          let now = elapsed_ms(self.started_at);
          self.heartbeat.record_activity(now);
          self.session.on_ping(now, &payload);
          self.flush_outbound()?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = elapsed_ms(self.started_at);
          self.heartbeat.record_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
        None => {
          self.tick_heartbeat(elapsed_ms(self.started_at));
          self.flush_outbound()?;
          return Ok(None);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake.
  pub fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self.transport.close().map_err(WsClientError::Transport)
  }
}

/// Asynchronous Pacifica WebSocket client driving [`WsSession`] over any [`AsyncWsTransport`].
#[derive(Debug)]
pub struct AsyncWsClient<T> {
  endpoints: Endpoints,
  session: WsSession,
  transport: T,
  started_at: Instant,
  heartbeat: HeartbeatClock,
}

impl<T> AsyncWsClient<T> {
  /// Returns the resolved Pacifica [`Endpoints`].
  #[inline]
  pub const fn endpoints(&self) -> &Endpoints {
    &self.endpoints
  }

  /// Returns a shared reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session(&self) -> &WsSession {
    &self.session
  }

  /// Returns a mutable reference to the underlying Sans-I/O [`WsSession`].
  #[inline]
  pub const fn session_mut(&mut self) -> &mut WsSession {
    &mut self.session
  }

  /// Returns a shared reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport(&self) -> &T {
    &self.transport
  }

  /// Returns a mutable reference to the backing WebSocket transport.
  #[inline]
  pub const fn transport_mut(&mut self) -> &mut T {
    &mut self.transport
  }

  /// Consumes this client and returns the backing WebSocket transport.
  #[inline]
  pub fn into_transport(self) -> T {
    self.transport
  }

  /// Returns the duration until the next keepalive ping or pong-timeout deadline, if any.
  #[inline]
  pub fn next_timeout_delay(&self) -> Option<Duration> {
    if !self.session.is_connected() {
      return None;
    }
    self.heartbeat.next_delay(
      elapsed_ms(self.started_at),
      self.session.config().heartbeat(),
    )
  }

  fn tick_heartbeat(&mut self, now_ms: u64) {
    if !self.session.is_connected() {
      return;
    }
    self
      .heartbeat
      .on_tick(now_ms, self.session.config().heartbeat());
    self.session.on_tick(now_ms);
  }
}

impl<T: AsyncWsTransport> AsyncWsClient<T> {
  /// Establishes an asynchronous Pacifica WebSocket connection using `connector` and `options`.
  pub async fn connect<C>(
    connector: &C,
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<T::Error>>
  where
    C: AsyncWsConnector<Transport = T>,
  {
    let (endpoints, resolved, session_cfg) = resolve_connect_parts(options)?;
    let transport = connector
      .connect(&resolved)
      .await
      .map_err(WsClientError::Transport)?;
    let started_at = Instant::now();
    let mut session = WsSession::new(session_cfg);
    session.on_connected(0, &DefaultJsonCodec::default())?;
    let mut client = Self {
      endpoints,
      session,
      transport,
      started_at,
      heartbeat: HeartbeatClock::new(),
    };
    client.flush_outbound().await?;
    Ok(client)
  }

  /// Flushes all ready outbound frames from [`WsSession`] through the transport asynchronously.
  ///
  /// Returns [`WsClientError::HeartbeatTimeout`] if [`WsSession`] signals
  /// [`WsOutbound::Reconnect`].
  pub async fn flush_outbound(&mut self) -> Result<usize, WsClientError<T::Error>> {
    let mut sent = 0;
    while let Some(action) = self.session.poll_outbound() {
      match action {
        WsOutbound::SendText(text) => {
          if let Err(err) = self
            .transport
            .send_frame(WsFrame::Text(text.as_str().to_owned()))
            .await
          {
            self.session.on_disconnected();
            return Err(WsClientError::Transport(err));
          }
          sent += 1;
        }
        WsOutbound::SendPong(payload) => {
          if let Err(err) = self.transport.send_frame(WsFrame::Pong(payload)).await {
            self.session.on_disconnected();
            return Err(WsClientError::Transport(err));
          }
          sent += 1;
        }
        WsOutbound::Reconnect => {
          self.session.on_disconnected();
          return Err(WsClientError::HeartbeatTimeout);
        }
        _ => {}
      }
    }
    Ok(sent)
  }

  /// Advances keepalive timers to the current monotonic clock, flushing any scheduled
  /// `{"method":"ping"}` frame and returning the number of frames sent (or
  /// [`WsClientError::HeartbeatTimeout`] if a pong timed out).
  pub async fn tick_timeout(&mut self) -> Result<usize, WsClientError<T::Error>> {
    self.tick_heartbeat(elapsed_ms(self.started_at));
    self.flush_outbound().await
  }

  /// Registers a channel subscription using the default JSON codec and flushes its outbound
  /// `subscribe` frame asynchronously.
  pub async fn subscribe(
    &mut self,
    source: WsSubscribeSource,
  ) -> Result<bool, WsClientError<T::Error>> {
    self
      .subscribe_with_codec(source, &DefaultJsonCodec::default())
      .await
  }

  /// Registers a channel subscription using a custom [`JsonCodec`] and flushes its outbound
  /// `subscribe` frame asynchronously.
  pub async fn subscribe_with_codec<C: JsonCodec>(
    &mut self,
    source: WsSubscribeSource,
    codec: &C,
  ) -> Result<bool, WsClientError<T::Error>> {
    let added = self.session.subscribe(source, codec)?;
    self.flush_outbound().await?;
    Ok(added)
  }

  /// Removes a tracked subscription using the default JSON codec and flushes its outbound
  /// `unsubscribe` frame asynchronously.
  pub async fn unsubscribe(
    &mut self,
    source: &WsSubscribeSource,
  ) -> Result<bool, WsClientError<T::Error>> {
    self
      .unsubscribe_with_codec(source, &DefaultJsonCodec::default())
      .await
  }

  /// Removes a tracked subscription using a custom [`JsonCodec`] and flushes its outbound
  /// `unsubscribe` frame asynchronously.
  pub async fn unsubscribe_with_codec<C: JsonCodec>(
    &mut self,
    source: &WsSubscribeSource,
    codec: &C,
  ) -> Result<bool, WsClientError<T::Error>> {
    let removed = self.session.unsubscribe(source, codec)?;
    self.flush_outbound().await?;
    Ok(removed)
  }

  /// Sends a signed low-latency WebSocket trading RPC asynchronously using the default JSON codec.
  pub async fn send_action(
    &mut self,
    request: WsTradingRequest,
  ) -> Result<(), WsClientError<T::Error>> {
    self
      .send_action_with_codec(request, &DefaultJsonCodec::default())
      .await
  }

  /// Sends a signed low-latency WebSocket trading RPC asynchronously using a custom [`JsonCodec`].
  pub async fn send_action_with_codec<C: JsonCodec>(
    &mut self,
    request: WsTradingRequest,
    codec: &C,
  ) -> Result<(), WsClientError<T::Error>> {
    self.session.send_action(request, codec)?;
    self.flush_outbound().await?;
    Ok(())
  }

  /// Awaits the next application-level [`WsSessionEvent`], automatically replying to RFC 6455 Ping
  /// frames.
  pub async fn next_event(&mut self) -> Result<WsSessionEvent, WsClientError<T::Error>> {
    self
      .next_event_with_codec(None, &DefaultJsonCodec::default())
      .await
  }

  /// Same as [`next_event`](Self::next_event), reconciling any inbound WebSocket trading RPC `rl`
  /// credit telemetry into `budget`.
  pub async fn next_event_with_budget(
    &mut self,
    budget: &mut CreditBudget,
  ) -> Result<WsSessionEvent, WsClientError<T::Error>> {
    self
      .next_event_with_codec(Some(budget), &DefaultJsonCodec::default())
      .await
  }

  /// Same as [`next_event`](Self::next_event) using a custom [`JsonCodec`] and optional
  /// [`CreditBudget`] reconciliation.
  pub async fn next_event_with_codec<C: JsonCodec>(
    &mut self,
    mut budget: Option<&mut CreditBudget>,
    codec: &C,
  ) -> Result<WsSessionEvent, WsClientError<T::Error>> {
    loop {
      if let Some(ev) = self.session.poll_event() {
        return Ok(ev);
      }
      let _ = self.tick_timeout().await?;
      match self
        .transport
        .read_frame()
        .await
        .map_err(WsClientError::Transport)?
      {
        Some(WsFrame::Text(text)) => {
          let now = elapsed_ms(self.started_at);
          self.heartbeat.record_activity(now);
          self
            .session
            .on_text_frame(now, &text, budget.as_deref_mut(), codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Binary(bytes)) => {
          let text = text_from_bytes(bytes)?;
          let now = elapsed_ms(self.started_at);
          self.heartbeat.record_activity(now);
          self
            .session
            .on_text_frame(now, &text, budget.as_deref_mut(), codec)?;
          self.flush_outbound().await?;
        }
        Some(WsFrame::Ping(payload)) => {
          let now = elapsed_ms(self.started_at);
          self.heartbeat.record_activity(now);
          self.session.on_ping(now, &payload);
          self.flush_outbound().await?;
        }
        Some(WsFrame::Pong(_)) => {
          let now = elapsed_ms(self.started_at);
          self.heartbeat.record_activity(now);
          self.session.on_pong(now);
        }
        Some(WsFrame::Close) | None => {
          self.session.on_disconnected();
          return Err(WsClientError::Closed);
        }
      }
    }
  }

  /// Marks the session disconnected and initiates a clean WebSocket close handshake asynchronously.
  pub async fn close(&mut self) -> Result<(), WsClientError<T::Error>> {
    self.session.on_disconnected();
    self
      .transport
      .close()
      .await
      .map_err(WsClientError::Transport)
  }
}

/// Blocking Pacifica WebSocket client backed by [`tidecurl_transport::TungsteniteTransport`].
#[cfg(feature = "tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tungstenite", feature = "serde")))
)]
pub type TungsteniteWsClient = SyncWsClient<TungsteniteTransport>;

#[cfg(feature = "tungstenite")]
impl TungsteniteWsClient {
  /// Connects to Pacifica `/ws` synchronously using `tungstenite` and the shared default `rustls`
  /// configuration.
  pub fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TungsteniteTransport as SyncWsTransport>::Error>> {
    let connector = TungsteniteConnector::new();
    Self::connect(&connector, options)
  }
}

/// Asynchronous Pacifica WebSocket client backed by
/// [`tidecurl_transport::TokioTungsteniteTransport`].
#[cfg(feature = "tokio-tungstenite")]
#[cfg_attr(
  docsrs,
  doc(cfg(all(feature = "std", feature = "tokio-tungstenite", feature = "serde")))
)]
pub type TokioTungsteniteWsClient = AsyncWsClient<TokioTungsteniteTransport>;

#[cfg(feature = "tokio-tungstenite")]
impl TokioTungsteniteWsClient {
  /// Connects to Pacifica `/ws` asynchronously using `tokio-tungstenite` and the shared default
  /// `rustls` configuration.
  pub async fn connect_default(
    options: &WsClientOptions,
  ) -> Result<Self, WsClientError<<TokioTungsteniteTransport as AsyncWsTransport>::Error>> {
    let connector = TokioTungsteniteConnector::new();
    Self::connect(&connector, options).await
  }
}
