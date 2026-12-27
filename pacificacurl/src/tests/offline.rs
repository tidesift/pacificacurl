use core::{
  fmt,
  future::Future,
  pin::Pin,
  sync::atomic::{AtomicUsize, Ordering},
  task::{Context, Poll, Waker},
  time::Duration,
};

use crate::{
  http::{HttpClientError, SyncHttpClient},
  proto::{
    BookApplyOutcome, DecodeError, DefaultJsonCodec, EncodeError, Environment, HttpOperation,
    JsonCodec, L2BookState, WsOutbound, WsSession, WsSessionConfig, WsSessionEvent,
    auth::canonicalize_signing_document,
    http::trading::{
      PostBatchOrders, PostCancelAllOrders, PostCreateLimitOrder, PostCreateMarketOrder,
      PostCreateStopOrder, PostEditOrder, PostPositionTpSl,
    },
    ws::HeartbeatConfig,
  },
  types::{
    BuilderCode, ClientOrderId, Decimal, LastId, OperationType, OrderId, OrderSide, SolanaPubkey,
    SolanaSignature, Symbol, ThinVec, TimeInForce, TimestampMs, TriggerPriceType, WsRequestId,
    rest::trading::{
      BatchAction, BatchOrderRequest, CancelAllOrders, CancelOrder, CancelStopOrder,
      CreateLimitOrder, CreateMarketOrder, CreateStopOrder, EditOrder, OrderCreatedResponse,
      OrderTpSl, PositionTpSl, SignedEnvelope, SigningDocument,
    },
    ws::{
      WsCreateOrderParams, WsMessage, WsSubscribeSource, WsSymbolSubscription, WsTradingAction,
      WsTradingRequest,
    },
  },
  ws::{AsyncWsClient, SyncWsClient, WsClientError, WsClientOptions},
};
use tidecurl_transport::{
  AsyncWsConnector, AsyncWsTransport, BoxWsFuture, RawHttpRequest, RawHttpResponse,
  ResolvedWsConnectOptions, SyncHttpTransport, SyncWsConnector, SyncWsTransport, WsFrame,
  http_types::{HeaderMap, StatusCode, Version},
};

const ACCOUNT: &str = "11111111111111111111111111111111";
const SIGNATURE: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const CLIENT_ID: &str = "12345678-1234-1234-1234-123456789abc";
const REQUEST_1: &str = "00000000-0000-4000-8000-000000000001";
const REQUEST_2: &str = "00000000-0000-4000-8000-000000000002";

fn dec(value: &str) -> Decimal {
  Decimal::from_str_exact(value).unwrap()
}

fn envelope<T>(data: T) -> SignedEnvelope<T> {
  SignedEnvelope::new(
    SolanaPubkey::try_new(ACCOUNT).unwrap(),
    SolanaSignature::try_new(SIGNATURE).unwrap(),
    TimestampMs::new(1_748_970_123_456),
    data,
  )
  .with_expiry_window(5_000)
}

fn client_id() -> ClientOrderId {
  ClientOrderId::try_new_uuid(CLIENT_ID).unwrap()
}

fn limit_order() -> CreateLimitOrder {
  CreateLimitOrder::new(
    Symbol::from_static("BTC"),
    dec("100000.5"),
    dec("0.1"),
    OrderSide::Bid,
    TimeInForce::Alo,
  )
  .with_reduce_only(true)
  .with_client_order_id(client_id())
}

fn market_order() -> CreateMarketOrder {
  CreateMarketOrder::new(
    Symbol::from_static("BTC"),
    dec("0.1"),
    OrderSide::Ask,
    dec("0.5"),
  )
  .with_reduce_only(true)
}

fn edit_order() -> EditOrder {
  EditOrder::new(Symbol::from_static("BTC"), dec("90000"), dec("0.5"))
}

fn cancel_order() -> CancelOrder {
  CancelOrder::new(Symbol::from_static("BTC")).with_order_id(OrderId::new(42069))
}

fn batch(actions: impl IntoIterator<Item = BatchAction>) -> PostBatchOrders {
  PostBatchOrders::new(BatchOrderRequest::new(
    actions.into_iter().collect::<ThinVec<_>>(),
  ))
}

fn two_action_batch() -> PostBatchOrders {
  batch([
    BatchAction::CreateLimit(Box::new(envelope(limit_order()))),
    BatchAction::Cancel(Box::new(envelope(cancel_order()))),
  ])
}

