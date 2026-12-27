#![cfg(all(feature = "std", feature = "transport", feature = "serde"))]

use core::{
  fmt,
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{collections::VecDeque, sync::Mutex};

#[cfg(any(feature = "ureq", feature = "reqwest"))]
use pacificacurl::transport::HttpClientOptions;
use pacificacurl::{
  http::{
    AsyncHttpClient, HttpClientError, SyncHttpClient, build_raw_request, parse_rate_limit_headers,
  },
  proto::{
    AuthRequirement, CreditBudget, DecodeError, DefaultJsonCodec, EncodedBody, EncodedRequest,
    EndpointOptions, Endpoints, Environment, HttpMethod, WsProtocolError, WsSessionConfig,
    WsSessionEvent,
    http::{
      market::{GetMarketInfo, GetOrderBook},
      trading::PostCreateLimitOrder,
    },
    network::PF_API_KEY_HEADER,
    ws::HeartbeatConfig,
  },
  transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsConnectOptions, WsFrame,
    http_types::{HeaderMap, HeaderName, HeaderValue, StatusCode, Version, header::CONTENT_TYPE},
  },
  types::{
    DeciCredits, Decimal, ErrorId, LastId, OrderId, OrderSide, SolanaPubkey, SolanaSignature,
    Symbol, TimeInForce, TimestampMs, Utf8Bytes, WsRequestId,
    rest::trading::{CreateLimitOrder, SignedEnvelope},
    ws::{
      WsBookSubscription, WsCreateOrderParams, WsSubscribeSource, WsSymbolSubscription,
      WsTradingAction, WsTradingRequest,
    },
  },
  ws::{AsyncWsClient, SyncWsClient, WsClientError, WsClientOptions},
};

const MAIN_ACCOUNT: &str = "CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh";
const ZERO_SIG: &str = "1111111111111111111111111111111111111111111111111111111111111111";

fn assert_send<T: Send>(_: &T) {}

fn block_on<F: Future>(fut: F) -> F::Output {
  let mut cx = Context::from_waker(Waker::noop());
  let mut fut = Box::pin(fut);
  loop {
    match Pin::as_mut(&mut fut).poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => std::thread::yield_now(),
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MockErr(&'static str);

impl fmt::Display for MockErr {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.0)
  }
}

impl std::error::Error for MockErr {}

#[derive(Debug)]
struct MockHttp {
  requests: Mutex<Vec<RawHttpRequest>>,
  responses: Mutex<VecDeque<Result<RawHttpResponse, MockErr>>>,
}

impl MockHttp {
  fn new(responses: Vec<Result<RawHttpResponse, MockErr>>) -> Self {
    Self {
      requests: Mutex::new(Vec::new()),
      responses: Mutex::new(responses.into()),
    }
  }
}

impl SyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send(&self, request: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
    self.requests.lock().unwrap().push(request);
    self
      .responses
      .lock()
      .unwrap()
      .pop_front()
      .unwrap_or(Err(MockErr("no mock response")))
  }
}

impl AsyncHttpTransport for MockHttp {
  type Error = MockErr;

  fn send<'a>(
    &'a self,
    request: RawHttpRequest,
  ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
    let res = SyncHttpTransport::send(self, request);
    Box::pin(async move { res })
  }
}

fn raw_response(status: u16, body: &[u8]) -> RawHttpResponse {
  RawHttpResponse::new(
    StatusCode::from_u16(status).unwrap(),
    Version::HTTP_11,
    HeaderMap::new(),
    body.to_vec(),
  )
}

#[derive(Debug)]
struct MockWs {
  sent: Vec<WsFrame>,
  inbound: VecDeque<Result<Option<WsFrame>, MockErr>>,
  fail_send: bool,
  fail_close: bool,
  closed: bool,
}

impl MockWs {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      sent: Vec::new(),
      inbound: inbound.into(),
      fail_send: false,
      fail_close: false,
      closed: false,
    }
  }
}

impl SyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    if self.fail_send {
      return Err(MockErr("send failed"));
    }
    self.sent.push(frame);
    Ok(())
  }

  fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    self.inbound.pop_front().unwrap_or(Ok(Some(WsFrame::Close)))
  }

  fn close(&mut self) -> Result<(), Self::Error> {
    if self.fail_close {
      return Err(MockErr("close failed"));
    }
    self.closed = true;
    Ok(())
  }
}

