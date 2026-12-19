use super::VERSION;

#[test]
fn version_is_non_empty() {
  assert!(!VERSION.is_empty());
}

#[cfg(all(feature = "std", feature = "transport"))]
mod http_core_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
  };
  use std::{collections::VecDeque, sync::Mutex};

  use pacificacurl_proto::{
    AuthRequirement, EncodedBody, EncodedRequest, EndpointOptions, Endpoints, Environment,
    HttpMethod, network::PF_API_KEY_HEADER,
  };
  use pacificacurl_types::{DeciCredits, Utf8Bytes};
  use tidecurl_transport::{
    AsyncHttpTransport, BoxHttpFuture, RawHttpRequest, RawHttpResponse, SyncHttpTransport,
    http_types::{HeaderMap, HeaderName, HeaderValue, StatusCode, Version, header::CONTENT_TYPE},
  };

  use crate::http::{AsyncHttpClient, SyncHttpClient, build_raw_request, parse_rate_limit_headers};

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

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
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
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
    }
  }

  fn raw_response_with_headers(status: u16, headers: HeaderMap, body: &[u8]) -> RawHttpResponse {
    RawHttpResponse::new(
      StatusCode::from_u16(status).unwrap(),
      Version::HTTP_11,
      headers,
      body.to_vec(),
    )
  }

  #[test]
  fn build_raw_request_preserves_bodyless_get_and_redacts_api_key() {
    let ep = Endpoints::mainnet();
    let get_req = EncodedRequest::new(
      HttpMethod::Get,
      Utf8Bytes::from_static("/info"),
      EncodedBody::Empty,
      AuthRequirement::Public,
      DeciCredits::ONE_CREDIT,
      true,
    );
    let raw_get = build_raw_request(&ep, &get_req, None).unwrap();
    assert_eq!(raw_get.method(), HttpMethod::Get);
    assert_eq!(raw_get.url(), "https://api.pacifica.fi/api/v1/info");
    assert!(raw_get.body().is_none());
    assert!(!raw_get.headers().contains_key(CONTENT_TYPE));
    assert!(!raw_get.headers().contains_key(PF_API_KEY_HEADER));

    let post_req = EncodedRequest::new(
      HttpMethod::Post,
      Utf8Bytes::from_static("/orders/create"),
      EncodedBody::Json(b"{}".to_vec()),
      AuthRequirement::SignedEd25519,
      DeciCredits::ONE_CREDIT,
      false,
    );
    let raw_post = build_raw_request(&ep, &post_req, Some("pf-secret-token")).unwrap();
    assert_eq!(raw_post.method(), HttpMethod::Post);
    assert_eq!(
      raw_post.headers().get(CONTENT_TYPE).unwrap(),
      "application/json"
    );
    let key_hdr = raw_post.headers().get(PF_API_KEY_HEADER).unwrap();
    assert_eq!(key_hdr.to_str().unwrap(), "pf-secret-token");
    assert!(key_hdr.is_sensitive());
    assert!(!format!("{raw_post:?}").contains("pf-secret-token"));

    assert!(build_raw_request(&ep, &get_req, Some("bad\r\nkey")).is_err());

    let mut headers = HeaderMap::new();
    headers.insert(
      HeaderName::from_static("ratelimit"),
      HeaderValue::from_static(r#""credits";r=990;t=33"#),
    );
    headers.insert(
      HeaderName::from_static("ratelimit-policy"),
      HeaderValue::from_static(r#""credits";q=1000;w=60"#),
    );
    headers.insert(
      HeaderName::from_static("retry-after"),
      HeaderValue::from_static("12"),
    );
    let resp = raw_response_with_headers(200, headers, b"{}");
    let parsed = parse_rate_limit_headers(&resp);
    assert_eq!(parsed.remaining(), Some(DeciCredits::new(990)));
    assert_eq!(parsed.reset_secs(), Some(33));
    assert_eq!(parsed.quota(), Some(DeciCredits::new(1_000)));
    assert_eq!(parsed.window_secs(), Some(60));
    assert_eq!(
      parsed.retry_after(),
      Some(core::time::Duration::from_secs(12))
    );

    // Sync & async `send_encoded` also work without `serde`.
    let sync_client = SyncHttpClient::official(
      Environment::Mainnet,
      MockHttp::new(vec![Ok(raw_response_with_headers(
        200,
        HeaderMap::new(),
        b"{}",
      ))]),
    )
    .with_api_key("sync-key-secret");
    assert!(!format!("{sync_client:?}").contains("sync-key-secret"));
    assert_eq!(
      sync_client.send_encoded(&get_req).unwrap().status_code(),
      200
    );
    assert_eq!(sync_client.transport().take_requests().len(), 1);

    let async_client = AsyncHttpClient::from_endpoint_options(
      &EndpointOptions::official(Environment::Testnet),
      MockHttp::new(vec![Ok(raw_response_with_headers(
        200,
        HeaderMap::new(),
        b"{}",
      ))]),
    )
    .unwrap()
    .with_api_key("async-key-secret");
    assert!(!format!("{async_client:?}").contains("async-key-secret"));
    assert_eq!(
      block_on(async_client.send_encoded(&get_req))
        .unwrap()
        .status_code(),
      200
    );
  }

  #[cfg(feature = "ureq")]
  #[test]
  fn ureq_http_client_constructs_from_options() {
    use core::time::Duration;

    let client = crate::UreqHttpClient::mainnet();
    assert_eq!(client.endpoints().environment(), Environment::Mainnet);
    let tn = crate::UreqHttpClient::testnet();
    assert_eq!(tn.endpoints().environment(), Environment::Testnet);
    let custom = crate::UreqHttpClient::from_options(
      &EndpointOptions::official(Environment::Testnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().environment(), Environment::Testnet);
  }

  #[cfg(feature = "reqwest")]
  #[test]
  fn reqwest_http_client_constructs_from_options() {
    use core::time::Duration;

    let client = crate::ReqwestHttpClient::testnet();
    assert_eq!(client.endpoints().environment(), Environment::Testnet);
    let mn = crate::ReqwestHttpClient::mainnet();
    assert_eq!(mn.endpoints().environment(), Environment::Mainnet);
    let custom = crate::ReqwestHttpClient::from_options(
      &EndpointOptions::official(Environment::Mainnet),
      &tidecurl_transport::HttpClientOptions::new().with_timeout(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(custom.endpoints().environment(), Environment::Mainnet);
  }
}

#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
mod transport_tests {
  use core::{
    fmt,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
    time::Duration,
  };
  use std::{collections::VecDeque, sync::Mutex};

  use pacificacurl_proto::{
    CreditBudget, EndpointOptions, Endpoints, Environment, HttpMethod, WsSessionEvent,
    http::market::GetMarketInfo, network::PF_API_KEY_HEADER,
  };
  use pacificacurl_types::{
    DeciCredits, Symbol,
    ws::{WsSubscribeSource, WsSymbolSubscription},
  };
  use tidecurl_transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsFrame,
    http_types::{HeaderMap, StatusCode, Version},
  };

  use crate::{
    http::{AsyncHttpClient, SyncHttpClient},
    ws::{AsyncWsClient, SyncWsClient, WsClientError, WsClientOptions},
  };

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

    fn take_requests(&self) -> Vec<RawHttpRequest> {
      core::mem::take(&mut *self.requests.lock().unwrap())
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
        .unwrap_or(Err(MockErr("no mock HTTP response queued")))
    }
  }

  impl AsyncHttpTransport for MockHttp {
    type Error = MockErr;

    fn send<'a>(
      &'a self,
      request: RawHttpRequest,
    ) -> BoxHttpFuture<'a, Result<RawHttpResponse, Self::Error>> {
      let result = SyncHttpTransport::send(self, request);
      Box::pin(async move { result })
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

  #[test]
  fn sync_and_async_http_clients_execute_market_info() {
    let info_body = br#"{"success":true,"data":[{"symbol":"BTC","tick_size":"1","min_tick":"0","max_tick":"1000000","lot_size":"0.00001","max_leverage":50,"isolated_only":false,"min_order_size":"10","max_order_size":"5000000","funding_rate":"0.0000125","next_funding_rate":"0.0000125","created_at":1748881333944}],"error":null,"code":null}"#;
    let mock = MockHttp::new(vec![
      Ok(raw_response(200, info_body)),
      Err(MockErr("connection refused")),
    ]);
    let client = SyncHttpClient::official(Environment::Mainnet, mock);
    let markets = client.execute(&GetMarketInfo::new()).unwrap();
    assert_eq!(markets.len(), 1);
    assert_eq!(markets[0].symbol().as_str(), "BTC");

    let err = client.execute(&GetMarketInfo::new()).unwrap_err();
    assert!(err.is_transport());

    let reqs = client.transport().take_requests();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].method(), HttpMethod::Get);
    assert!(reqs[0].body().is_none());

    let custom_ep = EndpointOptions::official(Environment::Testnet)
      .with_rest_url("https://pacifica.example/api/v1");
    let async_client = AsyncHttpClient::from_endpoint_options(
      &custom_ep,
      MockHttp::new(vec![Ok(raw_response(200, info_body))]),
    )
    .unwrap()
    .with_api_key("pf-live-key");
    let async_markets = block_on(async_client.execute(&GetMarketInfo::new())).unwrap();
    assert_eq!(async_markets.len(), 1);
    let reqs = async_client.transport().take_requests();
    assert_eq!(reqs[0].url(), "https://pacifica.example/api/v1/info");
    let key_hdr = reqs[0].headers().get(PF_API_KEY_HEADER).unwrap();
    assert_eq!(key_hdr.to_str().unwrap(), "pf-live-key");
    assert!(key_hdr.is_sensitive());
  }

  #[derive(Debug)]
  struct MockWs {
    sent: Vec<WsFrame>,
    inbound: VecDeque<Option<WsFrame>>,
    closed: bool,
  }

  impl MockWs {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        sent: Vec::new(),
        inbound: inbound.into(),
        closed: false,
      }
    }
  }

  impl SyncWsTransport for MockWs {
    type Error = MockErr;

    fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
      self.sent.push(frame);
      Ok(())
    }

    fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
      Ok(self.inbound.pop_front().unwrap_or(Some(WsFrame::Close)))
    }

    fn close(&mut self) -> Result<(), Self::Error> {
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
      let frame = self.inbound.pop_front().flatten();
      Box::pin(async move { Ok(frame) })
    }

    fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
      let res = SyncWsTransport::close(self);
      Box::pin(async move { res })
    }
  }

  struct MockWsConnector {
    seen_url: Mutex<Option<String>>,
    seen_key: Mutex<Option<String>>,
    inbound: Mutex<Vec<Option<WsFrame>>>,
  }

  impl MockWsConnector {
    fn new(inbound: Vec<Option<WsFrame>>) -> Self {
      Self {
        seen_url: Mutex::new(None),
        seen_key: Mutex::new(None),
        inbound: Mutex::new(inbound),
      }
    }
  }

  impl SyncWsConnector for MockWsConnector {
    type Transport = MockWs;

    fn connect(
      &self,
      options: &ResolvedWsConnectOptions,
    ) -> Result<Self::Transport, <Self::Transport as SyncWsTransport>::Error> {
      *self.seen_url.lock().unwrap() = Some(options.ws_url().to_owned());
      *self.seen_key.lock().unwrap() = options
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
    ) -> BoxWsFuture<'a, Result<Self::Transport, <Self::Transport as AsyncWsTransport>::Error>>
    {
      let res = SyncWsConnector::connect(self, options);
      Box::pin(async move { res })
    }
  }

  #[test]
  fn sync_and_async_ws_clients_connect_subscribe_sync_budget_and_close() {
    let options = WsClientOptions::mainnet()
      .with_compress_deflate(true)
      .with_api_key("ws-api-secret");
    assert!(!format!("{options:?}").contains("ws-api-secret"));

    let sub = WsSubscribeSource::Bbo(WsSymbolSubscription::new(Symbol::from_static("BTC")));
    let connector = MockWsConnector::new(vec![
      Some(WsFrame::Ping(vec![1, 2, 3])),
      Some(WsFrame::Text(
        r#"{"channel":"subscribe","data":{"source":"bbo","symbol":"BTC"}}"#.to_owned(),
      )),
      Some(WsFrame::Text(
        r#"{"code":200,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1749223026120,"type":"create_order","data":{"i":999,"s":"BTC"},"rl":{"r":9994,"q":10000,"t":1000}}"#.to_owned(),
      )),
      Some(WsFrame::Close),
    ]);

    let mut client = SyncWsClient::connect(&connector, &options).unwrap();
    assert_eq!(
      connector.seen_url.lock().unwrap().as_deref(),
      Some("wss://ws.pacifica.fi/ws?compress=deflate")
    );
    assert_eq!(
      connector.seen_key.lock().unwrap().as_deref(),
      Some("ws-api-secret")
    );
    assert_eq!(client.endpoints().environment(), Environment::Mainnet);
    assert!(client.subscribe(sub.clone()).unwrap());

    let ev0 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert_eq!(ev0, WsSessionEvent::Connected);

    let ev1 = client
      .next_event(Some(Duration::from_millis(50)))
      .unwrap()
      .unwrap();
    assert_eq!(ev1, WsSessionEvent::Subscribed(sub));
    assert!(
      client
        .transport()
        .sent
        .contains(&WsFrame::Pong(vec![1, 2, 3]))
    );

    let mut budget = CreditBudget::unidentified_default();
    let ev2 = client
      .next_event_with_budget(Some(Duration::from_millis(50)), &mut budget)
      .unwrap()
      .unwrap();
    assert!(ev2.is_action_ok());
    assert_eq!(budget.remaining(0), DeciCredits::new(9_994));

    let err = client.next_event(None).unwrap_err();
    assert!(matches!(err, WsClientError::Closed));
    client.close().unwrap();
    assert!(client.transport().closed);

    // Async mirror.
    let async_conn = MockWsConnector::new(vec![
      Some(WsFrame::Text(r#"{"channel":"pong"}"#.to_owned())),
      Some(WsFrame::Close),
    ]);
    let mut async_client = block_on(AsyncWsClient::connect(
      &async_conn,
      &WsClientOptions::testnet(),
    ))
    .unwrap();
    assert_eq!(async_client.endpoints(), &Endpoints::testnet());
    assert_eq!(
      block_on(async_client.next_event()).unwrap(),
      WsSessionEvent::Connected
    );
    assert_eq!(
      block_on(async_client.next_event()).unwrap(),
      WsSessionEvent::Pong
    );
    assert!(block_on(async_client.next_event()).unwrap_err().is_closed());
    block_on(async_client.close()).unwrap();
    assert!(async_client.transport().closed);
  }
}
