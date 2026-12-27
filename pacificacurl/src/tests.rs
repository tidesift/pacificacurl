use super::VERSION;

#[cfg(all(feature = "std", feature = "transport", feature = "serde"))]
mod offline;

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
    let parsed = parse_rate_limit_headers(resp.headers());
    assert_eq!(parsed.remaining(), Some(DeciCredits::new(990)));
    assert_eq!(parsed.reset_secs(), Some(33));
    assert_eq!(parsed.quota(), Some(DeciCredits::new(1_000)));
    assert_eq!(parsed.window_secs(), Some(60));
    assert_eq!(
      parsed.retry_after(),
      Some(core::time::Duration::from_secs(12))
    );

    // `FailedResponse` converts into `HttpClientError::Decode` and is re-exported at crate and
    // `http` module level even without `serde`.
    let failed: crate::FailedResponse<pacificacurl_proto::DecodeError> =
      raw_response_with_headers(400, HeaderMap::new(), b"bad")
        .decode_with(|_| {
          Err::<(), _>(pacificacurl_proto::DecodeError::InvalidUtf8(
            Utf8Bytes::from_static("invalid utf-8"),
          ))
        })
        .unwrap_err();
    fn as_http_reexport(
      failed: crate::FailedResponse<pacificacurl_proto::DecodeError>,
    ) -> crate::http::FailedResponse<pacificacurl_proto::DecodeError> {
      failed
    }
    let err: crate::HttpClientError<MockErr> = as_http_reexport(failed).into();
    assert!(err.is_decode());
    assert!(err.to_string().contains("(HTTP 400)"));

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
    CreditBudget, DecodeError, EndpointOptions, Endpoints, Environment, HttpMethod, WsSessionEvent,
    http::market::GetMarketInfo, network::PF_API_KEY_HEADER,
  };
  use pacificacurl_types::{
    DeciCredits, ErrorId, Symbol,
    ws::{WsSubscribeSource, WsSymbolSubscription},
  };
  use tidecurl_transport::{
    AsyncHttpTransport, AsyncWsConnector, AsyncWsTransport, BoxHttpFuture, BoxWsFuture,
    RawHttpRequest, RawHttpResponse, ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector,
    SyncWsTransport, WsFrame,
    http_types::{
      HeaderMap, HeaderName, HeaderValue, StatusCode, Version,
      header::{CONTENT_TYPE, RETRY_AFTER, SET_COOKIE},
    },
  };

  use crate::{
    FailedResponse,
    http::{AsyncHttpClient, HttpClientError, SyncHttpClient, parse_rate_limit_headers},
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
    raw_response_with_headers(status, HeaderMap::new(), body)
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
  fn sync_and_async_http_clients_execute_market_info() {
    let info_body = br#"{"success":true,"data":[{"symbol":"BTC","tick_size":"1","min_tick":"0","max_tick":"1000000","lot_size":"0.00001","max_leverage":50,"isolated_only":false,"min_order_size":"10","max_order_size":"5000000","funding_rate":"0.0000125","next_funding_rate":"0.0000125","created_at":1748881333944}],"error":null,"code":null}"#;
    let mock = MockHttp::new(vec![
      Ok(raw_response(200, info_body)),
      Err(MockErr("connection refused")),
    ]);
    let client = SyncHttpClient::official(Environment::Mainnet, mock);
    let markets_resp = client.execute(&GetMarketInfo::new()).unwrap();
    assert_eq!(markets_resp.status(), StatusCode::OK);
    let markets = markets_resp.into_body();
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
    let async_markets_resp = block_on(async_client.execute(&GetMarketInfo::new())).unwrap();
    assert_eq!(async_markets_resp.status(), StatusCode::OK);
    let async_markets = async_markets_resp.into_body();
    assert_eq!(async_markets.len(), 1);
    let reqs = async_client.transport().take_requests();
    assert_eq!(reqs[0].url(), "https://pacifica.example/api/v1/info");
    let key_hdr = reqs[0].headers().get(PF_API_KEY_HEADER).unwrap();
    assert_eq!(key_hdr.to_str().unwrap(), "pf-live-key");
    assert!(key_hdr.is_sensitive());
  }

  fn build_full_answer_fixtures() -> Vec<Result<RawHttpResponse, MockErr>> {
    let mut headers_429 = HeaderMap::new();
    headers_429.insert(RETRY_AFTER, HeaderValue::from_static("17"));
    headers_429.insert(
      HeaderName::from_static("ratelimit"),
      HeaderValue::from_static(r#""credits";r=0;t=17"#),
    );
    headers_429.insert(
      HeaderName::from_static("ratelimit-policy"),
      HeaderValue::from_static(r#""credits";q=1000;w=60"#),
    );
    let body_429 = br#"{"success":false,"data":null,"error":"rate limit exceeded","code":429,"error_id":"rate_limit_exceeded"}"#;

    let mut headers_202 = HeaderMap::new();
    headers_202.insert(
      CONTENT_TYPE,
      HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers_202.insert(
      HeaderName::from_static("x-edge-action"),
      HeaderValue::from_static("challenge"),
    );
    let body_202 = b"<!DOCTYPE html><html><body>challenge</body></html>";

    let mut headers_200_html = HeaderMap::new();
    headers_200_html.insert(
      CONTENT_TYPE,
      HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers_200_html.insert(
      HeaderName::from_static("x-cache"),
      HeaderValue::from_static("Error from cloudfront"),
    );
    let body_200_html = b"<!DOCTYPE html><html><body>maintenance</body></html>";

    let mut headers_403 = HeaderMap::new();
    headers_403.insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
    headers_403.insert(
      HeaderName::from_static("x-cache"),
      HeaderValue::from_static("Error from cloudfront"),
    );
    headers_403.insert(
      SET_COOKIE,
      HeaderValue::from_static("session=secret-cookie-value"),
    );
    let body_403 =
      b"<html><head><title>403 ERROR</title></head><body>CloudFront blocked</body></html>";

    let mut headers_ok = HeaderMap::new();
    headers_ok.insert(
      HeaderName::from_static("ratelimit"),
      HeaderValue::from_static(r#""credits";r=985;t=42"#),
    );
    headers_ok.insert(
      HeaderName::from_static("ratelimit-policy"),
      HeaderValue::from_static(r#""credits";q=1000;w=60"#),
    );
    headers_ok.insert(
      HeaderName::from_static("x-request-id"),
      HeaderValue::from_static("req-pacifica-1"),
    );
    let body_ok = br#"{"success":true,"data":[{"symbol":"BTC","tick_size":"1","min_tick":"0","max_tick":"1000000","lot_size":"0.00001","max_leverage":50,"isolated_only":false,"min_order_size":"10","max_order_size":"5000000","funding_rate":"0.0000125","next_funding_rate":"0.0000125","created_at":1748881333944}],"error":null,"code":null}"#;

    vec![
      Ok(raw_response_with_headers(429, headers_429, body_429)),
      Ok(raw_response_with_headers(202, headers_202, body_202)),
      Ok(raw_response_with_headers(
        200,
        headers_200_html,
        body_200_html,
      )),
      Ok(raw_response_with_headers(403, headers_403, body_403)),
      Ok(raw_response_with_headers(200, headers_ok, body_ok)),
    ]
  }

  fn expect_decode(err: HttpClientError<MockErr>) -> FailedResponse<DecodeError> {
    match err {
      HttpClientError::Decode(failed) => failed,
      other => panic!("expected HttpClientError::Decode, got {other:?}"),
    }
  }

  fn assert_429_failed(err: HttpClientError<MockErr>) {
    assert!(err.to_string().contains("(HTTP 429)"));
    assert!(std::error::Error::source(&err).is_some());
    let failed = expect_decode(err);
    assert_eq!(failed.response().status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(failed.response().status_code(), 429);
    assert_eq!(
      failed.response().retry_after(),
      Some(Duration::from_secs(17))
    );
    assert_eq!(
      failed.response().body(),
      br#"{"success":false,"data":null,"error":"rate limit exceeded","code":429,"error_id":"rate_limit_exceeded"}"#
    );

    let rl = parse_rate_limit_headers(failed.response().headers());
    assert_eq!(rl.remaining(), Some(DeciCredits::new(0)));
    assert_eq!(rl.reset_secs(), Some(17));
    assert_eq!(rl.quota(), Some(DeciCredits::new(1_000)));
    assert_eq!(rl.window_secs(), Some(60));
    assert_eq!(rl.retry_after(), Some(Duration::from_secs(17)));

    match failed.error() {
      DecodeError::Api(api) => {
        assert!(api.is_rate_limit());
        assert_eq!(api.status(), 429);
        assert_eq!(api.code(), Some(429));
        assert_eq!(api.error_id(), Some(&ErrorId::RateLimitExceeded));
        assert_eq!(api.message(), "rate limit exceeded");
      }
      other => panic!("expected DecodeError::Api, got {other:?}"),
    }
  }

  fn assert_202_html_failed(err: HttpClientError<MockErr>) {
    let failed = expect_decode(err);
    assert!(failed.error().is_json());
    assert_eq!(failed.response().status(), StatusCode::ACCEPTED);
    assert_eq!(
      failed.response().header_str(&CONTENT_TYPE),
      Some("text/html; charset=utf-8")
    );
    assert_eq!(
      failed
        .response()
        .headers()
        .get("x-edge-action")
        .and_then(|v| v.to_str().ok()),
      Some("challenge")
    );
    assert_eq!(
      failed.response().body(),
      b"<!DOCTYPE html><html><body>challenge</body></html>"
    );
    assert!(!format!("{failed:?}").contains("<!DOCTYPE html>"));
  }

  fn assert_200_html_failed(err: HttpClientError<MockErr>) {
    let failed = expect_decode(err);
    assert!(failed.error().is_json());
    assert_eq!(failed.response().status(), StatusCode::OK);
    assert_eq!(
      failed.response().header_str(&CONTENT_TYPE),
      Some("text/html; charset=utf-8")
    );
    assert_eq!(
      failed
        .response()
        .headers()
        .get("x-cache")
        .and_then(|v| v.to_str().ok()),
      Some("Error from cloudfront")
    );
    assert_eq!(
      failed.response().body(),
      b"<!DOCTYPE html><html><body>maintenance</body></html>"
    );
  }

  fn assert_403_html_failed(err: HttpClientError<MockErr>) {
    let failed = expect_decode(err);
    assert!(failed.error().is_http_status());
    assert_eq!(failed.response().status(), StatusCode::FORBIDDEN);
    assert_eq!(
      failed.response().header_str(&CONTENT_TYPE),
      Some("text/html")
    );
    assert_eq!(
      failed
        .response()
        .headers()
        .get("x-cache")
        .and_then(|v| v.to_str().ok()),
      Some("Error from cloudfront")
    );
    let expected_html =
      b"<html><head><title>403 ERROR</title></head><body>CloudFront blocked</body></html>";
    assert_eq!(failed.response().body(), expected_html);

    let raw_dbg = format!("{:?}", failed.response());
    assert!(!raw_dbg.contains("CloudFront blocked"));
    assert!(!raw_dbg.contains("secret-cookie-value"));
    assert!(!format!("{failed:?}").contains("secret-cookie-value"));

    let (decode_err, raw) = failed.into_parts();
    assert!(decode_err.is_http_status());
    assert_eq!(raw.body(), expected_html);
  }

  #[test]
  fn sync_http_client_keeps_whole_response_on_success_and_failures() {
    let client = SyncHttpClient::official(
      Environment::Mainnet,
      MockHttp::new(build_full_answer_fixtures()),
    );

    assert_429_failed(client.execute(&GetMarketInfo::new()).unwrap_err());
    assert_202_html_failed(client.execute(&GetMarketInfo::new()).unwrap_err());
    assert_200_html_failed(client.execute(&GetMarketInfo::new()).unwrap_err());
    assert_403_html_failed(client.execute(&GetMarketInfo::new()).unwrap_err());

    let response = client.execute(&GetMarketInfo::new()).unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.version(), Version::HTTP_11);
    assert_eq!(
      response
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok()),
      Some("req-pacifica-1")
    );
    let rl = parse_rate_limit_headers(response.headers());
    assert_eq!(rl.remaining(), Some(DeciCredits::new(985)));
    assert_eq!(rl.reset_secs(), Some(42));
    assert_eq!(rl.quota(), Some(DeciCredits::new(1_000)));
    assert_eq!(rl.window_secs(), Some(60));
    assert_eq!(rl.retry_after(), None);

    let markets = response.into_body();
    assert_eq!(markets.len(), 1);
    assert_eq!(markets[0].symbol().as_str(), "BTC");
  }

  #[test]
  fn async_http_client_keeps_whole_response_on_success_and_failures() {
    let client = AsyncHttpClient::official(
      Environment::Mainnet,
      MockHttp::new(build_full_answer_fixtures()),
    );

    assert_429_failed(block_on(client.execute(&GetMarketInfo::new())).unwrap_err());
    assert_202_html_failed(block_on(client.execute(&GetMarketInfo::new())).unwrap_err());
    assert_200_html_failed(block_on(client.execute(&GetMarketInfo::new())).unwrap_err());
    assert_403_html_failed(block_on(client.execute(&GetMarketInfo::new())).unwrap_err());

    let response = block_on(client.execute(&GetMarketInfo::new())).unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.version(), Version::HTTP_11);
    assert_eq!(
      response
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok()),
      Some("req-pacifica-1")
    );
    let rl = parse_rate_limit_headers(response.headers());
    assert_eq!(rl.remaining(), Some(DeciCredits::new(985)));
    assert_eq!(rl.reset_secs(), Some(42));
    assert_eq!(rl.quota(), Some(DeciCredits::new(1_000)));
    assert_eq!(rl.window_secs(), Some(60));
    assert_eq!(rl.retry_after(), None);

    let markets = response.into_body();
    assert_eq!(markets.len(), 1);
    assert_eq!(markets[0].symbol().as_str(), "BTC");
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