impl AsyncWsTransport for MockWs {
  type Error = MockErr;

  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::send_frame(self, frame);
    Box::pin(async move { res })
  }

  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
    let res = self.inbound.pop_front().unwrap_or(Ok(None));
    Box::pin(async move { res })
  }

  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let res = SyncWsTransport::close(self);
    Box::pin(async move { res })
  }
}

#[derive(Debug)]
struct MockWsConnector {
  fail_connect: bool,
  seen_url: Mutex<Option<String>>,
  seen_api_key: Mutex<Option<String>>,
  inbound: Mutex<Vec<Result<Option<WsFrame>, MockErr>>>,
}

impl MockWsConnector {
  fn new(inbound: Vec<Result<Option<WsFrame>, MockErr>>) -> Self {
    Self {
      fail_connect: false,
      seen_url: Mutex::new(None),
      seen_api_key: Mutex::new(None),
      inbound: Mutex::new(inbound),
    }
  }

  fn failing() -> Self {
    Self {
      fail_connect: true,
      seen_url: Mutex::new(None),
      seen_api_key: Mutex::new(None),
      inbound: Mutex::new(Vec::new()),
    }
  }
}

impl SyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect(
    &self,
    options: &ResolvedWsConnectOptions,
  ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
    if self.fail_connect {
      return Err(MockErr("connect failed"));
    }
    *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
    *self.seen_api_key.lock().unwrap() = options
      .default_headers()
      .get(PF_API_KEY_HEADER)
      .and_then(|v| v.to_str().ok())
      .map(str::to_owned);
    let frames = core::mem::take(&mut *self.inbound.lock().unwrap());
    Ok(MockWs::new(frames))
  }
}

impl AsyncWsConnector for MockWsConnector {
  type Transport = MockWs;

  fn connect<'a>(
    &'a self,
    options: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>> {
    let res = SyncWsConnector::connect(self, options);
    Box::pin(async move { res })
  }
}

fn sample_trading_request() -> WsTradingRequest {
  WsTradingRequest::new(
    WsRequestId::try_new_uuid("660065de-8f32-46ad-ba1e-83c93d3e3966").unwrap(),
    WsTradingAction::CreateOrder(Box::new(WsCreateOrderParams::new(
      SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
      SolanaSignature::try_new(ZERO_SIG).unwrap(),
      TimestampMs::new(1_749_223_025_396),
      Symbol::from_static("BTC"),
      Decimal::from(100_000_u32),
      Decimal::from_str_exact("0.1").unwrap(),
      OrderSide::Bid,
      TimeInForce::Gtc,
    ))),
  )
}

fn sample_limit_order_op() -> PostCreateLimitOrder {
  let env = SignedEnvelope::new(
    SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
    SolanaSignature::try_new(ZERO_SIG).unwrap(),
    TimestampMs::new(1_749_223_025_396),
    CreateLimitOrder::new(
      Symbol::from_static("BTC"),
      Decimal::from(90_000_u32),
      Decimal::from_str_exact("0.25").unwrap(),
      OrderSide::Bid,
      TimeInForce::Gtc,
    ),
  );
  PostCreateLimitOrder::new(env)
}