#[test]
fn standalone_stop_signing_and_post_share_nested_order() {
  let codec = DefaultJsonCodec::default();
  let stop = CreateStopOrder::new(
    Symbol::from_static("BTC"),
    OrderSide::Bid,
    dec("0.1"),
    dec("48000"),
  )
  .with_price(dec("47950"))
  .with_trigger_price_type(TriggerPriceType::MarkPrice)
  .with_reduce_only(true);
  let doc = SigningDocument::new(
    &stop,
    5_000,
    TimestampMs::new(1_748_970_123_456),
    OperationType::CreateStopOrder,
  );
  assert_eq!(
    canonicalize_signing_document(&doc, &codec).unwrap(),
    br#"{"data":{"reduce_only":true,"side":"bid","stop_order":{"amount":"0.1","limit_price":"47950","stop_price":"48000","trigger_price_type":"mark_price"},"symbol":"BTC"},"expiry_window":5000,"timestamp":1748970123456,"type":"create_stop_order"}"#
  );
  let op = PostCreateStopOrder::new(envelope(stop.clone()));
  let encoded = op.encode(&codec).unwrap();
  let expected = format!(
    r#"{{"account":"{ACCOUNT}","expiry_window":5000,"reduce_only":true,"side":"bid","signature":"{SIGNATURE}","stop_order":{{"amount":"0.1","limit_price":"47950","stop_price":"48000","trigger_price_type":"mark_price"}},"symbol":"BTC","timestamp":1748970123456}}"#
  );
  assert_eq!(encoded.body().as_bytes(), expected.as_bytes());

  let flat = br#"{"symbol":"BTC","side":"bid","amount":"0.1","stop_price":"48000","price":"47950","trigger_price_type":"mark_price","reduce_only":true}"#;
  let nested = br#"{"symbol":"BTC","side":"bid","stop_order":{"amount":"0.1","stop_price":"48000","limit_price":"47950","trigger_price_type":"mark_price"},"reduce_only":true}"#;
  assert_eq!(codec.decode_slice::<CreateStopOrder>(flat).unwrap(), stop);
  assert_eq!(codec.decode_slice::<CreateStopOrder>(nested).unwrap(), stop);
  let mixed = br#"{"symbol":"BTC","side":"bid","amount":"0.1","stop_order":{"amount":"0.1","stop_price":"48000"}}"#;
  assert!(codec.decode_slice::<CreateStopOrder>(mixed).is_err());
  for misplaced in [
    br#"{"symbol":"BTC","side":"bid","stop_order":{"amount":"0.1","stop_price":"48000","price":"47950"}}"#.as_slice(),
    br#"{"symbol":"BTC","side":"bid","stop_order":{"amount":"0.1","stop_price":"48000"},"limit_price":"47950"}"#,
    br#"{"symbol":"BTC","side":"bid","amount":"0.1","stop_price":"48000","limit_price":"47950"}"#,
    br#"{"symbol":"BTC","side":"bid","amount":"0.1","stop_price":"48000","limit_price":null}"#,
  ] {
    assert!(codec.decode_slice::<CreateStopOrder>(misplaced).is_err());
  }

  let market = CreateStopOrder::new(
    Symbol::from_static("BTC"),
    OrderSide::Ask,
    dec("0.1"),
    dec("48000"),
  )
  .with_client_order_id(client_id())
  .with_builder_code(BuilderCode::from_static("builder"))
  .with_fee_rate(dec("0.01"));
  let encoded = PostCreateStopOrder::new(envelope(market))
    .encode(&codec)
    .unwrap();
  let body = core::str::from_utf8(encoded.body().as_bytes()).unwrap();
  assert!(body.contains(r#""builder_code":"builder","expiry_window":5000,"fee_rate":"0.01""#));
  assert!(body.contains(r#""stop_order":{"amount":"0.1","client_order_id":"12345678-1234-1234-1234-123456789abc","stop_price":"48000"}"#));
  assert!(!body.contains("limit_price"));
  assert!(!body.contains(r#""price":"#));
  let zero_size = CreateStopOrder::new(
    Symbol::from_static("BTC"),
    OrderSide::Bid,
    Decimal::ZERO,
    dec("48000"),
  );
  assert!(matches!(
    PostCreateStopOrder::new(envelope(zero_size)).encode(&codec),
    Err(EncodeError::InvalidParameter(_))
  ));
}

#[test]
fn rest_batch_uses_documented_action_tags_and_bounds() {
  let codec = DefaultJsonCodec::default();
  let actions = [
    BatchAction::CreateLimit(Box::new(envelope(limit_order()))),
    BatchAction::CreateMarket(Box::new(envelope(market_order()))),
    BatchAction::Edit(Box::new(envelope(
      edit_order().with_order_id(OrderId::new(123)),
    ))),
    BatchAction::Cancel(Box::new(envelope(cancel_order()))),
    BatchAction::CancelStop(Box::new(envelope(
      CancelStopOrder::new(Symbol::from_static("BTC")).with_order_id(OrderId::new(99)),
    ))),
  ];
  assert_eq!(actions[0].operation_type(), OperationType::CreateOrder);
  assert_eq!(
    actions[1].operation_type(),
    OperationType::CreateMarketOrder
  );
  assert_eq!(actions[2].operation_type(), OperationType::EditOrder);
  assert_eq!(actions[3].operation_type(), OperationType::CancelOrder);
  assert_eq!(actions[4].operation_type(), OperationType::CancelStopOrder);
  let encoded = batch(actions.clone()).encode(&codec).unwrap();
  let body = core::str::from_utf8(encoded.body().as_bytes()).unwrap();
  let mut previous = 0;
  let mut entries = Vec::new();
  for tag in [
    "Create",
    "CreateMarket",
    "Edit",
    "Cancel",
    "CancelStopOrder",
  ] {
    let token = format!("\"type\":\"{tag}\"");
    let position = body[previous..].find(&token).unwrap() + previous;
    entries.push(&body[previous..position]);
    previous = position + token.len();
  }
  for field in [
    r#""price":"100000.5""#,
    r#""amount":"0.1""#,
    r#""tif":"ALO""#,
    r#""client_order_id":"12345678-1234-1234-1234-123456789abc""#,
    r#""reduce_only":true"#,
    r#""side":"bid""#,
  ] {
    assert!(
      entries[0].contains(field),
      "missing {field} in {}",
      entries[0]
    );
  }
  for field in [
    r#""amount":"0.1""#,
    r#""slippage_percent":"0.5""#,
    r#""reduce_only":true"#,
    r#""side":"ask""#,
  ] {
    assert!(
      entries[1].contains(field),
      "missing {field} in {}",
      entries[1]
    );
  }
  assert!(entries[2].contains(r#""order_id":123"#));
  assert!(entries[3].contains(r#""order_id":42069"#));
  assert!(entries[4].contains(r#""order_id":99"#));
  let precise = CreateLimitOrder::new(
    Symbol::from_static("BTC"),
    dec("100001"),
    dec("0.00002"),
    OrderSide::Bid,
    TimeInForce::Gtc,
  );
  let encoded = PostCreateLimitOrder::new(envelope(precise))
    .encode(&codec)
    .unwrap();
  let precise_body = core::str::from_utf8(encoded.body().as_bytes()).unwrap();
  assert!(precise_body.contains(r#""price":"100001""#));
  assert!(precise_body.contains(r#""amount":"0.00002""#));
  assert!(matches!(
    batch([]).encode(&codec),
    Err(EncodeError::InvalidParameter(_))
  ));
  let repeated = BatchAction::Cancel(Box::new(envelope(cancel_order())));
  assert!(batch([repeated.clone()]).encode(&codec).is_ok());
  let ten = batch((0..10).map(|_| repeated.clone()))
    .encode(&codec)
    .unwrap();
  assert_eq!(
    core::str::from_utf8(ten.body().as_bytes())
      .unwrap()
      .matches(r#""type":"Cancel""#)
      .count(),
    10
  );
  assert!(matches!(
    batch((0..11).map(|_| repeated.clone())).encode(&codec),
    Err(EncodeError::InvalidParameter(_))
  ));
  let cancel_all = CancelAllOrders::new(true, false);
  assert!(matches!(
    batch([BatchAction::CancelAll(Box::new(envelope(
      cancel_all.clone()
    )))])
    .encode(&codec),
    Err(EncodeError::InvalidParameter(_))
  ));
  assert!(
    PostCancelAllOrders::new(envelope(cancel_all))
      .encode(&codec)
      .is_ok()
  );
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MockError;
impl fmt::Display for MockError {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str("mock transport failure")
  }
}
impl std::error::Error for MockError {}

struct MockHttp {
  calls: AtomicUsize,
  body: &'static [u8],
}
impl SyncHttpTransport for MockHttp {
  type Error = MockError;
  fn send(&self, _request: RawHttpRequest) -> Result<RawHttpResponse, Self::Error> {
    self.calls.fetch_add(1, Ordering::SeqCst);
    Ok(RawHttpResponse::new(
      StatusCode::OK,
      Version::HTTP_11,
      HeaderMap::new(),
      self.body.to_vec(),
    ))
  }
}

#[test]
fn position_side_is_required_before_dispatch() {
  let codec = DefaultJsonCodec::default();
  let client = SyncHttpClient::official(
    Environment::Mainnet,
    MockHttp {
      calls: AtomicUsize::new(0),
      body: b"{}",
    },
  );
  let tp =
    PositionTpSl::new(Symbol::from_static("BTC")).with_take_profit(OrderTpSl::new(dec("55000")));
  assert!(matches!(
    client.execute(&PostPositionTpSl::new(envelope(tp.clone()))),
    Err(HttpClientError::Encode(EncodeError::InvalidParameter(_)))
  ));
  for side in [OrderSide::Bid, OrderSide::Ask] {
    let encoded = PostPositionTpSl::new(envelope(tp.clone().with_side(side)))
      .encode(&codec)
      .unwrap();
    let text = core::str::from_utf8(encoded.body().as_bytes()).unwrap();
    assert!(text.contains(if side == OrderSide::Bid {
      r#""side":"bid""#
    } else {
      r#""side":"ask""#
    }));
  }
  assert_eq!(client.transport().calls.load(Ordering::SeqCst), 0);
}

#[test]
fn edit_selector_is_unambiguous_before_dispatch() {
  let codec = DefaultJsonCodec::default();
  let client = SyncHttpClient::official(
    Environment::Mainnet,
    MockHttp {
      calls: AtomicUsize::new(0),
      body: b"{}",
    },
  );
  let both = edit_order()
    .with_order_id(OrderId::new(123))
    .with_client_order_id(client_id());
  assert!(matches!(
    client.execute(&PostEditOrder::new(envelope(both.clone()))),
    Err(HttpClientError::Encode(EncodeError::InvalidParameter(_)))
  ));
  assert!(matches!(
    batch([BatchAction::Edit(Box::new(envelope(both)))]).encode(&codec),
    Err(EncodeError::InvalidParameter(_))
  ));
  assert!(matches!(
    PostEditOrder::new(envelope(edit_order())).encode(&codec),
    Err(EncodeError::InvalidParameter(_))
  ));
  assert!(
    PostEditOrder::new(envelope(edit_order().with_order_id(OrderId::new(123))))
      .encode(&codec)
      .is_ok()
  );
  assert!(
    PostEditOrder::new(envelope(edit_order().with_client_order_id(client_id())))
      .encode(&codec)
      .is_ok()
  );
  assert_eq!(client.transport().calls.load(Ordering::SeqCst), 0);
}

fn assert_order_ack<O: HttpOperation<Response = OrderCreatedResponse>>(operation: &O) {
  let codec = DefaultJsonCodec::default();
  assert_eq!(
    operation
      .decode(200, br#"{"order_id":12345}"#, &codec)
      .unwrap()
      .order_id(),
    OrderId::new(12345)
  );
  assert_eq!(
    operation
      .decode(
        200,
        br#"{"success":true,"data":{"order_id":12345},"error":null,"code":null}"#,
        &codec
      )
      .unwrap()
      .order_id(),
    OrderId::new(12345)
  );
  for body in [
    br#"{"success":false,"order_id":12345,"error":"rejected"}"#.as_slice(),
    br#"{"error":"rejected","order_id":12345}"#,
    br#"{"success":true,"order_id":12345}"#,
    br#"{"order_id":"12345"}"#,
    br#"[12345]"#,
    br#"{}"#,
    br#"{"order_id":12345,"extra":true}"#,
  ] {
    assert!(
      operation.decode(200, body, &codec).is_err(),
      "accepted {}",
      String::from_utf8_lossy(body)
    );
  }
  assert!(
    operation
      .decode(400, br#"{"order_id":12345}"#, &codec)
      .is_err()
  );
}

#[test]
fn documented_bare_order_and_cancel_all_acknowledgments_are_endpoint_specific() {
  assert_order_ack(&PostCreateLimitOrder::new(envelope(limit_order())));
  assert_order_ack(&PostCreateMarketOrder::new(envelope(market_order())));
  assert_order_ack(&PostCreateStopOrder::new(envelope(CreateStopOrder::new(
    Symbol::from_static("BTC"),
    OrderSide::Bid,
    dec("0.1"),
    dec("48000"),
  ))));
  assert_order_ack(&PostEditOrder::new(envelope(
    edit_order().with_order_id(OrderId::new(123)),
  )));
  let codec = DefaultJsonCodec::default();
  let op = PostCancelAllOrders::new(envelope(CancelAllOrders::new(true, false)));
  assert_eq!(
    op.decode(200, br#"{"cancelled_count":5}"#, &codec)
      .unwrap()
      .cancelled_count(),
    5
  );
  assert_eq!(
    op.decode(
      200,
      br#"{"success":true,"data":{"cancelled_count":5},"error":null,"code":null}"#,
      &codec
    )
    .unwrap()
    .cancelled_count(),
    5
  );
  for body in [
    br#"{"success":false,"cancelled_count":5,"error":"rejected"}"#.as_slice(),
    br#"{"error":"rejected","cancelled_count":5}"#,
    br#"{"cancelled_count":"5"}"#,
    br#"[5]"#,
    br#"{}"#,
    br#"{"cancelled_count":5,"extra":true}"#,
  ] {
    assert!(op.decode(200, body, &codec).is_err());
  }
  assert!(op.decode(400, br#"{"cancelled_count":5}"#, &codec).is_err());
}

#[test]
fn batch_requires_complete_successful_positional_results() {
  let codec = DefaultJsonCodec::default();
  let op = two_action_batch();
  let mixed = br#"{"success":true,"data":{"results":[{"success":true,"order_id":645953,"error":null},{"success":false,"order_id":null,"error":"Order not found"}]},"error":null,"code":null}"#;
  match op.decode(200, mixed, &codec).unwrap_err() {
    DecodeError::Api(api) => {
      assert_eq!(api.status(), 200);
      assert_eq!(api.code(), None);
      assert_eq!(api.message(), "batch action 2 of 2 failed: Order not found");
    }
    other => panic!("expected positional API error, got {other:?}"),
  }
  let success = br#"{"success":true,"data":{"results":[{"success":true,"order_id":645953,"error":null},{"success":true,"order_id":null,"error":null}]},"error":null,"code":null}"#;
  assert!(op.decode(200, success, &codec).is_ok());
  let first_failure = br#"{"success":true,"data":{"results":[{"success":false,"order_id":null,"error":"first failed"},{"success":true,"order_id":645953,"error":null}]},"error":null,"code":null}"#;
  match op.decode(200, first_failure, &codec).unwrap_err() {
    DecodeError::Api(api) => assert_eq!(api.message(), "batch action 1 of 2 failed: first failed"),
    other => panic!("expected positional API error, got {other:?}"),
  }
  for body in [
    br#"{"success":true,"data":null}"#.as_slice(),
    br#"{"success":true,"data":{"results":[]}}"#,
    br#"{"success":true,"data":{"results":[{"success":true,"order_id":1,"error":null}]}}"#,
    br#"{"success":true,"data":{"results":[{"success":true,"order_id":1,"error":null},{"success":true,"order_id":null,"error":null},{"success":true,"order_id":2,"error":null}]}}"#,
    br#"{"success":true,"data":{"results":[{"success":true,"error":null},{"success":true,"order_id":null,"error":null}]}}"#,
    br#"{"success":true,"data":{"results":[{"success":true,"order_id":1},{"success":true,"order_id":null,"error":null}]}}"#,
    br#"{"success":true,"data":{"results":[{"success":"true","order_id":1,"error":null},{"success":true,"order_id":null,"error":null}]}}"#,
    br#"{"success":true,"data":{"results":[[true,645953,null],[true,null,null]]}}"#,
    br#"{"success":true,"data":[[true,645953,null],[true,null,null]]}"#,
    br#"{"success":true,"data":{"results":[{"success":true,"order_id":1,"error":"failed"},{"success":true,"order_id":null,"error":null}]}}"#,
    br#"{"success":false,"data":null,"error":"outer failure","code":42}"#,
  ] { assert!(op.decode(200, body, &codec).is_err(), "accepted {}", String::from_utf8_lossy(body)); }
  assert!(op.decode(400, success, &codec).is_err());
  let client = SyncHttpClient::official(
    Environment::Mainnet,
    MockHttp {
      calls: AtomicUsize::new(0),
      body: mixed,
    },
  );
  match client.execute(&op).unwrap_err() {
    HttpClientError::Decode(failed) => {
      assert_eq!(failed.response().status_code(), 200);
      assert_eq!(failed.response().body(), mixed);
      assert!(matches!(failed.error(), DecodeError::Api(_)));
    }
    other => panic!("expected preserved response, got {other:?}"),
  }
  assert_eq!(client.transport().calls.load(Ordering::SeqCst), 1);
}

#[test]
fn exact_decimal_decode_preserves_book_and_rejects_numeric_tokens() {
  let codec = DefaultJsonCodec::default();
  let mut book = L2BookState::new(Symbol::from_static("BTC"));
  let initial: WsMessage = codec
    .decode_slice(
      br#"{"channel":"book","data":{"s":"BTC","l":[[{"p":"100","a":"2","n":1}],[]],"t":1,"li":7}}"#,
    )
    .unwrap();
  assert_eq!(
    book.apply_snapshot(&initial.unwrap_book()),
    BookApplyOutcome::AppliedSnapshot
  );
  for frame in [
    br#"{"channel":"book","data":{"s":"BTC","l":[[{"p":"100","a":"0.00000000000000000000000000001","n":1}],[]],"t":2,"li":8}}"#.as_slice(),
    br#"{"data":{"s":"BTC","l":[[{"p":"100","a":"0.00000000000000000000000000001","n":1}],[]],"t":2,"li":8},"channel":"book"}"#,
  ] { assert!(codec.decode_slice::<WsMessage>(frame).is_err()); }
  assert_eq!(book.best_bid(), Some((dec("100"), dec("2"))));
  assert_eq!(book.last_id(), Some(LastId::new(7)));
  let smallest: Decimal = codec
    .decode_slice(br#""0.0000000000000000000000000001""#)
    .unwrap();
  assert_eq!(smallest.to_string(), "0.0000000000000000000000000001");
  let scaled: Decimal = codec.decode_slice(br#""100.00""#).unwrap();
  assert_eq!(scaled.scale(), 2);
  assert_eq!(scaled.to_string(), "100.00");
  let max: Decimal = codec
    .decode_slice(br#""79228162514264337593543950335""#)
    .unwrap();
  assert_eq!(max.to_string(), "79228162514264337593543950335");
  assert!(
    codec
      .decode_slice::<Decimal>(br#""79228162514264337593543950336""#)
      .is_err()
  );
  assert!(codec.decode_slice::<Decimal>(b"100.00").is_err());
  let zero: WsMessage = codec
    .decode_slice(
      br#"{"channel":"book","data":{"s":"BTC","l":[[{"p":"100","a":"0","n":1}],[]],"t":2,"li":8}}"#,
    )
    .unwrap();
  assert_eq!(
    book.apply_snapshot(&zero.unwrap_book()),
    BookApplyOutcome::AppliedSnapshot
  );
  assert_eq!(book.best_bid(), None);
  assert_eq!(book.last_id(), Some(LastId::new(8)));
}

#[test]
fn account_info_margin_used_accepts_current_and_legacy_names() {
  let codec = DefaultJsonCodec::default();
  for (field, expected) in [
    (r#","mu":"500""#, Some(dec("500"))),
    (r#","mm":"500""#, Some(dec("500"))),
    (r#","mu":"0""#, Some(Decimal::ZERO)),
    ("", None),
  ] {
    let frame = format!(
      r#"{{"channel":"account_info","data":{{"ae":"2000","as":"1500","aw":"1400","b":"1900","f":1,"sb":[],"t":1{field}}}}}"#
    );
    let message: WsMessage = codec.decode_slice(frame.as_bytes()).unwrap();
    let account = message.unwrap_account_info();
    assert_eq!(account.total_margin_used(), expected);
    assert_eq!(account.account_equity(), dec("2000"));
    assert!(account.spot_balances().is_empty());
  }
  let duplicate = br#"{"channel":"account_info","data":{"ae":"2000","as":"1500","aw":"1400","b":"1900","f":1,"mu":"500","mm":"500","sb":[],"t":1}}"#;
  assert!(codec.decode_slice::<WsMessage>(duplicate).is_err());
}

fn block_on<F: Future>(future: F) -> F::Output {
  let mut context = Context::from_waker(Waker::noop());
  let mut future = Box::pin(future);
  loop {
    match Pin::as_mut(&mut future).poll(&mut context) {
      Poll::Ready(value) => return value,
      Poll::Pending => std::thread::yield_now(),
    }
  }
}

#[derive(Debug)]
struct MockWs {
  attempts: Vec<WsFrame>,
  fail_next: bool,
}
impl SyncWsTransport for MockWs {
  type Error = MockError;
  fn send_frame(&mut self, frame: WsFrame) -> Result<(), Self::Error> {
    self.attempts.push(frame);
    if core::mem::take(&mut self.fail_next) {
      Err(MockError)
    } else {
      Ok(())
    }
  }
  fn read_frame(&mut self, _timeout: Option<Duration>) -> Result<Option<WsFrame>, Self::Error> {
    Ok(None)
  }
  fn close(&mut self) -> Result<(), Self::Error> {
    Ok(())
  }
}
impl AsyncWsTransport for MockWs {
  type Error = MockError;
  fn send_frame(&mut self, frame: WsFrame) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    let result = SyncWsTransport::send_frame(self, frame);
    Box::pin(async move { result })
  }
  fn read_frame(&mut self) -> BoxWsFuture<'_, Result<Option<WsFrame>, Self::Error>> {
    Box::pin(async { Ok(None) })
  }
  fn close(&mut self) -> BoxWsFuture<'_, Result<(), Self::Error>> {
    Box::pin(async { Ok(()) })
  }
}
struct MockConnector;
impl SyncWsConnector for MockConnector {
  type Transport = MockWs;
  fn connect(&self, _options: &ResolvedWsConnectOptions) -> Result<Self::Transport, MockError> {
    Ok(MockWs {
      attempts: Vec::new(),
      fail_next: false,
    })
  }
}
impl AsyncWsConnector for MockConnector {
  type Transport = MockWs;
  fn connect<'a>(
    &'a self,
    options: &'a ResolvedWsConnectOptions,
  ) -> BoxWsFuture<'a, Result<Self::Transport, MockError>> {
    let result = SyncWsConnector::connect(self, options);
    Box::pin(async move { result })
  }
}

fn rpc(id: &str) -> WsTradingRequest {
  WsTradingRequest::new(
    WsRequestId::try_new_uuid(id).unwrap(),
    WsTradingAction::CreateOrder(Box::new(WsCreateOrderParams::new(
      SolanaPubkey::try_new(ACCOUNT).unwrap(),
      SolanaSignature::try_new(SIGNATURE).unwrap(),
      TimestampMs::new(1_748_970_123_456),
      Symbol::from_static("BTC"),
      dec("100"),
      dec("0.1"),
      OrderSide::Bid,
      TimeInForce::Gtc,
    ))),
  )
}

fn queue_two(session: &mut WsSession) {
  let codec = DefaultJsonCodec::default();
  session.send_action(rpc(REQUEST_1), &codec).unwrap();
  session.send_action(rpc(REQUEST_2), &codec).unwrap();
}

fn subscription() -> WsSubscribeSource {
  WsSubscribeSource::Bbo(WsSymbolSubscription::new(Symbol::from_static("BTC")))
}

fn assert_one_replayed_subscription(frame: &WsFrame) {
  match frame {
    WsFrame::Text(text) => {
      assert!(text.contains(r#""method":"subscribe""#));
      assert!(text.contains(r#""source":"bbo""#));
      assert!(!text.contains(REQUEST_1));
      assert!(!text.contains(REQUEST_2));
    }
    other => panic!("expected subscription frame, got {other:?}"),
  }
}

#[test]
fn sync_failed_writes_discard_queued_actions_and_preserve_subscriptions() {
  let codec = DefaultJsonCodec::default();
  let mut client = SyncWsClient::connect(&MockConnector, &WsClientOptions::mainnet()).unwrap();
  assert_eq!(
    client.session_mut().poll_event(),
    Some(WsSessionEvent::Connected)
  );
  assert!(client.subscribe(subscription()).unwrap());
  client.transport_mut().attempts.clear();
  client.transport_mut().fail_next = true;
  queue_two(client.session_mut());
  assert!(matches!(
    client.flush_outbound(),
    Err(WsClientError::Transport(MockError))
  ));
  assert!(!client.session().is_connected());
  assert_eq!(
    client.session_mut().poll_event(),
    Some(WsSessionEvent::Disconnected)
  );
  assert_eq!(client.session().desired_subscriptions(), &[subscription()]);
  assert_eq!(client.flush_outbound().unwrap(), 0);
  assert_eq!(client.transport().attempts.len(), 1);
  client.session_mut().on_connected(1, &codec).unwrap();
  assert_eq!(client.flush_outbound().unwrap(), 1);
  assert_eq!(client.transport().attempts.len(), 2);
  assert_one_replayed_subscription(&client.transport().attempts[1]);

  let mut pong_client = SyncWsClient::connect(&MockConnector, &WsClientOptions::mainnet()).unwrap();
  pong_client.session_mut().on_ping(1, &[1, 2]);
  pong_client
    .session_mut()
    .send_action(rpc(REQUEST_1), &codec)
    .unwrap();
  pong_client.transport_mut().fail_next = true;
  assert!(matches!(
    pong_client.flush_outbound(),
    Err(WsClientError::Transport(MockError))
  ));
  assert!(!pong_client.session().is_connected());
  assert_eq!(pong_client.flush_outbound().unwrap(), 0);
  assert_eq!(
    pong_client.transport().attempts,
    vec![WsFrame::Pong(vec![1, 2])]
  );

  let mut healthy = SyncWsClient::connect(&MockConnector, &WsClientOptions::mainnet()).unwrap();
  queue_two(healthy.session_mut());
  assert_eq!(healthy.flush_outbound().unwrap(), 2);
  let frames = &healthy.transport().attempts;
  assert_eq!(frames.len(), 2);
  assert!(matches!(&frames[0], WsFrame::Text(text) if text.contains(REQUEST_1)));
  assert!(matches!(&frames[1], WsFrame::Text(text) if text.contains(REQUEST_2)));
}

#[test]
fn async_failed_writes_discard_queued_actions_and_preserve_subscriptions() {
  let codec = DefaultJsonCodec::default();
  let mut client = block_on(AsyncWsClient::connect(
    &MockConnector,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  assert_eq!(
    client.session_mut().poll_event(),
    Some(WsSessionEvent::Connected)
  );
  assert!(block_on(client.subscribe(subscription())).unwrap());
  client.transport_mut().attempts.clear();
  client.transport_mut().fail_next = true;
  queue_two(client.session_mut());
  assert!(matches!(
    block_on(client.flush_outbound()),
    Err(WsClientError::Transport(MockError))
  ));
  assert!(!client.session().is_connected());
  assert_eq!(
    client.session_mut().poll_event(),
    Some(WsSessionEvent::Disconnected)
  );
  assert_eq!(client.session().desired_subscriptions(), &[subscription()]);
  assert_eq!(block_on(client.flush_outbound()).unwrap(), 0);
  assert_eq!(client.transport().attempts.len(), 1);
  client.session_mut().on_connected(1, &codec).unwrap();
  assert_eq!(block_on(client.flush_outbound()).unwrap(), 1);
  assert_eq!(client.transport().attempts.len(), 2);
  assert_one_replayed_subscription(&client.transport().attempts[1]);

  let mut pong_client = block_on(AsyncWsClient::connect(
    &MockConnector,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  pong_client.session_mut().on_ping(1, &[1, 2]);
  pong_client
    .session_mut()
    .send_action(rpc(REQUEST_1), &codec)
    .unwrap();
  pong_client.transport_mut().fail_next = true;
  assert!(matches!(
    block_on(pong_client.flush_outbound()),
    Err(WsClientError::Transport(MockError))
  ));
  assert!(!pong_client.session().is_connected());
  assert_eq!(block_on(pong_client.flush_outbound()).unwrap(), 0);
  assert_eq!(
    pong_client.transport().attempts,
    vec![WsFrame::Pong(vec![1, 2])]
  );

  let mut healthy = block_on(AsyncWsClient::connect(
    &MockConnector,
    &WsClientOptions::mainnet(),
  ))
  .unwrap();
  queue_two(healthy.session_mut());
  assert_eq!(block_on(healthy.flush_outbound()).unwrap(), 2);
  let frames = &healthy.transport().attempts;
  assert_eq!(frames.len(), 2);
  assert!(matches!(&frames[0], WsFrame::Text(text) if text.contains(REQUEST_1)));
  assert!(matches!(&frames[1], WsFrame::Text(text) if text.contains(REQUEST_2)));
}

#[test]
fn session_connection_boundaries_and_heartbeat_discard_stale_frames() {
  let codec = DefaultJsonCodec::default();
  let config = WsSessionConfig::new().with_heartbeat(
    HeartbeatConfig::new()
      .with_ping_interval_ms(20)
      .with_pong_timeout_ms(10),
  );
  let mut session = WsSession::new(config);
  assert!(session.subscribe(subscription(), &codec).unwrap());
  session.on_connected(0, &codec).unwrap();
  assert_eq!(session.poll_event(), Some(WsSessionEvent::Connected));
  assert!(session.poll_outbound().unwrap().is_send_text());
  queue_two(&mut session);
  session.on_disconnected();
  assert!(!session.is_connected());
  assert_eq!(session.poll_event(), Some(WsSessionEvent::Disconnected));
  assert!(session.poll_outbound().is_none());
  session.on_connected(1, &codec).unwrap();
  assert!(session.poll_outbound().unwrap().is_send_text());
  assert!(session.poll_outbound().is_none());

  queue_two(&mut session);
  session.on_connected(2, &codec).unwrap();
  assert!(session.poll_outbound().unwrap().is_send_text());
  assert!(session.poll_outbound().is_none());
  assert_eq!(session.poll_event(), Some(WsSessionEvent::Connected));
  assert_eq!(session.poll_event(), Some(WsSessionEvent::Connected));

  session.on_tick(22);
  queue_two(&mut session);
  session.on_tick(32);
  assert_eq!(session.poll_outbound(), Some(WsOutbound::Reconnect));
  assert!(session.poll_outbound().is_none());
}
