use core::time::Duration;

use pacificacurl_types::DeciCredits;

use crate::{
  AuthRequirement, ClockOffsetTracker, EndpointConfigError, EndpointHost, EndpointUrlField,
  Environment, PacificaRateLimitHeaders, SlidingWindowConfig, VERSION,
  network::{
    CANCEL_OP_COST_DECI_CREDITS, DEFAULT_RATE_LIMIT_WINDOW_MS, MAINNET_DEFLATE_WS_URL,
    MAINNET_REST_URL, MAINNET_WS_URL, PF_API_KEY_HEADER, SOLANA_OFFCHAIN_MESSAGE_PREFIX,
    STANDARD_OP_COST_DECI_CREDITS, TESTNET_DEFLATE_WS_URL, TESTNET_REST_URL, TESTNET_WS_URL,
    WS_MAX_SUBSCRIPTIONS_PER_CONN,
  },
  ws::{HeartbeatAction, HeartbeatConfig, HeartbeatTracker},
};

#[test]
fn core_network_constants_and_enums() {
  assert!(!VERSION.is_empty());
  assert_eq!(PF_API_KEY_HEADER, "PF-API-KEY");
  assert_eq!(SOLANA_OFFCHAIN_MESSAGE_PREFIX, b"\xffsolana offchain");
  assert_eq!(STANDARD_OP_COST_DECI_CREDITS, 10);
  assert_eq!(CANCEL_OP_COST_DECI_CREDITS, 5);
  assert_eq!(WS_MAX_SUBSCRIPTIONS_PER_CONN, 500);

  assert_eq!(Environment::default(), Environment::Mainnet);
  assert_eq!(Environment::Mainnet.as_str(), "mainnet");
  assert_eq!(Environment::Testnet.as_str(), "testnet");
  assert_eq!(Environment::Mainnet.rest_url(), MAINNET_REST_URL);
  assert_eq!(Environment::Testnet.rest_url(), TESTNET_REST_URL);
  assert_eq!(Environment::Mainnet.ws_url(), MAINNET_WS_URL);
  assert_eq!(Environment::Testnet.ws_url(), TESTNET_WS_URL);
  assert_eq!(
    Environment::Mainnet.deflate_ws_url(),
    MAINNET_DEFLATE_WS_URL
  );
  assert_eq!(
    Environment::Testnet.deflate_ws_url(),
    TESTNET_DEFLATE_WS_URL
  );

  assert!(!EndpointHost::Rest.is_websocket());
  assert!(EndpointHost::Ws.is_websocket());
  assert_eq!(
    EndpointHost::Rest.default_url(Environment::Mainnet),
    MAINNET_REST_URL
  );
  assert_eq!(
    EndpointHost::Ws.default_url(Environment::Testnet),
    TESTNET_WS_URL
  );
  assert_eq!(EndpointUrlField::Rest.as_str(), "rest_url");
  assert_eq!(EndpointUrlField::Ws.as_str(), "ws_url");

  assert!(AuthRequirement::Public.is_public());
  assert!(AuthRequirement::SignedEd25519.is_signed_ed25519());
  assert!(AuthRequirement::DualSignedSubaccount.is_dual_signed_subaccount());
  assert_eq!(
    AuthRequirement::DualSignedSubaccount.as_str(),
    "dual-signed-subaccount"
  );
}