#[test]
fn http_clients_sync_async_accessors_codecs_rate_limits_and_errors() {
  let ep = Endpoints::mainnet();
  let post_encoded = EncodedRequest::new(
    HttpMethod::Post,
    Utf8Bytes::from_static("/orders/create"),
    EncodedBody::Json(b"{}".to_vec()),
    AuthRequirement::SignedEd25519,
    DeciCredits::ONE_CREDIT,
    false,
  );
  let raw = build_raw_request(&ep, &post_encoded, Some("http-secret")).unwrap();
  assert_eq!(raw.headers().get(CONTENT_TYPE).unwrap(), "application/json");
  assert!(raw.headers().contains_key(PF_API_KEY_HEADER));
  assert!(!format!("{raw:?}").contains("http-secret"));

  let mut rl_headers = HeaderMap::new();
  rl_headers.insert(
    HeaderName::from_static("ratelimit"),
    HeaderValue::from_static(r#""credits";r=2950;t=45"#),
  );
  rl_headers.insert(
    HeaderName::from_static("ratelimit-policy"),
    HeaderValue::from_static(r#""credits";q=3000;w=60"#),
  );
  let parsed_rl = parse_rate_limit_headers(&rl_headers);
  assert_eq!(parsed_rl.remaining(), Some(DeciCredits::new(2_950)));
  assert_eq!(parsed_rl.quota(), Some(DeciCredits::new(3_000)));
  let empty_rl = parse_rate_limit_headers(&HeaderMap::new());
  assert_eq!(empty_rl.remaining(), None);

  let bad_opts = EndpointOptions::official(Environment::Mainnet).with_rest_url("ftp://bad");
  assert!(SyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());
  assert!(AsyncHttpClient::from_endpoint_options(&bad_opts, MockHttp::new(vec![])).is_err());

  let info_json = br#"{"success":true,"data":[{"symbol":"BTC","tick_size":"1","min_tick":"0","max_tick":"1000000","lot_size":"0.00001","max_leverage":50,"isolated_only":false,"min_order_size":"10","max_order_size":"5000000","funding_rate":"0.0000125","next_funding_rate":"0.0000125","created_at":1748881333944}],"error":null,"code":null}"#;
  let order_ok_json = br#"{"success":true,"data":{"order_id":4242},"error":null,"code":null}"#;
  let sig_exp_json = br#"{"success":false,"data":null,"error":"signature expired","code":401,"error_id":"signature_expired"}"#;

  // SyncHttpClient full surface.
  let mut sync_client = SyncHttpClient::from_endpoint_options(
    &EndpointOptions::official(Environment::Testnet),
    MockHttp::new(vec![
      Ok(raw_response(200, info_json)),
      Ok(raw_response(200, order_ok_json)),
      Ok(raw_response(401, sig_exp_json)),
      Ok(raw_response(502, b"<html>502</html>")),
    ]),
  )
  .unwrap()
  .with_api_key("sync-secret")
  .with_opt_api_key(Some("sync-secret-2".to_owned()));
  assert_eq!(sync_client.endpoints().environment(), Environment::Testnet);
  assert_eq!(sync_client.api_key(), Some("sync-secret-2"));
  assert!(!format!("{sync_client:?}").contains("sync-secret-2"));
  let _ = sync_client.transport_mut();

  // Encode error (empty symbol) fires before transport send.
  let enc_err = sync_client
    .execute(&GetOrderBook::new(Symbol::from_static("")))
    .unwrap_err();
  assert!(enc_err.is_encode());
  assert!(!enc_err.to_string().is_empty());

  let markets_resp = sync_client
    .execute_with_codec(&GetMarketInfo::new(), &DefaultJsonCodec::default())
    .unwrap();
  assert_eq!(markets_resp.status(), StatusCode::OK);
  let markets = markets_resp.into_body();
  assert_eq!(markets[0].symbol().as_str(), "BTC");

  let created = sync_client
    .execute(&sample_limit_order_op())
    .unwrap()
    .into_body();
  assert_eq!(created.order_id(), OrderId::new(4_242));

  let auth_err = sync_client.execute(&GetMarketInfo::new()).unwrap_err();
  assert!(auth_err.is_decode());
  match auth_err {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status(), StatusCode::UNAUTHORIZED);
      match failed.error() {
        DecodeError::Api(api) => {
          assert!(api.is_signature_expired());
          assert_eq!(api.error_id(), Some(&ErrorId::SignatureExpired));
        }
        other => panic!("expected DecodeError::Api, got {other:?}"),
      }
    }
    other => panic!("expected HttpClientError::Decode, got {other:?}"),
  }

  let gw_err = sync_client.execute(&GetMarketInfo::new()).unwrap_err();
  assert!(gw_err.is_decode());

  // Invalid PF-API-KEY triggers HttpClientError::Options before network I/O.
  let bad_hdr_sync = SyncHttpClient::official(Environment::Mainnet, MockHttp::new(vec![]))
    .with_api_key("invalid\r\nheader");
  let opt_err = bad_hdr_sync.execute(&GetMarketInfo::new()).unwrap_err();
  assert!(opt_err.is_options());
  assert!(!opt_err.to_string().is_empty());

  let cloneable_sync = SyncHttpClient::new(Endpoints::mainnet(), ()).with_api_key("clone-secret");
  let cloned_sync = cloneable_sync.clone();
  assert_eq!(cloned_sync.endpoints(), cloneable_sync.endpoints());
  assert_eq!(cloned_sync.api_key(), Some("clone-secret"));
  let inner_sync = sync_client.into_transport();
  assert_eq!(inner_sync.requests.lock().unwrap().len(), 4);

  // AsyncHttpClient full surface + Send future verification.
  let mut async_client = AsyncHttpClient::new(
    Endpoints::mainnet(),
    MockHttp::new(vec![
      Ok(raw_response(200, info_json)),
      Ok(raw_response(200, order_ok_json)),
      Err(MockErr("timeout")),
      Ok(raw_response(500, b"boom")),
    ]),
  )
  .with_opt_api_key(Some("async-secret".to_owned()));
  assert_eq!(async_client.endpoints().environment(), Environment::Mainnet);
  assert_eq!(async_client.api_key(), Some("async-secret"));
  assert!(!format!("{async_client:?}").contains("async-secret"));
  let _ = async_client.transport_mut();

  let market_info_op = GetMarketInfo::new();
  let codec = DefaultJsonCodec::default();
  let exec_fut = async_client.execute_with_codec(&market_info_op, &codec);
  assert_send(&exec_fut);
  let markets2 = block_on(exec_fut).unwrap().into_body();
  assert_eq!(markets2.len(), 1);

  let created2 = block_on(async_client.execute(&sample_limit_order_op()))
    .unwrap()
    .into_body();
  assert_eq!(created2.order_id(), OrderId::new(4_242));

  assert!(
    block_on(async_client.execute(&GetMarketInfo::new()))
      .unwrap_err()
      .is_transport()
  );
  assert!(
    block_on(async_client.execute(&GetMarketInfo::new()))
      .unwrap_err()
      .is_decode()
  );
  assert!(
    block_on(async_client.execute(&GetOrderBook::new(Symbol::from_static(""))))
      .unwrap_err()
      .is_encode()
  );

  let bad_hdr_async = AsyncHttpClient::official(Environment::Mainnet, MockHttp::new(vec![]))
    .with_api_key("invalid\r\nheader");
  assert!(
    block_on(bad_hdr_async.execute(&GetMarketInfo::new()))
      .unwrap_err()
      .is_options()
  );

  let cloneable_async = AsyncHttpClient::new(Endpoints::mainnet(), ()).with_api_key("clone-secret");
  let cloned_async = cloneable_async.clone();
  assert_eq!(cloned_async.endpoints(), cloneable_async.endpoints());
  assert_eq!(cloned_async.api_key(), Some("clone-secret"));
  let inner_async = async_client.into_transport();
  assert_eq!(inner_async.requests.lock().unwrap().len(), 4);

  #[cfg(feature = "ureq")]
  {
    let u = pacificacurl::UreqHttpClient::testnet();
    assert_eq!(u.endpoints().environment(), Environment::Testnet);
    let u_ep_err =
      pacificacurl::UreqHttpClient::from_options(&bad_opts, &HttpClientOptions::new()).unwrap_err();
    assert!(u_ep_err.is_endpoint_config());
    let u_opt_err = pacificacurl::UreqHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &HttpClientOptions::new().with_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(u_opt_err.is_options());
  }
  #[cfg(feature = "reqwest")]
  {
    let r = pacificacurl::ReqwestHttpClient::mainnet();
    assert_eq!(r.endpoints().environment(), Environment::Mainnet);
    let r_ep_err =
      pacificacurl::ReqwestHttpClient::from_options(&bad_opts, &HttpClientOptions::new())
        .unwrap_err();
    assert!(r_ep_err.is_endpoint_config());
    let r_opt_err = pacificacurl::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &HttpClientOptions::new().with_connect_timeout(Duration::ZERO),
    )
    .unwrap_err();
    assert!(r_opt_err.is_options());
  }
}

#[test]
fn ws_client_options_sync_and_async_complete_frame_and_error_coverage() {
  let no_ping_cfg = WsSessionConfig::new()
    .with_max_subscriptions(2)
    .with_heartbeat(HeartbeatConfig::new().with_ping_interval_ms(0));
  let opts = WsClientOptions::default()
    .with_endpoints(EndpointOptions::official(Environment::Testnet))
    .with_connect_options(WsConnectOptions::new(Environment::Testnet.ws_url()))
    .with_session_config(no_ping_cfg)
    .with_compress_deflate(true)
    .with_api_key("ws-secret")
    .with_opt_api_key(Some("ws-secret-2".to_owned()));
  assert_eq!(opts.endpoints().environment(), Environment::Testnet);
  assert!(opts.endpoints().compress_deflate());
  assert_eq!(opts.session_config(), no_ping_cfg);
  assert_eq!(opts.api_key(), Some("ws-secret-2"));
  assert_eq!(opts.connect_options().url(), Environment::Testnet.ws_url());
  assert!(!format!("{opts:?}").contains("ws-secret-2"));
  assert_eq!(
    WsClientOptions::testnet().endpoints().environment(),
    Environment::Testnet
  );

  let (resolved_ep, resolved_conn, resolved_sess) = opts.resolve().unwrap();
  assert_eq!(resolved_ep.environment(), Environment::Testnet);
  assert_eq!(
    resolved_conn.ws_url(),
    "wss://test-ws.pacifica.fi/ws?compress=deflate"
  );
  assert_eq!(resolved_sess, no_ping_cfg);
  assert!(
    resolved_conn
      .default_headers()
      .contains_key(PF_API_KEY_HEADER)
  );

  // Connect validation errors (bad endpoint, bad header, bad connect timeout, transport connect fail).
  let bad_ep_opts = WsClientOptions::mainnet()
    .with_endpoints(EndpointOptions::official(Environment::Mainnet).with_ws_url("https://bad"));
  let bad_hdr_opts = WsClientOptions::mainnet().with_api_key("bad\r\nheader");
  let bad_timeout_opts = WsClientOptions::mainnet().with_connect_options(
    WsConnectOptions::new(Environment::Mainnet.ws_url()).with_connect_timeout(Duration::ZERO),
  );

  assert!(
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &bad_ep_opts)
      .unwrap_err()
      .is_endpoint_config()
  );
  assert!(
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &bad_hdr_opts)
      .unwrap_err()
      .is_options()
  );
  assert!(
    SyncWsClient::connect(&MockWsConnector::new(vec![]), &bad_timeout_opts)
      .unwrap_err()
      .is_options()
  );
  assert!(
    SyncWsClient::connect(&MockWsConnector::failing(), &opts)
      .unwrap_err()
      .is_transport()
  );

  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::new(vec![]),
      &bad_ep_opts
    ))
    .unwrap_err()
    .is_endpoint_config()
  );
  assert!(
    block_on(AsyncWsClient::connect(
      &MockWsConnector::new(vec![]),
      &bad_hdr_opts
    ))
    .unwrap_err()
    .is_options()
  );
  assert!(
    block_on(AsyncWsClient::connect(&MockWsConnector::failing(), &opts))
      .unwrap_err()
      .is_transport()
  );

  // SyncWsClient complete frame & method coverage.
  let bbo_500 = r#"{"channel":"bbo","data":{"s":"BTC","i":1,"li":500,"t":1764133203991,"b":"100000","B":"1","a":"100001","A":"1"}}"#;
  let bbo_499 = r#"{"channel":"bbo","data":{"s":"BTC","i":2,"li":499,"t":1764133203992,"b":"99999","B":"1","a":"100001","A":"1"}}"#;
  let unsub_ack = r#"{"channel":"unsubscribe","data":{"source":"bbo","symbol":"BTC"}}"#;
  let action_ok = r#"{"code":200,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1749223026120,"type":"create_order","data":{"i":999,"s":"BTC"},"rl":{"r":9990,"q":10000,"t":1000}}"#;
  let action_err = r#"{"code":401,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1749223026121,"type":"create_order","err":"invalid signature"}"#;

  let sync_conn = MockWsConnector::new(vec![
    Ok(None),                            // timeout with (Some, None) -> Ok(None)
    Ok(Some(WsFrame::Pong(vec![1]))),    // Pong ignored, loops to next frame
    Ok(Some(WsFrame::Ping(vec![2, 3]))), // Ping -> Pong queued & sent, loops
    Ok(Some(WsFrame::Binary(bbo_500.as_bytes().to_vec()))), // Binary valid UTF-8 -> Push
    Ok(Some(WsFrame::Text(bbo_499.to_owned()))), // Text -> LastIdRegression + Push
    Ok(Some(WsFrame::Text(unsub_ack.to_owned()))), // Text -> Unsubscribed
    Ok(Some(WsFrame::Text(action_ok.to_owned()))), // ActionOk + rl budget sync
    Ok(Some(WsFrame::Text(action_err.to_owned()))), // Non-200 RPC -> Protocol(ServerError)
    Ok(Some(WsFrame::Binary(vec![0xff, 0xfe]))), // Invalid UTF-8 -> Protocol(Decode)
    Err(MockErr("read boom")),           // Transport error
    Ok(Some(WsFrame::Close)),            // Close -> Closed
  ]);

  let mut sync_ws = SyncWsClient::connect(&sync_conn, &opts).unwrap();
  assert_eq!(
    sync_conn.seen_url.lock().unwrap().as_deref(),
    Some("wss://test-ws.pacifica.fi/ws?compress=deflate")
  );
  assert_eq!(
    sync_conn.seen_api_key.lock().unwrap().as_deref(),
    Some("ws-secret-2")
  );
  assert_eq!(sync_ws.endpoints().environment(), Environment::Testnet);
  assert_eq!(sync_ws.next_timeout_delay(), None); // ping_interval_ms == 0
  assert!(sync_ws.session().is_connected());
  let _ = sync_ws.session_mut();

  let bbo_sub = WsSubscribeSource::Bbo(WsSymbolSubscription::new(Symbol::from_static("BTC")));
  let book_sub =
    WsSubscribeSource::Book(WsBookSubscription::new(Symbol::from_static("BTC")).with_agg_level(10));
  let eth_sub = WsSubscribeSource::Bbo(WsSymbolSubscription::new(Symbol::from_static("ETH")));

  assert!(sync_ws.subscribe(bbo_sub.clone()).unwrap());
  assert!(!sync_ws.subscribe(bbo_sub.clone()).unwrap()); // duplicate no-op
  assert!(
    sync_ws
      .subscribe_with_codec(book_sub.clone(), &DefaultJsonCodec::default())
      .unwrap()
  );
  // 3rd subscription hits max_subscriptions(2).
  let cap_err = sync_ws.subscribe(eth_sub).unwrap_err();
  assert!(cap_err.is_protocol());
  assert!(matches!(
    cap_err,
    WsClientError::Protocol(WsProtocolError::SubscriptionLimitExceeded { max: 2 })
  ));

  sync_ws.send_action(sample_trading_request()).unwrap();
  sync_ws
    .send_action_with_codec(sample_trading_request(), &DefaultJsonCodec::default())
    .unwrap();
  assert!(sync_ws.unsubscribe(&bbo_sub).unwrap());
  assert!(
    !sync_ws
      .unsubscribe_with_codec(&bbo_sub, &DefaultJsonCodec::default())
      .unwrap()
  );

  // Buffered Connected event returned first.
  assert_eq!(
    sync_ws.next_event(Some(Duration::from_millis(5))).unwrap(),
    Some(WsSessionEvent::Connected)
  );
  // Timeout with (Some, None) -> Ok(None).
  assert_eq!(
    sync_ws.next_event(Some(Duration::from_millis(5))).unwrap(),
    None
  );
  // Pong ignored, Ping replied, Binary BBO decoded.
  let ev_bbo = sync_ws.next_event(None).unwrap().unwrap();
  assert!(ev_bbo.is_push());
  assert_eq!(
    sync_ws.session().last_id(&Symbol::from_static("BTC")),
    Some(LastId::new(500))
  );
  assert!(
    sync_ws
      .transport()
      .sent
      .contains(&WsFrame::Pong(vec![2, 3]))
  );

  // li regression emits LastIdRegression THEN Push (testing buffered event drain).
  assert!(
    sync_ws
      .next_event(None)
      .unwrap()
      .unwrap()
      .is_last_id_regression()
  );
  assert!(sync_ws.next_event(None).unwrap().unwrap().is_push());

  assert_eq!(
    sync_ws.next_event(None).unwrap(),
    Some(WsSessionEvent::Unsubscribed(bbo_sub.clone()))
  );

  let mut budget = CreditBudget::unidentified_default();
  assert!(
    sync_ws
      .next_event_with_budget(None, &mut budget)
      .unwrap()
      .unwrap()
      .is_action_ok()
  );
  assert_eq!(budget.remaining(0), DeciCredits::new(9_990));

  let srv_err = sync_ws.next_event(None).unwrap_err();
  assert!(matches!(
    srv_err,
    WsClientError::Protocol(WsProtocolError::ServerError(_))
  ));
  assert!(!srv_err.to_string().is_empty());

  let utf8_err = sync_ws.next_event(None).unwrap_err();
  assert!(matches!(
    utf8_err,
    WsClientError::Protocol(WsProtocolError::Decode(_))
  ));

  assert!(sync_ws.next_event(None).unwrap_err().is_transport());
  assert!(sync_ws.next_event(None).unwrap_err().is_closed());
  assert_eq!(sync_ws.next_timeout_delay(), None); // disconnected -> None
  assert!(
    sync_ws
      .send_action(sample_trading_request())
      .unwrap_err()
      .is_protocol()
  );

  // Test (Some, Some) and (None, Some) effective_timeout arms + send/close transport failures.
  let timed_conn = MockWsConnector::new(vec![Ok(None), Ok(None)]);
  let mut timed_ws = SyncWsClient::connect(&timed_conn, &WsClientOptions::mainnet()).unwrap();
  assert!(timed_ws.next_timeout_delay().is_some());
  assert_eq!(
    timed_ws.next_event(Some(Duration::from_secs(60))).unwrap(),
    Some(WsSessionEvent::Connected)
  );
  assert_eq!(
    timed_ws.next_event(Some(Duration::from_secs(60))).unwrap(),
    None
  );
  assert_eq!(timed_ws.next_event(None).unwrap(), None);
  timed_ws.transport_mut().fail_send = true;
  assert!(
    timed_ws
      .subscribe(bbo_sub.clone())
      .unwrap_err()
      .is_transport()
  );
  timed_ws.transport_mut().fail_close = true;
  assert!(timed_ws.close().unwrap_err().is_transport());
  let _ = timed_ws.into_transport();

  // AsyncWsClient complete frame, budget, codec, Send, and error coverage.
  let async_conn = MockWsConnector::new(vec![
    Ok(Some(WsFrame::Pong(vec![]))),
    Ok(Some(WsFrame::Ping(vec![7]))),
    Ok(Some(WsFrame::Binary(bbo_500.as_bytes().to_vec()))),
    Ok(Some(WsFrame::Text(action_ok.to_owned()))),
    Ok(Some(WsFrame::Binary(vec![0xff]))),
    Err(MockErr("async read boom")),
    Ok(None), // EOF -> Closed
  ]);
  let mut async_ws = block_on(AsyncWsClient::connect(
    &async_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  assert_eq!(async_ws.endpoints().environment(), Environment::Mainnet);
  assert!(async_ws.next_timeout_delay().is_some());
  assert!(async_ws.session().is_connected());
  let _ = async_ws.session_mut();
  let _ = async_ws.transport_mut();

  assert!(block_on(async_ws.subscribe(bbo_sub.clone())).unwrap());
  assert!(block_on(async_ws.unsubscribe(&bbo_sub)).unwrap());
  block_on(async_ws.send_action(sample_trading_request())).unwrap();
  assert_eq!(block_on(async_ws.tick_timeout()).unwrap(), 0);

  let failed_conn = MockWsConnector::new(vec![]);
  let mut failed_ws = block_on(AsyncWsClient::connect(
    &failed_conn,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  failed_ws.transport_mut().fail_send = true;
  assert!(
    block_on(failed_ws.subscribe(book_sub.clone()))
      .unwrap_err()
      .is_transport()
  );
  assert!(!failed_ws.session().is_connected());
  assert_eq!(
    failed_ws.session().desired_subscriptions(),
    core::slice::from_ref(&book_sub)
  );
  assert_eq!(
    block_on(failed_ws.next_event()).unwrap(),
    WsSessionEvent::Connected
  );
  assert_eq!(
    block_on(failed_ws.next_event()).unwrap(),
    WsSessionEvent::Disconnected
  );
  failed_ws.transport_mut().fail_send = false;
  assert_eq!(block_on(failed_ws.flush_outbound()).unwrap(), 0);
  assert!(failed_ws.transport().sent.is_empty());

  let next_fut = async_ws.next_event();
  assert_send(&next_fut);
  assert_eq!(block_on(next_fut).unwrap(), WsSessionEvent::Connected);

  let a_bbo = block_on(async_ws.next_event()).unwrap();
  assert!(a_bbo.is_push());
  assert!(async_ws.transport().sent.contains(&WsFrame::Pong(vec![7])));

  let mut async_budget = CreditBudget::unidentified_default();
  let a_act = block_on(async_ws.next_event_with_budget(&mut async_budget)).unwrap();
  assert!(a_act.is_action_ok());
  assert_eq!(async_budget.remaining(0), DeciCredits::new(9_990));

  assert!(block_on(async_ws.next_event()).unwrap_err().is_protocol());
  assert!(block_on(async_ws.next_event()).unwrap_err().is_transport());
  assert!(block_on(async_ws.next_event()).unwrap_err().is_closed());
  assert_eq!(async_ws.next_timeout_delay(), None);
  assert_eq!(block_on(async_ws.tick_timeout()).unwrap(), 0);

  async_ws.transport_mut().fail_close = true;
  assert!(block_on(async_ws.close()).unwrap_err().is_transport());
  async_ws.transport_mut().fail_close = false;
  block_on(async_ws.close()).unwrap();
  assert!(async_ws.into_transport().closed);

  #[cfg(feature = "tungstenite")]
  {
    assert!(
      pacificacurl::TungsteniteWsClient::connect_default(&bad_ep_opts)
        .unwrap_err()
        .is_endpoint_config()
    );
    assert!(
      pacificacurl::TungsteniteWsClient::connect_default(&bad_timeout_opts)
        .unwrap_err()
        .is_options()
    );
  }
  #[cfg(feature = "tokio-tungstenite")]
  {
    assert!(
      block_on(pacificacurl::TokioTungsteniteWsClient::connect_default(
        &bad_ep_opts
      ))
      .unwrap_err()
      .is_endpoint_config()
    );
    assert!(
      block_on(pacificacurl::TokioTungsteniteWsClient::connect_default(
        &bad_timeout_opts
      ))
      .unwrap_err()
      .is_options()
    );
  }
}

#[test]
fn ws_clients_keepalive_ping_and_heartbeat_timeout_reconnect() {
  let short_hb_opts = WsClientOptions::mainnet().with_session_config(
    WsSessionConfig::new().with_heartbeat(
      HeartbeatConfig::new()
        .with_ping_interval_ms(15)
        .with_pong_timeout_ms(40),
    ),
  );

  // Sync heartbeat: sends application ping after ping_interval_ms, then HeartbeatTimeout after pong_timeout_ms.
  let sync_conn = MockWsConnector::new(vec![Ok(None), Ok(None)]);
  let mut sync_ws = SyncWsClient::connect(&sync_conn, &short_hb_opts).unwrap();
  assert_eq!(
    sync_ws.next_event(Some(Duration::from_millis(5))).unwrap(),
    Some(WsSessionEvent::Connected)
  );
  std::thread::sleep(Duration::from_millis(25));
  assert_eq!(
    sync_ws.next_event(Some(Duration::from_millis(5))).unwrap(),
    None
  );
  assert!(
    sync_ws
      .transport()
      .sent
      .contains(&WsFrame::Text(r#"{"method":"ping"}"#.to_owned()))
  );
  assert!(sync_ws.next_timeout_delay().is_some());

  std::thread::sleep(Duration::from_millis(55));
  let hb_err = sync_ws
    .next_event(Some(Duration::from_millis(5)))
    .unwrap_err();
  assert!(hb_err.is_heartbeat_timeout());
  assert!(!hb_err.to_string().is_empty());
  assert!(!sync_ws.session().is_connected());

  // Async heartbeat: tick_timeout sends ping, then returns HeartbeatTimeout after pong_timeout_ms.
  let async_conn = MockWsConnector::new(vec![]);
  let mut async_ws = block_on(AsyncWsClient::connect(&async_conn, &short_hb_opts)).unwrap();
  assert_eq!(
    block_on(async_ws.next_event()).unwrap(),
    WsSessionEvent::Connected
  );
  std::thread::sleep(Duration::from_millis(25));
  assert_eq!(block_on(async_ws.tick_timeout()).unwrap(), 1);
  assert!(
    async_ws
      .transport()
      .sent
      .contains(&WsFrame::Text(r#"{"method":"ping"}"#.to_owned()))
  );
  assert!(async_ws.next_timeout_delay().is_some());

  std::thread::sleep(Duration::from_millis(55));
  let async_hb_err = block_on(async_ws.tick_timeout()).unwrap_err();
  assert!(async_hb_err.is_heartbeat_timeout());
  assert!(!async_ws.session().is_connected());
}