#[test]
fn parse_rfc_rate_limit_headers_and_timers() {
  let headers = PacificaRateLimitHeaders::parse([
    ("RateLimit", r#""credits";r=990;t=33"#),
    ("RateLimit-Policy", r#""credits";q=1000;w=60"#),
    ("Retry-After", "12"),
  ]);
  assert_eq!(headers.remaining(), Some(DeciCredits::new(990)));
  assert_eq!(headers.reset_secs(), Some(33));
  assert_eq!(headers.quota(), Some(DeciCredits::new(1_000)));
  assert_eq!(headers.window_secs(), Some(60));
  assert_eq!(headers.retry_after(), Some(Duration::from_secs(12)));

  let empty = PacificaRateLimitHeaders::parse([("x-unrelated", "1")]);
  assert_eq!(empty.remaining(), None);
  assert_eq!(empty.quota(), None);
  assert_eq!(empty.retry_after(), None);

  let mut clock = ClockOffsetTracker::new();
  clock.adjust_from_server_time_ms(10_000, 10_250);
  assert_eq!(clock.offset_ms(), 250);
  assert_eq!(clock.adjusted_timestamp_ms(20_000), 20_250);

  let cfg = SlidingWindowConfig::new(1_000, DEFAULT_RATE_LIMIT_WINDOW_MS);
  assert_eq!(cfg.max_weight(), 1_000);
  assert_eq!(cfg.window_ms(), 60_000);

  let mut hb = HeartbeatTracker::new(
    HeartbeatConfig::new()
      .with_ping_interval_ms(25_000)
      .with_pong_timeout_ms(10_000),
    1_000,
  );
  assert_eq!(hb.tick(25_999), HeartbeatAction::None);
  assert_eq!(hb.tick(26_000), HeartbeatAction::SendPing);
  assert_eq!(hb.tick(36_000), HeartbeatAction::Reconnect);

  let cfg_err = EndpointConfigError::new(
    EndpointUrlField::Rest,
    tidecurl_utils::EndpointUrlError::Empty,
  );
  assert_eq!(cfg_err.field(), EndpointUrlField::Rest);
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod alloc_tests {
  use core::time::Duration;
  use std::string::ToString as _;

  use pacificacurl_types::{
    DeciCredits, DepositInstructionParams, OperationType, SolanaPubkey, Symbol, TimestampMs,
    solana::{
      CENTRAL_STATE, DEPOSIT_DISCRIMINATOR, MIN_DEPOSIT_USDC_BASE_UNITS, PACIFICA_VAULT,
      PROGRAM_ID, USDC_MINT,
    },
    ws::RateLimitState,
  };

  use crate::{
    CreditBudget, EncodeError, EndpointHost, EndpointOptions, EndpointUrlField, Endpoints,
    Environment, L2BookState, PacificaRateLimitHeaders, PacificaSignRequest,
    build_deposit_instruction, encode_deposit_instruction_data, frame_hardware_wallet_message,
    network::SOLANA_OFFCHAIN_MESSAGE_PREFIX, solana::SPL_TOKEN_PROGRAM_ID,
  };

  const MAIN_ACCOUNT: &str = "CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh";
  const AGENT_WALLET: &str = "9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu";

  #[test]
  fn endpoints_validation_and_deflate_url() {
    let mainnet = Endpoints::mainnet();
    assert_eq!(mainnet.environment(), Environment::Mainnet);
    assert!(!mainnet.compress_deflate());
    assert_eq!(
      mainnet.base_url_for(EndpointHost::Rest),
      "https://api.pacifica.fi/api/v1"
    );
    assert_eq!(mainnet.ws_connect_url().as_str(), "wss://ws.pacifica.fi/ws");
    assert_eq!(
      mainnet.resolve_rest_url("/info/prices").as_str(),
      "https://api.pacifica.fi/api/v1/info/prices"
    );

    let testnet_deflate = EndpointOptions::official(Environment::Testnet)
      .with_compress_deflate(true)
      .resolve()
      .unwrap();
    assert!(testnet_deflate.compress_deflate());
    assert_eq!(
      testnet_deflate.ws_connect_url().as_str(),
      "wss://test-ws.pacifica.fi/ws?compress=deflate"
    );

    // Custom WS URL with existing query uses `&compress=deflate` and avoids duplication.
    let custom_q = EndpointOptions::official(Environment::Mainnet)
      .with_rest_url("https://proxy.example.com/api/v1/")
      .with_ws_url("wss://proxy.example.com/ws?region=tok")
      .with_compress_deflate(true)
      .resolve()
      .unwrap();
    assert_eq!(
      custom_q.resolve_rest_url("/book?symbol=BTC").as_str(),
      "https://proxy.example.com/api/v1/book?symbol=BTC"
    );
    assert_eq!(
      custom_q.ws_connect_url().as_str(),
      "wss://proxy.example.com/ws?region=tok&compress=deflate"
    );

    let already_deflate = EndpointOptions::official(Environment::Mainnet)
      .with_ws_url("wss://ws.pacifica.fi/ws?compress=deflate")
      .with_compress_deflate(true)
      .resolve()
      .unwrap();
    assert_eq!(
      already_deflate.ws_connect_url().as_str(),
      "wss://ws.pacifica.fi/ws?compress=deflate"
    );

    let bad_rest = EndpointOptions::official(Environment::Mainnet)
      .with_rest_url("ftp://api.pacifica.fi")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_rest.field(), EndpointUrlField::Rest);

    let bad_ws = EndpointOptions::official(Environment::Mainnet)
      .with_ws_url("https://ws.pacifica.fi/ws")
      .resolve()
      .unwrap_err();
    assert_eq!(bad_ws.field(), EndpointUrlField::Ws);
  }

  #[test]
  fn credit_budget_deci_credits_and_sync() {
    let mut budget = CreditBudget::unidentified_default();
    assert_eq!(budget.remaining(0), DeciCredits::new(1_000));
    assert!(budget.can_acquire(0, DeciCredits::ONE_CREDIT));
    budget.try_acquire(100, DeciCredits::ONE_CREDIT).unwrap();
    budget.try_acquire(200, DeciCredits::HALF_CREDIT).unwrap();
    assert_eq!(budget.used(200), DeciCredits::new(15));
    assert_eq!(budget.remaining(200), DeciCredits::new(985));

    // Reconcile from HTTP ratelimit headers (server upgrades to Tier 1 quota = 3000).
    let headers = PacificaRateLimitHeaders::parse([
      ("ratelimit", r#""credits";r=2950;t=45"#),
      ("ratelimit-policy", r#""credits";q=3000;w=60"#),
    ]);
    budget.sync_from_headers(1_000, &headers);
    assert_eq!(budget.config().max_weight(), 3_000);
    assert_eq!(budget.remaining(1_000), DeciCredits::new(2_950));

    // Reconcile from WS `rl` telemetry:
    // 1) Higher quota (10_000) with lower server_used (10 < local_used 50) preserves conservative
    //    local usage (50) -> remaining = 9_950.
    let ws_rl_lower = RateLimitState::new(DeciCredits::new(9_990), DeciCredits::new(10_000), 5_000);
    budget.sync_from_ws_state(2_000, &ws_rl_lower);
    assert_eq!(budget.config().max_weight(), 10_000);
    assert_eq!(budget.remaining(2_000), DeciCredits::new(9_950));

    // 2) Higher server_used (200 > local_used 50) reconciles local usage upward -> remaining = 9_800.
    let ws_rl_higher =
      RateLimitState::new(DeciCredits::new(9_800), DeciCredits::new(10_000), 5_000);
    budget.sync_from_ws_state(2_500, &ws_rl_higher);
    assert_eq!(budget.remaining(2_500), DeciCredits::new(9_800));

    // Retry-After blocks immediately.
    let blocked = PacificaRateLimitHeaders::parse([("retry-after", "5")]);
    budget.sync_from_headers(3_000, &blocked);
    assert_eq!(
      budget.retry_after(3_000, DeciCredits::HALF_CREDIT),
      Some(Duration::from_secs(5))
    );

    let tier1 = CreditBudget::tier1_default();
    assert_eq!(tier1.config().max_weight(), 3_000);
  }

  #[test]
  fn anchor_deposit_instruction_builder_and_minimum_guard() {
    let err = encode_deposit_instruction_data(MIN_DEPOSIT_USDC_BASE_UNITS - 1).unwrap_err();
    assert_eq!(
      err,
      EncodeError::DepositBelowMinimum {
        actual: 9_999_999,
        minimum: MIN_DEPOSIT_USDC_BASE_UNITS,
      }
    );

    let amount: u64 = 25_000_000; // 25 USDC
    let data = encode_deposit_instruction_data(amount).unwrap();
    assert_eq!(&data[..8], &DEPOSIT_DISCRIMINATOR);
    assert_eq!(&data[8..], &amount.to_le_bytes());

    let depositor = SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap();
    let depositor_ata = SolanaPubkey::try_new(AGENT_WALLET).unwrap();
    let event_auth = SolanaPubkey::try_new(CENTRAL_STATE).unwrap();
    let params = DepositInstructionParams::new(depositor.clone(), depositor_ata.clone(), amount);

    let ix = build_deposit_instruction(&params, event_auth.clone()).unwrap();
    assert_eq!(ix.program_id().as_str(), PROGRAM_ID);
    assert_eq!(ix.data(), &data);
    assert_eq!(ix.accounts().len(), 8);

    // 0: depositor (signer, writable)
    assert_eq!(ix.accounts()[0].pubkey(), &depositor);
    assert!(ix.accounts()[0].is_signer());
    assert!(ix.accounts()[0].is_writable());
    // 1: depositor ATA (writable)
    assert_eq!(ix.accounts()[1].pubkey(), &depositor_ata);
    assert!(!ix.accounts()[1].is_signer());
    assert!(ix.accounts()[1].is_writable());
    // 2: central_state (writable)
    assert_eq!(ix.accounts()[2].pubkey().as_str(), CENTRAL_STATE);
    assert!(ix.accounts()[2].is_writable());
    // 3: vault (writable)
    assert_eq!(ix.accounts()[3].pubkey().as_str(), PACIFICA_VAULT);
    assert!(ix.accounts()[3].is_writable());
    // 4: SPL Token Program (readonly)
    assert_eq!(ix.accounts()[4].pubkey().as_str(), SPL_TOKEN_PROGRAM_ID);
    assert!(!ix.accounts()[4].is_writable());
    // 5: USDC mint (readonly)
    assert_eq!(ix.accounts()[5].pubkey().as_str(), USDC_MINT);
    assert!(!ix.accounts()[5].is_writable());
    // 6: event authority PDA (readonly)
    assert_eq!(ix.accounts()[6].pubkey(), &event_auth);
    assert!(!ix.accounts()[6].is_writable());
    // 7: program ID (readonly)
    assert_eq!(ix.accounts()[7].pubkey().as_str(), PROGRAM_ID);
    assert!(!ix.accounts()[7].is_writable());
  }

  #[test]
  fn hardware_wallet_framing_and_empty_l2_book() {
    let payload =
      b"{\"data\":{},\"expiry_window\":5000,\"timestamp\":1,\"type\":\"list_api_keys\"}";
    let framed = frame_hardware_wallet_message(payload);
    assert!(framed.starts_with(SOLANA_OFFCHAIN_MESSAGE_PREFIX));
    assert_eq!(&framed[SOLANA_OFFCHAIN_MESSAGE_PREFIX.len()..], payload);

    let req = PacificaSignRequest::new(
      OperationType::ListApiKeys,
      TimestampMs::new(1),
      5_000,
      payload.to_vec(),
    );
    assert!(!req.is_hardware_wallet());
    assert_eq!(req.signing_bytes(), payload);
    assert_eq!(req.with_hardware_wallet(true).signing_bytes(), framed);

    let mut book = L2BookState::new(Symbol::from_static("BTC"));
    assert_eq!(book.symbol().as_str(), "BTC");
    assert!(!book.is_synced());
    assert_eq!(book.best_bid(), None);
    assert_eq!(book.mid_price(), None);
    book.clear();
    assert!(book.book().is_empty());
    assert_eq!(book.symbol().to_string(), "BTC");
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_tests {
  use std::{boxed::Box, string::String};

  use pacificacurl_types::{
    BuilderCode, CandleInterval, ClientOrderId, Cursor, DeciCredits, Decimal, Empty, ErrorId,
    LastId, OperationType, OrderId, OrderSide, SolanaPubkey, SolanaSignature, StrategyId,
    StrategyType, Symbol, TimeInForce, TimestampMs, TwapId, Utf8Bytes, WsRequestId,
    rest::{
      account::{ApproveBuilderCodeRequest, UpdateLeverageRequest},
      market::OrderBook,
      trading::{
        BatchAction, BatchOrderRequest, CancelAllOrders, CancelOrder, CancelOrderStrategy,
        CancelStopOrder, CancelTwapOrder, CreateLimitOrder, CreateMarketOrder, CreateOrderStrategy,
        CreatePrintOrder, CreateStopOrder, CreateTwapOrder, EditOrder, EditOrderStrategy,
        OrderStrategyParams, OrderTpSl, PositionTpSl, SigningDocument,
      },
      vault::CreateLakeRequest,
    },
    ws::{
      WsAccountSubscription, WsBookSubscription, WsCreateOrderParams, WsSubscribeSource,
      WsSymbolSubscription, WsTradingAction, WsTradingRequest,
    },
  };
  use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, SerdeJson};

  use crate::{
    AuthRequirement, BookApplyOutcome, CreditBudget, DecodeError, EncodeError, Endpoints,
    HttpOperation, L2BookState, PacificaSignRequest, PacificaSigner, SigningError, WsOutbound,
    WsProtocolError, WsSession, WsSessionConfig, WsSessionEvent,
    auth::{
      canonicalize_signing_document, encode_signed_envelope_body, sign_envelope,
      sign_subaccount_create,
    },
    http::{
      account::{
        GetAccountFundingHistory, GetAccountInfo, GetAccountLoanInfo, GetAccountSettings,
        GetBalanceHistory, GetBuilderApprovals, GetEquityHistory, GetLakeList, GetPositions,
        GetSubaccountList, PostApproveBuilderCode, PostCreateLake, PostCreateSubaccount,
        PostListApiKeys, PostTwoFactorStatus, PostUpdateLeverage,
      },
      market::{
        GetFeeLevels, GetFundingRateHistory, GetKlines, GetLoanPool, GetMarkKlines, GetMarketInfo,
        GetOrderBook, GetPrices, GetPublicTrades, GetSpotAssets, GetSpotBridgeInfo,
        GetSpotBridgeParameters,
      },
      trading::{
        GetAccountTrades, GetOpenOrderStrategies, GetOpenOrders, GetOpenTwapOrders,
        GetOrderHistory, GetOrderHistoryById, GetOrderStrategyById, GetOrderStrategyTimeline,
        GetTwapRecordsHistory, PostBatchOrders, PostCancelAllOrders, PostCancelOrder,
        PostCancelOrderStrategy, PostCancelStopOrder, PostCancelTwapOrder, PostCreateLimitOrder,
        PostCreateMarketOrder, PostCreateOrderStrategy, PostCreatePrintOrder, PostCreateStopOrder,
        PostCreateTwapOrder, PostEditOrder, PostEditOrderStrategy, PostPositionTpSl,
      },
    },
    ws::HeartbeatConfig,
  };

  const MAIN_ACCOUNT: &str = "CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh";
  const AGENT_WALLET: &str = "9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu";
  const ZERO_SIG: &str = "1111111111111111111111111111111111111111111111111111111111111111";

  struct StubSigner {
    account: SolanaPubkey,
    agent: Option<SolanaPubkey>,
    hw: bool,
    fail: bool,
  }

  impl StubSigner {
    fn main() -> Self {
      Self {
        account: SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
        agent: None,
        hw: false,
        fail: false,
      }
    }

    fn delegated() -> Self {
      Self {
        account: SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
        agent: Some(SolanaPubkey::try_new(AGENT_WALLET).unwrap()),
        hw: false,
        fail: false,
      }
    }

    fn subaccount() -> Self {
      Self {
        account: SolanaPubkey::try_new(AGENT_WALLET).unwrap(),
        agent: None,
        hw: false,
        fail: false,
      }
    }
  }

  impl PacificaSigner for StubSigner {
    fn account(&self) -> SolanaPubkey {
      self.account.clone()
    }

    fn agent_wallet(&self) -> Option<SolanaPubkey> {
      self.agent.clone()
    }

    fn uses_hardware_wallet_prefix(&self) -> bool {
      self.hw
    }

    fn sign_ed25519(&self, request: &PacificaSignRequest) -> Result<SolanaSignature, SigningError> {
      if self.fail {
        return Err(SigningError::SignerFailed(Utf8Bytes::from_static(
          "hardware wallet rejected",
        )));
      }
      assert!(!request.signing_bytes().is_empty());
      Ok(SolanaSignature::try_new(ZERO_SIG).unwrap())
    }
  }

  #[test]
  fn canonical_signing_regression_vector_and_flattened_envelope() {
    let codec = SerdeJson;
    let cloid = ClientOrderId::try_new_uuid("12345678-1234-1234-1234-123456789abc").unwrap();
    let order = CreateLimitOrder::new(
      Symbol::from_static("BTC"),
      Decimal::from(100_000_u32),
      Decimal::from_str_exact("0.1").unwrap(),
      OrderSide::Bid,
      TimeInForce::Gtc,
    )
    .with_client_order_id(cloid);

    let doc = SigningDocument::new(
      &order,
      5_000,
      TimestampMs::new(1_748_970_123_456),
      OperationType::CreateOrder,
    );
    let bytes = canonicalize_signing_document(&doc, &codec).unwrap();
    let canonical_str = core::str::from_utf8(&bytes).unwrap();
    assert_eq!(
      canonical_str,
      r#"{"data":{"amount":"0.1","client_order_id":"12345678-1234-1234-1234-123456789abc","price":"100000","reduce_only":false,"side":"bid","symbol":"BTC","tif":"GTC"},"expiry_window":5000,"timestamp":1748970123456,"type":"create_order"}"#
    );

    // Zero expiry_window rejected.
    let zero_doc = SigningDocument::new(
      &order,
      0,
      TimestampMs::new(1_748_970_123_456),
      OperationType::CreateOrder,
    );
    assert_eq!(
      canonicalize_signing_document(&zero_doc, &codec).unwrap_err(),
      SigningError::InvalidExpiryWindow
    );

    // Recursive key sorting on nested take_profit object.
    let order_tp = order
      .clone()
      .with_take_profit(OrderTpSl::new(Decimal::from(110_000_u32)));
    let env = sign_envelope(
      &StubSigner::delegated(),
      OperationType::CreateOrder,
      order_tp,
      TimestampMs::new(1_748_970_123_456),
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(env.agent_wallet().unwrap().as_str(), AGENT_WALLET);
    let body = encode_signed_envelope_body(&env, &codec).unwrap();
    let body_str = core::str::from_utf8(&body).unwrap();
    assert!(body_str.contains(r#""account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh""#));
    assert!(body_str.contains(r#""agent_wallet":"9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu""#));
    assert!(body_str.contains(r#""take_profit":{"stop_price":"110000"}"#));
    assert!(!body_str.contains(r#""type":"#));
    assert!(!body_str.contains(r#""data":"#));

    // Failing signer propagates SignerFailed.
    let mut failing = StubSigner::main();
    failing.fail = true;
    let err = sign_envelope(
      &failing,
      OperationType::ListApiKeys,
      Empty,
      TimestampMs::new(1_748_970_123_456),
      5_000,
      &codec,
    )
    .unwrap_err();
    assert!(err.is_signer_failed());
  }

  #[test]
  fn dual_signed_subaccount_create_and_validation() {
    let codec = SerdeJson;
    let main_signer = StubSigner::main();
    let sub_signer = StubSigner::subaccount();

    let req = sign_subaccount_create(
      &main_signer,
      &sub_signer,
      TimestampMs::new(1_749_223_025_397),
      10_000,
      &codec,
    )
    .unwrap();
    assert_eq!(req.main_account().as_str(), MAIN_ACCOUNT);
    assert_eq!(req.subaccount().as_str(), AGENT_WALLET);
    assert_eq!(req.expiry_window(), Some(10_000));

    let encoded = PostCreateSubaccount::new(req).encode(&codec).unwrap();
    assert_eq!(encoded.method(), HttpMethod::Post);
    assert_eq!(encoded.path_and_query(), "/account/subaccount/create");
    assert_eq!(encoded.auth(), AuthRequirement::DualSignedSubaccount);
    assert!(encoded.requires_signature());

    let same_err = sign_subaccount_create(
      &main_signer,
      &main_signer,
      TimestampMs::new(1_749_223_025_397),
      10_000,
      &codec,
    )
    .unwrap_err();
    assert!(same_err.is_invalid_parameter());
  }

  #[test]
  fn public_market_operations_are_bodyless_and_decode() {
    let codec = SerdeJson;
    let endpoints = Endpoints::mainnet();

    let req = GetMarketInfo::new().encode(&codec).unwrap();
    assert_eq!(req.method(), HttpMethod::Get);
    assert!(req.body().is_none());
    assert!(req.idempotent());
    assert!(!req.requires_signature());
    assert_eq!(
      req.resolve_url(&endpoints).as_str(),
      "https://api.pacifica.fi/api/v1/info"
    );

    let info_body = br#"{"success":true,"data":[{"symbol":"BTC","tick_size":"1","min_tick":"0","max_tick":"1000000","lot_size":"0.00001","max_leverage":50,"isolated_only":false,"min_order_size":"10","max_order_size":"5000000","funding_rate":"0.0000125","next_funding_rate":"0.0000125","created_at":1748881333944}],"error":null,"code":null}"#;
    let markets = GetMarketInfo::new().decode(200, info_body, &codec).unwrap();
    assert_eq!(markets.len(), 1);
    assert_eq!(markets[0].symbol().as_str(), "BTC");

    assert_eq!(
      GetPrices::new().encode(&codec).unwrap().path_and_query(),
      "/info/prices"
    );
    assert_eq!(
      GetFeeLevels::new().encode(&codec).unwrap().path_and_query(),
      "/info/fee_levels"
    );
    assert_eq!(
      GetLoanPool::new().encode(&codec).unwrap().path_and_query(),
      "/loan_pool"
    );
    assert_eq!(
      GetSpotAssets::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/spot/assets"
    );
    assert_eq!(
      GetSpotBridgeInfo::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/spot/bridge/info"
    );
    assert_eq!(
      GetSpotBridgeParameters::new(Symbol::from_static("USDC"))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/spot/bridge/parameters?symbol=USDC"
    );

    let book_op = GetOrderBook::new(Symbol::from_static("BTC")).with_agg_level(10);
    let book_req = book_op.encode(&codec).unwrap();
    assert_eq!(book_req.path_and_query(), "/book?symbol=BTC&agg_level=10");
    assert_eq!(book_req.body(), &EncodedBody::Empty);

    assert!(
      GetOrderBook::new(Symbol::from_static(""))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetOrderBook::new(Symbol::from_static("BTC"))
        .with_agg_level(0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    // Public trades preserves top-level `last_order_id`.
    let trades_op = GetPublicTrades::new(Symbol::from_static("BTC"));
    assert_eq!(
      trades_op.encode(&codec).unwrap().path_and_query(),
      "/trades?symbol=BTC"
    );
    let trades_body = br#"{"success":true,"data":[{"event_type":"fulfill_taker","price":"100000","amount":"0.5","side":"open_long","cause":"normal","created_at":1749223025396}],"error":null,"code":null,"last_order_id":998877}"#;
    let trades_env = trades_op.decode(200, trades_body, &codec).unwrap();
    assert_eq!(trades_env.last_order_id(), Some(LastId::new(998_877)));
    assert_eq!(trades_env.data().unwrap().len(), 1);

    // Klines + mark klines query encoding and time-order guard.
    let kline_op = GetKlines::new(
      Symbol::from_static("ETH"),
      CandleInterval::H1,
      TimestampMs::new(1_000),
    )
    .with_end_time(TimestampMs::new(5_000));
    assert_eq!(
      kline_op.encode(&codec).unwrap().path_and_query(),
      "/kline?symbol=ETH&interval=1h&start_time=1000&end_time=5000"
    );
    let bad_kline = GetKlines::new(
      Symbol::from_static("ETH"),
      CandleInterval::H1,
      TimestampMs::new(5_000),
    )
    .with_end_time(TimestampMs::new(1_000));
    assert!(bad_kline.encode(&codec).unwrap_err().is_invalid_parameter());

    let mark_kline = GetMarkKlines::new(
      Symbol::from_static("SOL"),
      CandleInterval::M15,
      TimestampMs::new(2_000),
    );
    assert_eq!(
      mark_kline.encode(&codec).unwrap().path_and_query(),
      "/kline/mark?symbol=SOL&interval=15m&start_time=2000"
    );

    // Funding history preserves `next_cursor` & `has_more`.
    let funding_op = GetFundingRateHistory::new(Symbol::from_static("BTC"))
      .with_cursor(Cursor::from_static("cur_1"))
      .with_limit(50);
    assert_eq!(
      funding_op.encode(&codec).unwrap().path_and_query(),
      "/funding_rate/history?symbol=BTC&cursor=cur_1&limit=50"
    );
    let funding_body = br#"{"success":true,"data":[],"error":null,"code":null,"next_cursor":"cur_2","has_more":true}"#;
    let funding_env = funding_op.decode(200, funding_body, &codec).unwrap();
    assert_eq!(funding_env.next_cursor().unwrap().as_str(), "cur_2");
    assert_eq!(funding_env.has_more(), Some(true));
  }

  #[test]
  fn trading_account_operations_and_error_decoding() {
    let codec = SerdeJson;
    let signer = StubSigner::main();
    let ts = TimestampMs::new(1_749_223_025_396);
    let account = SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap();

    // Limit order creation + 1.0 credit cost + response decoding.
    let limit_env = sign_envelope(
      &signer,
      OperationType::CreateOrder,
      CreateLimitOrder::new(
        Symbol::from_static("BTC"),
        Decimal::from(90_000_u32),
        Decimal::from_str_exact("0.25").unwrap(),
        OrderSide::Bid,
        TimeInForce::Alo,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let limit_op = PostCreateLimitOrder::new(limit_env.clone());
    let limit_req = limit_op.encode(&codec).unwrap();
    assert_eq!(limit_req.method(), HttpMethod::Post);
    assert_eq!(limit_req.path_and_query(), "/orders/create");
    assert_eq!(limit_req.credit_cost(), DeciCredits::ONE_CREDIT);
    assert!(!limit_req.idempotent());
    let created = limit_op
      .decode(
        200,
        br#"{"success":true,"data":{"order_id":4242},"error":null,"code":null}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(created.order_id(), OrderId::new(4_242));

    // Zero price rejected on limit order.
    let bad_limit_env = sign_envelope(
      &signer,
      OperationType::CreateOrder,
      CreateLimitOrder::new(
        Symbol::from_static("BTC"),
        Decimal::ZERO,
        Decimal::ONE,
        OrderSide::Bid,
        TimeInForce::Gtc,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(matches!(
      PostCreateLimitOrder::new(bad_limit_env).encode(&codec),
      Err(EncodeError::InvalidParameter(_))
    ));

    // Market, stop, position TP/SL, edit, cancel (0.5 credit), cancel stop, cancel all.
    let mkt_env = sign_envelope(
      &signer,
      OperationType::CreateMarketOrder,
      CreateMarketOrder::new(
        Symbol::from_static("BTC"),
        Decimal::ONE,
        OrderSide::Bid,
        Decimal::from_str_exact("0.5").unwrap(),
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCreateMarketOrder::new(mkt_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/orders/create_market"
    );

    let stop_env = sign_envelope(
      &signer,
      OperationType::CreateStopOrder,
      CreateStopOrder::new(
        Symbol::from_static("BTC"),
        OrderSide::Ask,
        Decimal::ONE,
        Decimal::from(80_000_u32),
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCreateStopOrder::new(stop_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/orders/stop/create"
    );

    let tpsl_env = sign_envelope(
      &signer,
      OperationType::SetPositionTpsl,
      PositionTpSl::new(Symbol::from_static("BTC"))
        .with_take_profit(OrderTpSl::new(Decimal::from(120_000_u32))),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostPositionTpSl::new(tpsl_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/positions/tpsl"
    );

    let edit_env = sign_envelope(
      &signer,
      OperationType::EditOrder,
      EditOrder::new(
        Symbol::from_static("BTC"),
        Decimal::from(91_000_u32),
        Decimal::ONE,
      )
      .with_order_id(OrderId::new(4_242)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostEditOrder::new(edit_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/orders/edit"
    );

    let cancel_env = sign_envelope(
      &signer,
      OperationType::CancelOrder,
      CancelOrder::new(Symbol::from_static("BTC")).with_order_id(OrderId::new(4_242)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let cancel_req = PostCancelOrder::new(cancel_env.clone())
      .encode(&codec)
      .unwrap();
    assert_eq!(cancel_req.path_and_query(), "/orders/cancel");
    assert_eq!(cancel_req.credit_cost(), DeciCredits::HALF_CREDIT);
    PostCancelOrder::new(cancel_env.clone())
      .decode(
        200,
        br#"{"success":true,"data":null,"error":null,"code":null}"#,
        &codec,
      )
      .unwrap();

    let cancel_stop_env = sign_envelope(
      &signer,
      OperationType::CancelStopOrder,
      CancelStopOrder::new(Symbol::from_static("BTC")).with_order_id(OrderId::new(99)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCancelStopOrder::new(cancel_stop_env)
        .encode(&codec)
        .unwrap()
        .credit_cost(),
      DeciCredits::HALF_CREDIT
    );

    let cancel_all_env = sign_envelope(
      &signer,
      OperationType::CancelAllOrders,
      CancelAllOrders::new(true, false),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let cancel_all_op = PostCancelAllOrders::new(cancel_all_env);
    assert_eq!(
      cancel_all_op.encode(&codec).unwrap().credit_cost(),
      DeciCredits::HALF_CREDIT
    );
    let cancel_all_res = cancel_all_op
      .decode(
        200,
        br#"{"success":true,"data":{"cancelled_count":3},"error":null,"code":null}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(cancel_all_res.cancelled_count(), 3);

    // Batch orders encodes flattened per-action data inside `actions`.
    let batch = BatchOrderRequest::new(pacificacurl_types::ThinVec::from([
      BatchAction::CreateLimit(Box::new(limit_env)),
      BatchAction::Cancel(Box::new(cancel_env)),
    ]));
    let batch_req = PostBatchOrders::new(batch).encode(&codec).unwrap();
    assert_eq!(batch_req.path_and_query(), "/orders/batch");
    assert_eq!(batch_req.credit_cost(), DeciCredits::new(20));
    let batch_text = core::str::from_utf8(batch_req.body().as_bytes()).unwrap();
    assert!(batch_text.contains(r#""type":"create_order""#));
    assert!(batch_text.contains(r#""type":"cancel_order""#));

    // Order strategies, TWAP, and Print operations.
    let strat_params = OrderStrategyParams::new().with_symbol(Symbol::from_static("BTC"));
    let create_strat_env = sign_envelope(
      &signer,
      OperationType::CreateOrderStrategy,
      CreateOrderStrategy::new(StrategyType::Chase, strat_params.clone()),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCreateOrderStrategy::new(create_strat_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/order_strategies/create"
    );

    let edit_strat_env = sign_envelope(
      &signer,
      OperationType::EditOrderStrategy,
      EditOrderStrategy::new(StrategyId::new(7), strat_params),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostEditOrderStrategy::new(edit_strat_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/order_strategies/edit"
    );

    let cancel_strat_env = sign_envelope(
      &signer,
      OperationType::CancelOrderStrategy,
      CancelOrderStrategy::new(StrategyId::new(7)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCancelOrderStrategy::new(cancel_strat_env)
        .encode(&codec)
        .unwrap()
        .credit_cost(),
      DeciCredits::HALF_CREDIT
    );

    let twap_env = sign_envelope(
      &signer,
      OperationType::CreateTwapOrder,
      CreateTwapOrder::new(
        Symbol::from_static("ETH"),
        OrderSide::Bid,
        Decimal::TEN,
        Decimal::from_str_exact("0.5").unwrap(),
        3_600,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCreateTwapOrder::new(twap_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/orders/twap/create"
    );

    let cancel_twap_env = sign_envelope(
      &signer,
      OperationType::CancelTwapOrder,
      CancelTwapOrder::new(Symbol::from_static("ETH")).with_twap_order_id(TwapId::new(11)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCancelTwapOrder::new(cancel_twap_env)
        .encode(&codec)
        .unwrap()
        .credit_cost(),
      DeciCredits::HALF_CREDIT
    );

    let print_env = sign_envelope(
      &signer,
      OperationType::CreatePrintOrder,
      CreatePrintOrder::new(
        Symbol::from_static("BTC"),
        OrderSide::Bid,
        Decimal::from(500_u32),
        Decimal::from(95_000_u32),
        5,
        86_400,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCreatePrintOrder::new(print_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/print/create"
    );

    // Order & Account GET queries (all bodyless).
    for req in [
      GetOpenOrders::new(account.clone()).encode(&codec).unwrap(),
      GetOrderHistory::new(account.clone())
        .with_symbol(Symbol::from_static("BTC"))
        .with_limit(25)
        .encode(&codec)
        .unwrap(),
      GetOrderHistoryById::new(OrderId::new(1))
        .encode(&codec)
        .unwrap(),
      GetAccountTrades::new(account.clone())
        .with_start_time(TimestampMs::new(10))
        .with_end_time(TimestampMs::new(20))
        .encode(&codec)
        .unwrap(),
      GetOpenOrderStrategies::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetOrderStrategyById::new(StrategyId::new(7))
        .encode(&codec)
        .unwrap(),
      GetOrderStrategyTimeline::new(StrategyId::new(7))
        .encode(&codec)
        .unwrap(),
      GetOpenTwapOrders::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetTwapRecordsHistory::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetAccountInfo::new(account.clone()).encode(&codec).unwrap(),
      GetAccountSettings::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetPositions::new(account.clone()).encode(&codec).unwrap(),
      GetAccountFundingHistory::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetEquityHistory::new(account.clone())
        .with_time_range(Utf8Bytes::from_static("7d"))
        .encode(&codec)
        .unwrap(),
      GetBalanceHistory::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetAccountLoanInfo::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetBuilderApprovals::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetSubaccountList::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetLakeList::new().encode(&codec).unwrap(),
    ] {
      assert_eq!(req.method(), HttpMethod::Get);
      assert!(req.body().is_none());
    }

    // Account signed POST mutations.
    let approve_env = sign_envelope(
      &signer,
      OperationType::ApproveBuilderCode,
      ApproveBuilderCodeRequest::new(
        BuilderCode::from_static("TIDESIFT"),
        Decimal::from_str_exact("0.001").unwrap(),
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostApproveBuilderCode::new(approve_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/account/builder_codes/approve"
    );

    let lev_env = sign_envelope(
      &signer,
      OperationType::UpdateLeverage,
      UpdateLeverageRequest::new(Symbol::from_static("BTC"), 20),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostUpdateLeverage::new(lev_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/account/leverage"
    );

    let list_keys_env = sign_envelope(
      &signer,
      OperationType::ListApiKeys,
      Empty,
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostListApiKeys::new(list_keys_env.clone())
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/account/api_keys"
    );
    assert_eq!(
      PostTwoFactorStatus::new(list_keys_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/account/2fa/status"
    );

    let lake_env = sign_envelope(
      &signer,
      OperationType::CreateLake,
      CreateLakeRequest::new("Alpha Vault"),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCreateLake::new(lake_env)
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/lake/create"
    );

    // Structured Pacifica API error decoding (401 signature_expired, 429 rate limit, 502 raw).
    let sig_exp_body = br#"{"success":false,"data":null,"error":"signature expired","code":401,"error_id":"signature_expired"}"#;
    let sig_err = GetMarketInfo::new()
      .decode(401, sig_exp_body, &codec)
      .unwrap_err();
    match sig_err {
      DecodeError::Api(api) => {
        assert!(api.is_auth_error());
        assert!(api.is_signature_expired());
        assert_eq!(api.error_id(), Some(&ErrorId::SignatureExpired));
        assert_eq!(api.code(), Some(401));
        assert_eq!(api.message(), "signature expired");
      }
      other => panic!("expected DecodeError::Api, got {other:?}"),
    }

    let rate_err_body = br#"{"success":false,"data":null,"error":"too many requests","code":429,"error_id":"rate_limit_exceeded"}"#;
    let rate_err = GetMarketInfo::new()
      .decode(429, rate_err_body, &codec)
      .unwrap_err();
    match rate_err {
      DecodeError::Api(api) => assert!(api.is_rate_limit()),
      other => panic!("expected DecodeError::Api, got {other:?}"),
    }

    let bad_gw = GetMarketInfo::new()
      .decode(502, b"<html>502 Bad Gateway</html>", &codec)
      .unwrap_err();
    assert!(bad_gw.is_http_status());
  }

  #[test]
  fn l2_book_state_and_ws_session_state_machine() {
    let codec = SerdeJson;
    let btc_book_json = br#"{"s":"BTC","l":[[{"p":"100000","a":"2.5","n":3},{"p":"99990","a":"5.0","n":2}],[{"p":"100010","a":"1.5","n":1},{"p":"100020","a":"4.0","n":2}]],"t":1764133203991,"li":100}"#;
    let btc_book: OrderBook = codec.decode_slice(btc_book_json).unwrap();
    let eth_book_json = br#"{"s":"ETH","l":[[{"p":"3000","a":"1","n":1}],[{"p":"3001","a":"1","n":1}]],"t":1764133203992,"li":10}"#;
    let eth_book: OrderBook = codec.decode_slice(eth_book_json).unwrap();
    let stale_btc_json =
      br#"{"s":"BTC","l":[[{"p":"99000","a":"1","n":1}],[{"p":"101000","a":"1","n":1}]],"t":1764133203000,"li":99}"#;
    let stale_btc: OrderBook = codec.decode_slice(stale_btc_json).unwrap();

    let mut book = L2BookState::new(Symbol::from_static("BTC"));
    assert_eq!(
      book.apply_snapshot(&eth_book),
      BookApplyOutcome::IgnoredOther
    );
    assert!(!book.is_synced());

    assert_eq!(
      book.apply_snapshot(&btc_book),
      BookApplyOutcome::AppliedSnapshot
    );
    assert!(book.is_synced());
    assert_eq!(book.last_id(), Some(LastId::new(100)));
    assert_eq!(
      book.best_bid(),
      Some((
        Decimal::from(100_000_u32),
        Decimal::from_str_exact("2.5").unwrap()
      ))
    );
    assert_eq!(
      book.best_ask(),
      Some((
        Decimal::from(100_010_u32),
        Decimal::from_str_exact("1.5").unwrap()
      ))
    );
    assert_eq!(book.mid_price(), Some(Decimal::from(100_005_u32)));
    assert_eq!(book.spread(), Some(Decimal::from(10_u32)));
    assert_eq!(book.top_bids(2).len(), 2);
    assert_eq!(book.top_asks(1).len(), 1);

    // Older `li` is rejected as stale without mutating the book.
    assert_eq!(
      book.apply_snapshot(&stale_btc),
      BookApplyOutcome::IgnoredStale
    );
    assert_eq!(book.last_id(), Some(LastId::new(100)));
    assert_eq!(book.best_bid().unwrap().0, Decimal::from(100_000_u32));

    // WebSocket session lifecycle, subscription cap, replay, `li` regression, RPC `rl` sync, keepalive.
    let cfg = WsSessionConfig::new()
      .with_max_subscriptions(2)
      .with_heartbeat(
        HeartbeatConfig::new()
          .with_ping_interval_ms(20_000)
          .with_pong_timeout_ms(10_000),
      );
    let mut ws = WsSession::new(cfg);

    let bbo_sub = WsSubscribeSource::Bbo(WsSymbolSubscription::new(Symbol::from_static("BTC")));
    let book_sub = WsSubscribeSource::Book(
      WsBookSubscription::new(Symbol::from_static("BTC")).with_agg_level(10),
    );
    let acct_sub = WsSubscribeSource::AccountInfo(WsAccountSubscription::new(
      SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
    ));

    // Queue subscriptions before connecting (deferred until `on_connected`).
    assert!(ws.subscribe(bbo_sub.clone(), &codec).unwrap());
    assert!(!ws.subscribe(bbo_sub.clone(), &codec).unwrap()); // duplicate no-op
    assert!(ws.subscribe(book_sub.clone(), &codec).unwrap());
    assert!(ws.poll_outbound().is_none());

    // Third subscription hits configured cap (2).
    assert_eq!(
      ws.subscribe(acct_sub, &codec).unwrap_err(),
      WsProtocolError::SubscriptionLimitExceeded { max: 2 }
    );

    // Cannot send trading RPC while disconnected.
    let ws_rpc = WsTradingRequest::new(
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
    );
    assert_eq!(
      ws.send_action(ws_rpc.clone(), &codec).unwrap_err(),
      WsProtocolError::NotConnected
    );

    // Connect -> emits Connected and replays both desired subscriptions.
    ws.on_connected(1_000, &codec).unwrap();
    assert!(ws.is_connected());
    assert_eq!(ws.poll_event(), Some(WsSessionEvent::Connected));
    let out1 = ws.poll_outbound().unwrap();
    let out2 = ws.poll_outbound().unwrap();
    assert!(out1.is_send_text());
    assert!(out2.is_send_text());
    assert!(ws.poll_outbound().is_none());

    // Confirm subscription via SubscribeAck.
    ws.on_text_frame(
      1_100,
      r#"{"channel":"subscribe","data":{"source":"bbo","symbol":"BTC"}}"#,
      None,
      &codec,
    )
    .unwrap();
    assert_eq!(ws.confirmed_subscriptions().len(), 1);
    assert_eq!(
      ws.poll_event(),
      Some(WsSessionEvent::Subscribed(bbo_sub.clone()))
    );

    // BBO push advances `last_id`; older `li` emits LastIdRegression.
    ws.on_text_frame(
      1_200,
      r#"{"channel":"bbo","data":{"s":"BTC","i":1,"li":500,"t":1764133203991,"b":"100000","B":"1","a":"100001","A":"1"}}"#,
      None,
      &codec,
    )
    .unwrap();
    assert_eq!(
      ws.last_id(&Symbol::from_static("BTC")),
      Some(LastId::new(500))
    );
    assert!(ws.poll_event().unwrap().is_push());

    ws.on_text_frame(
      1_300,
      r#"{"channel":"bbo","data":{"s":"BTC","i":2,"li":499,"t":1764133203992,"b":"99999","B":"1","a":"100001","A":"1"}}"#,
      None,
      &codec,
    )
    .unwrap();
    assert!(ws.poll_event().unwrap().is_last_id_regression());
    assert!(ws.poll_event().unwrap().is_push());

    // Connected trading RPC sends JSON text and `ActionResponse` syncs `rl` into `CreditBudget`.
    ws.send_action(ws_rpc, &codec).unwrap();
    assert!(ws.poll_outbound().unwrap().is_send_text());

    let mut budget = CreditBudget::unidentified_default();
    ws.on_text_frame(
      1_400,
      r#"{"code":200,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1749223026120,"type":"create_order","data":{"i":999,"s":"BTC"},"rl":{"r":9994,"q":10000,"t":1000}}"#,
      Some(&mut budget),
      &codec,
    )
    .unwrap();
    assert!(ws.poll_event().unwrap().is_action_ok());
    assert_eq!(
      ws.last_rate_limit().unwrap().remaining(),
      DeciCredits::new(9_994)
    );
    assert_eq!(budget.remaining(1_400), DeciCredits::new(9_994));

    // Non-200 trading RPC returns `WsProtocolError::ServerError`.
    let rpc_err = ws
      .on_text_frame(
        1_500,
        r#"{"code":401,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1749223026121,"type":"create_order","err":"invalid signature"}"#,
        None,
        &codec,
      )
      .unwrap_err();
    assert!(rpc_err.is_server_error());

    // Application ping/pong keepalive + transport ping/pong + pong timeout reconnect.
    ws.on_ping(1_600, b"hb");
    assert_eq!(
      ws.poll_outbound(),
      Some(WsOutbound::SendPong(b"hb".to_vec()))
    );
    ws.on_pong(1_700);
    ws.on_tick(21_700);
    match ws.poll_outbound().unwrap() {
      WsOutbound::SendText(txt) => assert_eq!(txt.as_str(), r#"{"method":"ping"}"#),
      other => panic!("expected ping frame, got {other:?}"),
    }
    ws.on_text_frame(21_800, r#"{"channel":"pong"}"#, None, &codec)
      .unwrap();
    assert_eq!(ws.poll_event(), Some(WsSessionEvent::Pong));

    // Next ping goes unanswered -> Reconnect.
    ws.on_tick(41_800);
    assert!(ws.poll_outbound().unwrap().is_send_text());
    ws.on_tick(51_800);
    assert_eq!(ws.poll_outbound(), Some(WsOutbound::Reconnect));

    // Unsubscribe and disconnect retain remaining desired subscription for replay.
    assert!(ws.unsubscribe(&bbo_sub, &codec).unwrap());
    let unsub_frame = ws.poll_outbound().unwrap();
    assert!(unsub_frame.is_send_text());
    ws.on_text_frame(
      51_900,
      r#"{"channel":"unsubscribe","data":{"source":"bbo","symbol":"BTC"}}"#,
      None,
      &codec,
    )
    .unwrap();
    assert_eq!(ws.poll_event(), Some(WsSessionEvent::Unsubscribed(bbo_sub)));

    ws.on_disconnected();
    assert!(!ws.is_connected());
    assert_eq!(ws.desired_subscriptions().len(), 1);
    assert!(ws.confirmed_subscriptions().is_empty());
    assert_eq!(ws.poll_event(), Some(WsSessionEvent::Disconnected));

    // Verify `String` import used via error display formatting.
    let err_msg: String = std::format!("{rpc_err}");
    assert!(err_msg.contains("invalid signature"));
  }
}
