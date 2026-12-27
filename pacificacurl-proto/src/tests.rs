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

  // Display formatting on core network/error enums & partial/empty RFC ratelimit params.
  assert_eq!(std::format!("{}", Environment::Mainnet), "mainnet");
  assert_eq!(std::format!("{}", Environment::Testnet), "testnet");
  assert_eq!(std::format!("{}", EndpointHost::Rest), "rest");
  assert_eq!(std::format!("{}", EndpointHost::Ws), "ws");
  assert_eq!(std::format!("{}", EndpointUrlField::Rest), "rest_url");
  assert_eq!(std::format!("{}", EndpointUrlField::Ws), "ws_url");

  let partial_rl = PacificaRateLimitHeaders::parse([
    ("ratelimit", r#""credits""#),
    ("ratelimit-policy", r#""credits""#),
  ]);
  assert_eq!(partial_rl.remaining(), None);
  assert_eq!(partial_rl.reset_secs(), None);
  assert_eq!(partial_rl.quota(), None);
  assert_eq!(partial_rl.window_secs(), None);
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
    assert_eq!(book.last_timestamp(), None);
  }

  #[test]
  fn defaults_overrides_error_helpers_and_signer_trait_defaults() {
    use pacificacurl_types::{ApiError, BusinessErrorCode, ErrorId, SolanaSignature};

    use crate::{ApiErrorResponse, PacificaSigner, SigningError};

    // EndpointOptions / Endpoints / CreditBudget defaults & EndpointHost::Ws lookup.
    assert_eq!(
      EndpointOptions::default(),
      EndpointOptions::official(Environment::Mainnet)
    );
    let default_eps = Endpoints::default();
    assert_eq!(default_eps, Endpoints::mainnet());
    assert_eq!(
      default_eps.base_url_for(EndpointHost::Ws),
      "wss://ws.pacifica.fi/ws"
    );

    let mut budget = CreditBudget::default();
    assert_eq!(budget, CreditBudget::unidentified_default());
    budget.sync_from_ws_state(
      100,
      &RateLimitState::new(DeciCredits::ZERO, DeciCredits::ZERO, 1_000),
    );
    assert_eq!(budget.config().max_weight(), 1_000);

    // ApiErrorResponse business_error_code & is_auth_error across 403, ErrorId auth/non-auth.
    let err_422 = ApiErrorResponse::new(422, ApiError::new("bad builder").with_code(50));
    assert_eq!(
      err_422.business_error_code(),
      Some(BusinessErrorCode::INVALID_BUILDER_CODE)
    );
    assert!(!err_422.is_auth_error());
    let err_403 = ApiErrorResponse::new(403, ApiError::new("forbidden"));
    assert!(err_403.is_auth_error());
    let err_400_auth = ApiErrorResponse::new(
      400,
      ApiError::new("bad signer").with_error_id(ErrorId::SignerInvalid),
    );
    assert!(err_400_auth.is_auth_error());
    let err_400_non_auth = ApiErrorResponse::new(
      400,
      ApiError::new("bad field").with_error_id(ErrorId::InputTooLong),
    );
    assert!(!err_400_non_auth.is_auth_error());

    // Solana build_deposit_instruction with all 4 address overrides.
    let depositor = SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap();
    let depositor_ata = SolanaPubkey::try_new(AGENT_WALLET).unwrap();
    let custom_prog = SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap();
    let custom_state = SolanaPubkey::try_new(AGENT_WALLET).unwrap();
    let custom_vault = SolanaPubkey::try_new(CENTRAL_STATE).unwrap();
    let custom_mint = SolanaPubkey::try_new(PACIFICA_VAULT).unwrap();
    let event_auth = SolanaPubkey::try_new(USDC_MINT).unwrap();
    let overridden =
      DepositInstructionParams::new(depositor, depositor_ata, MIN_DEPOSIT_USDC_BASE_UNITS)
        .with_program_id(custom_prog.clone())
        .with_central_state(custom_state.clone())
        .with_vault(custom_vault.clone())
        .with_mint(custom_mint.clone());
    let ix = build_deposit_instruction(&overridden, event_auth).unwrap();
    assert_eq!(ix.program_id(), &custom_prog);
    assert_eq!(ix.accounts()[2].pubkey(), &custom_state);
    assert_eq!(ix.accounts()[3].pubkey(), &custom_vault);
    assert_eq!(ix.accounts()[5].pubkey(), &custom_mint);
    assert_eq!(ix.accounts()[7].pubkey(), &custom_prog);

    // PacificaSignRequest getters & PacificaSigner default methods.
    let payload = b"{}";
    let sign_req = PacificaSignRequest::new(
      OperationType::ListApiKeys,
      TimestampMs::new(777),
      5_000,
      payload.to_vec(),
    );
    assert_eq!(sign_req.operation_type(), OperationType::ListApiKeys);
    assert_eq!(sign_req.timestamp(), TimestampMs::new(777));
    assert_eq!(sign_req.expiry_window(), 5_000);
    assert_eq!(sign_req.canonical_payload(), payload);

    struct MinimalSigner(SolanaPubkey);

    impl PacificaSigner for MinimalSigner {
      fn account(&self) -> SolanaPubkey {
        self.0.clone()
      }

      fn sign_ed25519(
        &self,
        _request: &PacificaSignRequest,
      ) -> Result<SolanaSignature, SigningError> {
        Ok(
          SolanaSignature::try_new(
            "1111111111111111111111111111111111111111111111111111111111111111",
          )
          .unwrap(),
        )
      }
    }

    let minimal = MinimalSigner(SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap());
    assert_eq!(minimal.account().as_str(), MAIN_ACCOUNT);
    assert_eq!(minimal.agent_wallet(), None);
    assert!(!minimal.uses_hardware_wallet_prefix());
    assert!(minimal.sign_ed25519(&sign_req).is_ok());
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
      "/info/fees"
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
      "/spot_assets"
    );
    assert_eq!(
      GetSpotBridgeInfo::new()
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/spot_assets/bridge/info"
    );
    assert_eq!(
      GetSpotBridgeParameters::new(Symbol::from_static("USDC"))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/spot_assets/bridge/parameters/USDC"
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

    let tpsl = PositionTpSl::new(Symbol::from_static("BTC"))
      .with_take_profit(OrderTpSl::new(Decimal::from(120_000_u32)));
    let missing_side_env = sign_envelope(
      &signer,
      OperationType::SetPositionTpsl,
      tpsl.clone(),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(matches!(
      PostPositionTpSl::new(missing_side_env).encode(&codec),
      Err(EncodeError::InvalidParameter(_))
    ));
    let tpsl_env = sign_envelope(
      &signer,
      OperationType::SetPositionTpsl,
      tpsl.with_side(OrderSide::Bid),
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
    assert_eq!(batch.actions()[0].operation_type().as_str(), "create_order");
    assert_eq!(batch.actions()[1].operation_type().as_str(), "cancel_order");
    let batch_req = PostBatchOrders::new(batch).encode(&codec).unwrap();
    assert_eq!(batch_req.path_and_query(), "/orders/batch");
    assert_eq!(batch_req.credit_cost(), DeciCredits::new(20));
    let batch_text = core::str::from_utf8(batch_req.body().as_bytes()).unwrap();
    let create = batch_text.find(r#""type":"Create""#).unwrap();
    let cancel = batch_text.find(r#""type":"Cancel""#).unwrap();
    assert!(create < cancel);

    // Order strategies, TWAP, and Print operations.
    let strat_id = StrategyId::try_new_uuid("0f8e7c2a-4b1d-4e5f-9a3b-2c1d0e9f8a7b").unwrap();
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
      EditOrderStrategy::new(strat_id.clone(), strat_params),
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
      CancelOrderStrategy::new(strat_id.clone()),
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
        .with_strategy_type(StrategyType::Twap)
        .with_limit(5)
        .with_offset(0)
        .encode(&codec)
        .unwrap(),
      GetOrderStrategyById::new(strat_id.clone(), account.clone())
        .encode(&codec)
        .unwrap(),
      GetOrderStrategyTimeline::new(strat_id, account.clone())
        .encode(&codec)
        .unwrap(),
      GetOpenTwapOrders::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetTwapRecordsHistory::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetAccountInfo::new(account.clone())
        .with_full(true)
        .encode(&codec)
        .unwrap(),
      GetAccountSettings::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetPositions::new(account.clone()).encode(&codec).unwrap(),
      GetAccountFundingHistory::new(account.clone())
        .encode(&codec)
        .unwrap(),
      GetEquityHistory::new(account.clone(), "7d")
        .encode(&codec)
        .unwrap(),
      GetBalanceHistory::new(account.clone())
        .with_include_trades(true)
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

  #[test]
  fn canonical_json_edge_cases_envelope_errors_and_all_batch_actions() {
    use pacificacurl_types::{EnvelopeError, ThinVec, rest::trading::SignedEnvelope};

    use crate::http::{decode_pacifica_envelope, decode_pacifica_response, decode_pacifica_void};

    let codec = SerdeJson;
    let signer = StubSigner::main();
    let ts = TimestampMs::new(1_749_223_025_396);
    let account = SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap();
    let sig = SolanaSignature::try_new(ZERO_SIG).unwrap();

    // CanonicalJsonValue: Null (unit), negative i64, Array (seq), and escaped String (visit_string).
    #[derive(serde::Serialize)]
    struct MixedCanonicalPayload {
      z_str: &'static str,
      m_arr: std::vec::Vec<u32>,
      b_neg: i64,
      a_null: Option<u32>,
    }

    let mixed_doc = SigningDocument::new(
      MixedCanonicalPayload {
        z_str: "line\n\"quoted\"",
        m_arr: std::vec![1, 2],
        b_neg: -7,
        a_null: None,
      },
      5_000,
      ts,
      OperationType::ListApiKeys,
    );
    let mixed_bytes = canonicalize_signing_document(&mixed_doc, &codec).unwrap();
    let mixed_str = core::str::from_utf8(&mixed_bytes).unwrap();
    assert_eq!(
      mixed_str,
      r#"{"data":{"a_null":null,"b_neg":-7,"m_arr":[1,2],"z_str":"line\n\"quoted\""},"expiry_window":5000,"timestamp":1749223025396,"type":"list_api_keys"}"#
    );

    // CanonicalVisitor::expecting triggered via unsupported f64 JSON token.
    struct FloatCodec;
    impl JsonCodec for FloatCodec {
      fn encode_vec<T: serde::Serialize + ?Sized>(
        &self,
        _value: &T,
      ) -> Result<std::vec::Vec<u8>, tidecurl_utils::JsonError> {
        Ok(b"1.5".to_vec())
      }

      fn decode_slice<T: serde::de::DeserializeOwned>(
        &self,
        bytes: &[u8],
      ) -> Result<T, tidecurl_utils::JsonError> {
        SerdeJson.decode_slice(bytes)
      }
    }
    assert!(canonicalize_signing_document(&mixed_doc, &FloatCodec).is_err());

    // CanonicalVisitor::visit_none triggered via custom Deserializer returning None.
    struct NoneDe;
    impl<'de> serde::Deserializer<'de> for NoneDe {
      type Error = serde::de::value::Error;

      fn deserialize_any<V: serde::de::Visitor<'de>>(
        self,
        visitor: V,
      ) -> Result<V::Value, Self::Error> {
        visitor.visit_none()
      }

      serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
      }
    }
    struct NoneCodec;
    impl JsonCodec for NoneCodec {
      fn encode_vec<T: serde::Serialize + ?Sized>(
        &self,
        value: &T,
      ) -> Result<std::vec::Vec<u8>, tidecurl_utils::JsonError> {
        SerdeJson.encode_vec(value)
      }

      fn decode_slice<T: serde::de::DeserializeOwned>(
        &self,
        _bytes: &[u8],
      ) -> Result<T, tidecurl_utils::JsonError> {
        T::deserialize(NoneDe).map_err(|_| tidecurl_utils::JsonError::new("none"))
      }
    }
    assert_eq!(
      canonicalize_signing_document(&mixed_doc, &NoneCodec).unwrap(),
      b"null"
    );

    // CanonicalVisitor::visit_string triggered via StringDeserializer.
    struct OwnedStringCodec;
    impl JsonCodec for OwnedStringCodec {
      fn encode_vec<T: serde::Serialize + ?Sized>(
        &self,
        value: &T,
      ) -> Result<std::vec::Vec<u8>, tidecurl_utils::JsonError> {
        SerdeJson.encode_vec(value)
      }

      fn decode_slice<T: serde::de::DeserializeOwned>(
        &self,
        _bytes: &[u8],
      ) -> Result<T, tidecurl_utils::JsonError> {
        T::deserialize(serde::de::value::StringDeserializer::<
          serde::de::value::Error,
        >::new(String::from("owned")))
        .map_err(|_| tidecurl_utils::JsonError::new("str"))
      }
    }
    assert_eq!(
      canonicalize_signing_document(&mixed_doc, &OwnedStringCodec).unwrap(),
      br#""owned""#
    );

    // Non-object envelope payload and zero expiry_window errors.
    let non_obj_env = SignedEnvelope::new(account.clone(), sig.clone(), ts, 42_u64);
    assert!(
      encode_signed_envelope_body(&non_obj_env, &codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let zero_win_env = SignedEnvelope::new(account, sig, ts, Empty).with_expiry_window(0);
    assert!(
      encode_signed_envelope_body(&zero_win_env, &codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    // Empty batches and cancel-all batch actions are rejected.
    let empty_batch = BatchOrderRequest::new(ThinVec::empty());
    assert!(
      PostBatchOrders::new(empty_batch)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    let lim = sign_envelope(
      &signer,
      OperationType::CreateOrder,
      CreateLimitOrder::new(
        Symbol::from_static("BTC"),
        Decimal::from(90_000_u32),
        Decimal::ONE,
        OrderSide::Bid,
        TimeInForce::Gtc,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let mkt = sign_envelope(
      &signer,
      OperationType::CreateMarketOrder,
      CreateMarketOrder::new(
        Symbol::from_static("BTC"),
        Decimal::ONE,
        OrderSide::Bid,
        Decimal::ONE,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let edit = sign_envelope(
      &signer,
      OperationType::EditOrder,
      EditOrder::new(
        Symbol::from_static("BTC"),
        Decimal::from(91_000_u32),
        Decimal::ONE,
      )
      .with_order_id(OrderId::new(1)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let cancel = sign_envelope(
      &signer,
      OperationType::CancelOrder,
      CancelOrder::new(Symbol::from_static("BTC")).with_order_id(OrderId::new(1)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let cancel_stop = sign_envelope(
      &signer,
      OperationType::CancelStopOrder,
      CancelStopOrder::new(Symbol::from_static("BTC")).with_order_id(OrderId::new(2)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let cancel_all = sign_envelope(
      &signer,
      OperationType::CancelAllOrders,
      CancelAllOrders::new(true, false),
      ts,
      5_000,
      &codec,
    )
    .unwrap();

    let unsupported_batch_op = PostBatchOrders::new(BatchOrderRequest::new(ThinVec::from([
      BatchAction::CreateLimit(Box::new(lim.clone())),
      BatchAction::CreateMarket(Box::new(mkt.clone())),
      BatchAction::Edit(Box::new(edit.clone())),
      BatchAction::Cancel(Box::new(cancel.clone())),
      BatchAction::CancelStop(Box::new(cancel_stop.clone())),
      BatchAction::CancelAll(Box::new(cancel_all)),
    ])));
    assert!(matches!(
      unsupported_batch_op.encode(&codec),
      Err(EncodeError::InvalidParameter(_))
    ));

    let second_lim = sign_envelope(
      &signer,
      OperationType::CreateOrder,
      CreateLimitOrder::new(
        Symbol::from_static("BTC"),
        Decimal::from(90_001_u32),
        Decimal::ONE,
        OrderSide::Bid,
        TimeInForce::Gtc,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let full_batch_op = PostBatchOrders::new(BatchOrderRequest::new(ThinVec::from([
      BatchAction::CreateLimit(Box::new(lim)),
      BatchAction::CreateMarket(Box::new(mkt)),
      BatchAction::Edit(Box::new(edit)),
      BatchAction::Cancel(Box::new(cancel)),
      BatchAction::CancelStop(Box::new(cancel_stop)),
      BatchAction::CreateLimit(Box::new(second_lim)),
    ])));
    let full_batch_req = full_batch_op.encode(&codec).unwrap();
    assert_eq!(full_batch_req.credit_cost(), DeciCredits::new(60));
    assert_eq!(
      full_batch_op
        .decode(200, br#"{"success":true,"data":null}"#, &codec)
        .unwrap_err(),
      DecodeError::Envelope(EnvelopeError::MissingData)
    );
    full_batch_op
      .decode(
        200,
        br#"{"success":true,"data":{"results":[{"success":true,"order_id":470506,"error":null},{"success":true,"order_id":470507,"error":null},{"success":true,"order_id":470508,"error":null},{"success":true,"order_id":null,"error":null},{"success":true,"order_id":null,"error":null},{"success":true,"order_id":470509,"error":null}]}}"#,
        &codec,
      )
      .unwrap();

    // operation.rs decoder edge branches: HTTP 200 success=false, MissingData, non-2xx.
    let ok_false = br#"{"success":false,"error":"oops","code":400}"#;
    let ok_null = br#"{"success":true,"data":null}"#;
    decode_pacifica_void(200, ok_null, &codec).unwrap();
    assert!(
      decode_pacifica_response::<_, u64>(200, ok_false, &codec)
        .unwrap_err()
        .is_api()
    );
    assert_eq!(
      decode_pacifica_response::<_, u64>(200, ok_null, &codec).unwrap_err(),
      DecodeError::Envelope(EnvelopeError::MissingData)
    );
    assert!(
      decode_pacifica_envelope::<_, u64>(500, b"err", &codec)
        .unwrap_err()
        .is_http_status()
    );
    assert!(
      decode_pacifica_envelope::<_, u64>(200, ok_false, &codec)
        .unwrap_err()
        .is_api()
    );
    assert!(
      decode_pacifica_void(500, b"err", &codec)
        .unwrap_err()
        .is_http_status()
    );
    assert!(
      decode_pacifica_void(200, ok_false, &codec)
        .unwrap_err()
        .is_api()
    );
  }

  #[test]
  fn all_market_account_and_trading_http_operations_encode_decode_and_guards() {
    use pacificacurl_types::{
      ThinVec,
      rest::{
        account::{
          BindAgentWalletRequest, CreateApiKeyRequest, CreateSubaccountRequest,
          RevokeApiKeyRequest, RevokeBuilderCodeRequest, SpotWithdrawRequest,
          SubaccountSpotTransferRequest, SubaccountTransferRequest, UpdateAccountSettingsRequest,
          UpdateAutoLendingRequest, UpdateIsolatedMarginRequest, UpdateMarginModeRequest,
          UpdateSpotSettingsRequest, WithdrawRequest,
        },
        vault::{
          ClaimLakeManagerRequest, ClaimLakeReferralCodeRequest, LakeBlacklistRequest,
          LakeDepositRequest, LakeMaxLeverageRequest, LakeWhitelistRequest, LakeWithdrawRequest,
          UpdateLakeDepositCapRequest,
        },
      },
    };

    use crate::http::account::{
      PostAddLakeBlacklist, PostAddLakeMaxLeverage, PostAddLakeWhitelist, PostBindAgentWallet,
      PostClaimLakeManager, PostClaimLakeReferralCode, PostCreateApiKey, PostLakeDeposit,
      PostLakeWithdraw, PostRemoveLakeBlacklist, PostRemoveLakeMaxLeverage,
      PostRemoveLakeWhitelist, PostRevokeApiKey, PostRevokeBuilderCode, PostSpotWithdraw,
      PostSubaccountSpotTransfer, PostSubaccountTransfer, PostUpdateAccountSettings,
      PostUpdateAutoLending, PostUpdateIsolatedMargin, PostUpdateLakeDepositCap,
      PostUpdateMarginMode, PostUpdateSpotSettings, PostWithdraw,
    };

    let codec = SerdeJson;
    let signer = StubSigner::main();
    let ts = TimestampMs::new(1_749_223_025_396);
    let account = SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap();
    let other_account = SolanaPubkey::try_new(AGENT_WALLET).unwrap();
    let sig = SolanaSignature::try_new(ZERO_SIG).unwrap();
    let void_ok = br#"{"success":true,"data":null}"#;
    let list_ok = br#"{"success":true,"data":[]}"#;

    // --- market.rs: all decode() + error guards + optional query omissions ---
    assert!(
      GetPrices::new()
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );

    let book_no_agg = GetOrderBook::new(Symbol::from_static("BTC"));
    assert_eq!(
      book_no_agg.encode(&codec).unwrap().path_and_query(),
      "/book?symbol=BTC"
    );
    let decoded_book = book_no_agg
      .decode(
        200,
        br#"{"success":true,"data":{"s":"BTC","l":[[],[]],"t":1}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(decoded_book.symbol(), "BTC");

    assert!(
      GetPublicTrades::new(Symbol::from_static(""))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    assert!(
      GetKlines::new(
        Symbol::from_static(""),
        CandleInterval::M1,
        TimestampMs::new(1)
      )
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );
    let kline_no_end = GetKlines::new(
      Symbol::from_static("BTC"),
      CandleInterval::M1,
      TimestampMs::new(1),
    );
    assert_eq!(
      kline_no_end.encode(&codec).unwrap().path_and_query(),
      "/kline?symbol=BTC&interval=1m&start_time=1"
    );
    assert!(
      kline_no_end
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );

    assert!(
      GetMarkKlines::new(
        Symbol::from_static(""),
        CandleInterval::M1,
        TimestampMs::new(1)
      )
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );
    assert!(
      GetMarkKlines::new(
        Symbol::from_static("BTC"),
        CandleInterval::M1,
        TimestampMs::new(5)
      )
      .with_end_time(TimestampMs::new(1))
      .encode(&codec)
      .unwrap_err()
      .is_invalid_parameter()
    );
    let mark_with_end = GetMarkKlines::new(
      Symbol::from_static("BTC"),
      CandleInterval::M1,
      TimestampMs::new(1),
    )
    .with_end_time(TimestampMs::new(5));
    assert_eq!(
      mark_with_end.encode(&codec).unwrap().path_and_query(),
      "/kline/mark?symbol=BTC&interval=1m&start_time=1&end_time=5"
    );
    assert!(
      mark_with_end
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );

    assert!(
      GetFundingRateHistory::new(Symbol::from_static(""))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetFundingRateHistory::new(Symbol::from_static("BTC"))
        .with_limit(0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert_eq!(
      GetFundingRateHistory::new(Symbol::from_static("BTC"))
        .encode(&codec)
        .unwrap()
        .path_and_query(),
      "/funding_rate/history?symbol=BTC"
    );

    assert!(
      GetFeeLevels::new()
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );
    let pool = GetLoanPool::new()
      .decode(
        200,
        br#"{"success":true,"data":{"total_borrowed":"0","total_borrowable":"1","utilization":"0","borrow_rate_apr":"0","borrow_rate_apy":"0","lend_rate_apr":"0","lend_rate_apy":"0","utilization_max":"0.9","auto_lender_entry_threshold":"100","updated_at":1}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(pool.total_borrowable(), Decimal::ONE);
    assert!(
      GetSpotAssets::new()
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetSpotBridgeInfo::new()
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetSpotBridgeParameters::new(Symbol::from_static(""))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetSpotBridgeParameters::new(Symbol::from_static("SOL/USDC"))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let bridge = GetSpotBridgeParameters::new(Symbol::from_static("USDC"))
      .decode(
        200,
        br#"{"success":true,"data":{"symbol":"USDC","minimum_deposit":"10","withdrawal_fee":"1","bridge_program":"PCFA5iYgmqK6MqPhWNKg7Yv7auX7VZ4Cx7T1eJyrAMH","mint":"EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v","decimals":6}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(bridge.symbol(), "USDC");

    // --- account.rs: all GET decode() + optional query params + POST encode()/decode()/guards ---
    let acct_info = GetAccountInfo::new(account.clone())
      .decode(
        200,
        br#"{"success":true,"data":{"balance":"1","fee_level":1,"account_equity":"1","available_to_spend":"1","available_to_withdraw":"1","total_margin_used":"0","cross_mmr":"0","positions_count":0,"orders_count":0}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(acct_info.fee_level(), 1);
    let _ = GetAccountSettings::new(account.clone())
      .decode(200, br#"{"success":true,"data":{}}"#, &codec)
      .unwrap();
    assert!(
      GetPositions::new(account.clone())
        .decode(200, list_ok, &codec)
        .unwrap()
        .data()
        .unwrap()
        .is_empty()
    );
    let fund_hist = GetAccountFundingHistory::new(account.clone())
      .with_cursor(Cursor::from_static("c1"))
      .with_limit(10);
    assert_eq!(
      fund_hist.encode(&codec).unwrap().path_and_query(),
      "/funding/history?account=CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh&cursor=c1&limit=10"
    );
    assert!(
      fund_hist
        .decode(200, list_ok, &codec)
        .unwrap()
        .data()
        .unwrap()
        .is_empty()
    );

    assert!(
      GetEquityHistory::new(account.clone(), "")
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetEquityHistory::new(account.clone(), "7d")
        .with_start_time(TimestampMs::new(20))
        .with_end_time(TimestampMs::new(10))
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetEquityHistory::new(account.clone(), "7d")
        .with_limit(0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let eq_7d = GetEquityHistory::new(account.clone(), "7d")
      .with_start_time(TimestampMs::new(10))
      .with_end_time(TimestampMs::new(20))
      .with_cursor(Cursor::from_static("c0"))
      .with_limit(5);
    assert_eq!(
      eq_7d.encode(&codec).unwrap().path_and_query(),
      "/portfolio?account=CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh&time_range=7d&start_time=10&end_time=20&cursor=c0&limit=5"
    );
    assert!(eq_7d.decode(200, list_ok, &codec).unwrap().is_empty());

    let bal_hist = GetBalanceHistory::new(account.clone())
      .with_cursor(Cursor::from_static("c2"))
      .with_limit(20)
      .with_include_trades(true);
    assert_eq!(
      bal_hist.encode(&codec).unwrap().path_and_query(),
      "/account/balance/history?account=CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh&cursor=c2&limit=20&include_trades=true"
    );
    assert!(
      bal_hist
        .decode(200, list_ok, &codec)
        .unwrap()
        .data()
        .unwrap()
        .is_empty()
    );

    let loan = GetAccountLoanInfo::new(account.clone())
      .decode(
        200,
        br#"{"success":true,"data":{"borrowed":"0","pending_interest":"0","collateral_utilization":"0","total_interest_earned":"0","total_interest_paid":"0","spot_balances":[],"updated_at":1}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(loan.borrowed(), Decimal::ZERO);
    assert!(
      GetBuilderApprovals::new(account.clone())
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetSubaccountList::new(account.clone())
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetLakeList::new()
        .decode(200, br#"{"success":true,"data":{"lakes":[]}}"#, &codec)
        .unwrap()
        .lakes()
        .is_empty()
    );

    macro_rules! check_void_post {
      ($op_ty:ty, $op_kind:expr, $payload:expr, $path:literal) => {{
        let env = sign_envelope(&signer, $op_kind, $payload, ts, 5_000, &codec).unwrap();
        let op = <$op_ty>::new(env);
        assert_eq!(op.encode(&codec).unwrap().path_and_query(), $path);
        op.decode(200, void_ok, &codec).unwrap();
      }};
    }

    check_void_post!(
      PostApproveBuilderCode,
      OperationType::ApproveBuilderCode,
      ApproveBuilderCodeRequest::new(BuilderCode::from_static("MYCODE"), Decimal::ONE),
      "/account/builder_codes/approve"
    );
    check_void_post!(
      PostRevokeBuilderCode,
      OperationType::RevokeBuilderCode,
      RevokeBuilderCodeRequest::new(BuilderCode::from_static("MYCODE")),
      "/account/builder_codes/revoke"
    );
    check_void_post!(
      PostBindAgentWallet,
      OperationType::BindAgentWallet,
      BindAgentWalletRequest::new(other_account.clone()),
      "/agent/bind"
    );
    check_void_post!(
      PostRevokeApiKey,
      OperationType::RevokeApiKey,
      RevokeApiKeyRequest::new("k1"),
      "/account/api_keys/revoke"
    );
    check_void_post!(
      PostUpdateMarginMode,
      OperationType::UpdateMarginMode,
      UpdateMarginModeRequest::new(Symbol::from_static("BTC"), true),
      "/account/margin"
    );
    check_void_post!(
      PostUpdateIsolatedMargin,
      OperationType::UpdateIsolatedMargin,
      UpdateIsolatedMarginRequest::new(Symbol::from_static("BTC"), Decimal::TEN),
      "/account/isolated_margin"
    );
    check_void_post!(
      PostWithdraw,
      OperationType::Withdraw,
      WithdrawRequest::new(Decimal::TEN),
      "/account/withdraw"
    );
    check_void_post!(
      PostSpotWithdraw,
      OperationType::SpotWithdraw,
      SpotWithdrawRequest::new(Symbol::from_static("SOL"), Decimal::ONE),
      "/account/spot/withdraw"
    );
    check_void_post!(
      PostUpdateSpotSettings,
      OperationType::UpdateSpotSettings,
      UpdateSpotSettingsRequest::new(Symbol::from_static("SOL"), true),
      "/account/spot/settings"
    );
    check_void_post!(
      PostUpdateAutoLending,
      OperationType::UpdateAutoLending,
      UpdateAutoLendingRequest::new(true),
      "/account/auto_lending"
    );
    check_void_post!(
      PostUpdateAccountSettings,
      OperationType::UpdateAccountSettings,
      UpdateAccountSettingsRequest::new(),
      "/account/settings"
    );
    check_void_post!(
      PostSubaccountTransfer,
      OperationType::SubaccountTransfer,
      SubaccountTransferRequest::new(other_account.clone(), Decimal::TEN),
      "/account/subaccount/transfer"
    );
    check_void_post!(
      PostSubaccountSpotTransfer,
      OperationType::SubaccountSpotTransfer,
      SubaccountSpotTransferRequest::new(
        other_account.clone(),
        Symbol::from_static("SOL"),
        Decimal::ONE
      ),
      "/account/subaccount/spot_transfer"
    );
    check_void_post!(
      PostClaimLakeReferralCode,
      OperationType::ClaimLakeReferralCode,
      ClaimLakeReferralCodeRequest::new(account.clone(), "REF"),
      "/lake/claim_referral_code"
    );
    check_void_post!(
      PostLakeDeposit,
      OperationType::DepositLake,
      LakeDepositRequest::new(account.clone(), Decimal::TEN),
      "/lake/deposit"
    );
    check_void_post!(
      PostClaimLakeManager,
      OperationType::ClaimLakeManager,
      ClaimLakeManagerRequest::new(account.clone()),
      "/lake/claim_manager"
    );
    check_void_post!(
      PostLakeWithdraw,
      OperationType::WithdrawLake,
      LakeWithdrawRequest::new(account.clone(), Decimal::TEN),
      "/lake/withdraw"
    );
    check_void_post!(
      PostUpdateLakeDepositCap,
      OperationType::UpdateLakeDepositCap,
      UpdateLakeDepositCapRequest::new(account.clone(), Decimal::from(500_u32)),
      "/lake/update_deposit_cap"
    );
    check_void_post!(
      PostAddLakeWhitelist,
      OperationType::AddLakeWhitelist,
      LakeWhitelistRequest::new(account.clone(), ThinVec::empty()),
      "/lake/add_whitelist"
    );
    check_void_post!(
      PostRemoveLakeWhitelist,
      OperationType::RemoveLakeWhitelist,
      LakeWhitelistRequest::new(account.clone(), ThinVec::empty()),
      "/lake/remove_whitelist"
    );
    check_void_post!(
      PostAddLakeBlacklist,
      OperationType::AddLakeBlacklist,
      LakeBlacklistRequest::new(account.clone()),
      "/lake/add_blacklist"
    );
    check_void_post!(
      PostRemoveLakeBlacklist,
      OperationType::RemoveLakeBlacklist,
      LakeBlacklistRequest::new(account.clone()),
      "/lake/remove_blacklist"
    );
    check_void_post!(
      PostAddLakeMaxLeverage,
      OperationType::AddLakeMaxLeverage,
      LakeMaxLeverageRequest::new(account.clone(), Symbol::from_static("BTC"))
        .with_max_leverage(10),
      "/lake/add_max_leverage"
    );
    check_void_post!(
      PostRemoveLakeMaxLeverage,
      OperationType::RemoveLakeMaxLeverage,
      LakeMaxLeverageRequest::new(account.clone(), Symbol::from_static("BTC")),
      "/lake/remove_max_leverage"
    );

    let create_key_env = sign_envelope(
      &signer,
      OperationType::CreateApiKey,
      CreateApiKeyRequest::new(),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let create_key_op = PostCreateApiKey::new(create_key_env);
    assert_eq!(
      create_key_op.encode(&codec).unwrap().path_and_query(),
      "/account/api_keys/create"
    );
    let key_info = create_key_op
      .decode(
        200,
        br#"{"success":true,"data":{"api_key":"k1","created_at":1}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(key_info.api_key(), "k1");

    let empty_env = sign_envelope(
      &signer,
      OperationType::ListApiKeys,
      Empty,
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostListApiKeys::new(empty_env.clone())
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      !PostTwoFactorStatus::new(empty_env)
        .decode(200, br#"{"success":true,"data":{"enabled":false}}"#, &codec)
        .unwrap()
        .enabled()
    );

    let bad_lake_env = sign_envelope(
      &signer,
      OperationType::CreateLake,
      CreateLakeRequest::new(""),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCreateLake::new(bad_lake_env)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_lake_env = sign_envelope(
      &signer,
      OperationType::CreateLake,
      CreateLakeRequest::new("Alpha"),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let created_lake = PostCreateLake::new(good_lake_env)
      .decode(
        200,
        br#"{"success":true,"data":{"address":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","creator":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","nickname":"Alpha","lp_shares":"0","manager_shares":"0","lp_balance":"0","manager_balance":"0","last_checked_equity":"0","high_watermark":"0","created_at":1}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(created_lake.nickname(), Some("Alpha"));

    let bad_sub = CreateSubaccountRequest::new(
      account.clone(),
      account.clone(),
      sig.clone(),
      sig.clone(),
      ts,
    );
    assert!(
      PostCreateSubaccount::new(bad_sub)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_sub =
      CreateSubaccountRequest::new(account.clone(), other_account, sig.clone(), sig, ts);
    PostCreateSubaccount::new(good_sub)
      .decode(200, void_ok, &codec)
      .unwrap();

    // --- trading.rs: all guards + all decode() + optional query branches ---
    let bad_lim_sym = sign_envelope(
      &signer,
      OperationType::CreateOrder,
      CreateLimitOrder::new(
        Symbol::from_static(""),
        Decimal::ONE,
        Decimal::ONE,
        OrderSide::Bid,
        TimeInForce::Gtc,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCreateLimitOrder::new(bad_lim_sym)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    let bad_mkt_sym = sign_envelope(
      &signer,
      OperationType::CreateMarketOrder,
      CreateMarketOrder::new(
        Symbol::from_static(""),
        Decimal::ONE,
        OrderSide::Bid,
        Decimal::ONE,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCreateMarketOrder::new(bad_mkt_sym)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let bad_mkt_amt = sign_envelope(
      &signer,
      OperationType::CreateMarketOrder,
      CreateMarketOrder::new(
        Symbol::from_static("BTC"),
        Decimal::ZERO,
        OrderSide::Bid,
        Decimal::ONE,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCreateMarketOrder::new(bad_mkt_amt)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_mkt = sign_envelope(
      &signer,
      OperationType::CreateMarketOrder,
      CreateMarketOrder::new(
        Symbol::from_static("BTC"),
        Decimal::ONE,
        OrderSide::Bid,
        Decimal::ONE,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCreateMarketOrder::new(good_mkt)
        .decode(200, br#"{"success":true,"data":{"order_id":1}}"#, &codec)
        .unwrap()
        .order_id(),
      OrderId::new(1)
    );

    let bad_stop = sign_envelope(
      &signer,
      OperationType::CreateStopOrder,
      CreateStopOrder::new(
        Symbol::from_static(""),
        OrderSide::Ask,
        Decimal::ONE,
        Decimal::ONE,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCreateStopOrder::new(bad_stop)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_stop = sign_envelope(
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
      PostCreateStopOrder::new(good_stop)
        .decode(200, br#"{"success":true,"data":{"order_id":2}}"#, &codec)
        .unwrap()
        .order_id(),
      OrderId::new(2)
    );

    let bad_tpsl_sym = sign_envelope(
      &signer,
      OperationType::SetPositionTpsl,
      PositionTpSl::new(Symbol::from_static("")),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostPositionTpSl::new(bad_tpsl_sym)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let bad_tpsl_empty = sign_envelope(
      &signer,
      OperationType::SetPositionTpsl,
      PositionTpSl::new(Symbol::from_static("BTC")),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostPositionTpSl::new(bad_tpsl_empty)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_tpsl = sign_envelope(
      &signer,
      OperationType::SetPositionTpsl,
      PositionTpSl::new(Symbol::from_static("BTC"))
        .with_take_profit(OrderTpSl::new(Decimal::from(120_000_u32))),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    PostPositionTpSl::new(good_tpsl)
      .decode(200, void_ok, &codec)
      .unwrap();

    let bad_edit_id = sign_envelope(
      &signer,
      OperationType::EditOrder,
      EditOrder::new(Symbol::from_static("BTC"), Decimal::ONE, Decimal::ONE),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostEditOrder::new(bad_edit_id)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let bad_edit_px = sign_envelope(
      &signer,
      OperationType::EditOrder,
      EditOrder::new(Symbol::from_static("BTC"), Decimal::ZERO, Decimal::ONE)
        .with_order_id(OrderId::new(1)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostEditOrder::new(bad_edit_px)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_edit = sign_envelope(
      &signer,
      OperationType::EditOrder,
      EditOrder::new(Symbol::from_static("BTC"), Decimal::ONE, Decimal::ONE)
        .with_order_id(OrderId::new(1)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostEditOrder::new(good_edit)
        .decode(200, br#"{"success":true,"data":{"order_id":3}}"#, &codec)
        .unwrap()
        .order_id(),
      OrderId::new(3)
    );

    let bad_cancel = sign_envelope(
      &signer,
      OperationType::CancelOrder,
      CancelOrder::new(Symbol::from_static("BTC")),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCancelOrder::new(bad_cancel)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    let bad_cancel_stop = sign_envelope(
      &signer,
      OperationType::CancelStopOrder,
      CancelStopOrder::new(Symbol::from_static("BTC")),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCancelStopOrder::new(bad_cancel_stop)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_cancel_stop = sign_envelope(
      &signer,
      OperationType::CancelStopOrder,
      CancelStopOrder::new(Symbol::from_static("BTC")).with_order_id(OrderId::new(9)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    PostCancelStopOrder::new(good_cancel_stop)
      .decode(200, void_ok, &codec)
      .unwrap();

    let bad_cancel_all = sign_envelope(
      &signer,
      OperationType::CancelAllOrders,
      CancelAllOrders::new(false, false),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCancelAllOrders::new(bad_cancel_all)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );

    let strat_id = StrategyId::try_new_uuid("0f8e7c2a-4b1d-4e5f-9a3b-2c1d0e9f8a7b").unwrap();
    let strat_json = br#"{"success":true,"data":{"strategy_id":"0f8e7c2a-4b1d-4e5f-9a3b-2c1d0e9f8a7b","revision":1,"account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","strategy_type":"auto_chase","definition":{"strategy_type":"auto_chase","params":{}},"lifecycle":"open","phase":"running","state":{},"applied_trade_history_id":0,"applied_order_history_id":0,"created_at_ms":1,"updated_at_ms":1,"owned_orders":[]}}"#;
    let create_strat_env = sign_envelope(
      &signer,
      OperationType::CreateOrderStrategy,
      CreateOrderStrategy::new(StrategyType::Chase, OrderStrategyParams::new()),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostCreateOrderStrategy::new(create_strat_env)
        .decode(200, strat_json, &codec)
        .unwrap()
        .strategy_id(),
      &strat_id
    );
    let edit_strat_env = sign_envelope(
      &signer,
      OperationType::EditOrderStrategy,
      EditOrderStrategy::new(strat_id.clone(), OrderStrategyParams::new()),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert_eq!(
      PostEditOrderStrategy::new(edit_strat_env)
        .decode(200, strat_json, &codec)
        .unwrap()
        .strategy_id(),
      &strat_id
    );
    let cancel_strat_env = sign_envelope(
      &signer,
      OperationType::CancelOrderStrategy,
      CancelOrderStrategy::new(strat_id.clone()),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    PostCancelOrderStrategy::new(cancel_strat_env)
      .decode(200, void_ok, &codec)
      .unwrap();

    let bad_twap = sign_envelope(
      &signer,
      OperationType::CreateTwapOrder,
      CreateTwapOrder::new(
        Symbol::from_static("ETH"),
        OrderSide::Bid,
        Decimal::TEN,
        Decimal::ONE,
        0,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCreateTwapOrder::new(bad_twap)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_twap = sign_envelope(
      &signer,
      OperationType::CreateTwapOrder,
      CreateTwapOrder::new(
        Symbol::from_static("ETH"),
        OrderSide::Bid,
        Decimal::TEN,
        Decimal::ONE,
        3_600,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let twap_decoded = PostCreateTwapOrder::new(good_twap)
      .decode(
        200,
        br#"{"success":true,"data":{"symbol":"ETH","side":"bid","initial_amount":"10","filled_amount":"0","reduce_only":false,"duration_seconds":3600,"slippage_percent":"0.5","status":"active","created_at_ms":1,"updated_at_ms":1}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(twap_decoded.symbol(), "ETH");

    let bad_cancel_twap = sign_envelope(
      &signer,
      OperationType::CancelTwapOrder,
      CancelTwapOrder::new(Symbol::from_static("ETH")),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCancelTwapOrder::new(bad_cancel_twap)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_cancel_twap = sign_envelope(
      &signer,
      OperationType::CancelTwapOrder,
      CancelTwapOrder::new(Symbol::from_static("ETH")).with_twap_order_id(TwapId::new(11)),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    PostCancelTwapOrder::new(good_cancel_twap)
      .decode(200, void_ok, &codec)
      .unwrap();

    let bad_print = sign_envelope(
      &signer,
      OperationType::CreatePrintOrder,
      CreatePrintOrder::new(
        Symbol::from_static("BTC"),
        OrderSide::Bid,
        Decimal::TEN,
        Decimal::from(95_000_u32),
        5,
        0,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    assert!(
      PostCreatePrintOrder::new(bad_print)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    let good_print = sign_envelope(
      &signer,
      OperationType::CreatePrintOrder,
      CreatePrintOrder::new(
        Symbol::from_static("BTC"),
        OrderSide::Bid,
        Decimal::TEN,
        Decimal::from(95_000_u32),
        5,
        86_400,
      ),
      ts,
      5_000,
      &codec,
    )
    .unwrap();
    let print_decoded = PostCreatePrintOrder::new(good_print)
      .decode(
        200,
        br#"{"success":true,"data":{"order_id":1,"symbol":"BTC","side":"bid","amount":"100","target_price":"95000","leverage":5,"premium_earned":"0","status":"active","created_at":1,"updated_at":1}}"#,
        &codec,
      )
      .unwrap();
    assert_eq!(print_decoded.order_id(), OrderId::new(1));

    // Trading GET decode() and optional query combinations.
    assert!(
      GetOpenOrders::new(account.clone())
        .decode(200, list_ok, &codec)
        .unwrap()
        .data()
        .unwrap()
        .is_empty()
    );
    let ord_hist_cur = GetOrderHistory::new(account.clone()).with_cursor(Cursor::from_static("c1"));
    assert_eq!(
      ord_hist_cur.encode(&codec).unwrap().path_and_query(),
      "/orders/history?account=CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh&cursor=c1"
    );
    assert!(
      ord_hist_cur
        .decode(200, list_ok, &codec)
        .unwrap()
        .data()
        .unwrap()
        .is_empty()
    );
    assert!(
      GetOrderHistoryById::new(OrderId::new(1))
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );
    let trades_full = GetAccountTrades::new(account.clone())
      .with_symbol(Symbol::from_static("BTC"))
      .with_cursor(Cursor::from_static("c3"))
      .with_limit(5);
    assert_eq!(
      trades_full.encode(&codec).unwrap().path_and_query(),
      "/trades/history?account=CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh&symbol=BTC&cursor=c3&limit=5"
    );
    assert!(
      trades_full
        .decode(200, list_ok, &codec)
        .unwrap()
        .data()
        .unwrap()
        .is_empty()
    );
    assert!(
      GetOpenOrderStrategies::new(account.clone())
        .with_limit(0)
        .encode(&codec)
        .unwrap_err()
        .is_invalid_parameter()
    );
    assert!(
      GetOpenOrderStrategies::new(account.clone())
        .decode(
          200,
          br#"{"success":true,"data":{"strategies":[],"total":0,"limit":100,"offset":0,"has_more":false}}"#,
          &codec,
        )
        .unwrap()
        .strategies()
        .is_empty()
    );
    assert!(
      GetOrderStrategyById::new(StrategyId::from_static("not-a-uuid"), account.clone())
        .encode(&codec)
        .unwrap_err()
        .is_invalid_uuid()
    );
    assert_eq!(
      GetOrderStrategyById::new(strat_id.clone(), account.clone())
        .decode(200, strat_json, &codec)
        .unwrap()
        .strategy_id(),
      &strat_id
    );
    assert!(
      GetOrderStrategyTimeline::new(StrategyId::from_static("not-a-uuid"), account.clone())
        .encode(&codec)
        .unwrap_err()
        .is_invalid_uuid()
    );
    assert!(
      GetOrderStrategyTimeline::new(strat_id, account.clone())
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );
    assert!(
      GetOpenTwapOrders::new(account.clone())
        .decode(200, list_ok, &codec)
        .unwrap()
        .is_empty()
    );
    let twap_hist = GetTwapRecordsHistory::new(account)
      .with_cursor(Cursor::from_static("c4"))
      .with_limit(15);
    assert_eq!(
      twap_hist.encode(&codec).unwrap().path_and_query(),
      "/twaps/history?account=CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh&cursor=c4&limit=15"
    );
    assert!(
      twap_hist
        .decode(
          200,
          br#"{"success":true,"data":{"records":[],"next_cursor":null,"has_more":false}}"#,
          &codec,
        )
        .unwrap()
        .data()
        .unwrap()
        .records()
        .is_empty()
    );
  }

  #[test]
  fn ws_session_and_book_edge_branches() {
    let codec = SerdeJson;

    // L2BookState without `li` and last_timestamp().
    let no_li_book: OrderBook = codec
      .decode_slice(br#"{"s":"BTC","l":[[],[]],"t":2000}"#)
      .unwrap();
    let mut book = L2BookState::new(Symbol::from_static("BTC"));
    assert_eq!(
      book.apply_snapshot(&no_li_book),
      BookApplyOutcome::AppliedSnapshot
    );
    assert_eq!(book.last_id(), None);
    assert_eq!(book.last_timestamp(), Some(TimestampMs::new(2_000)));

    // WsSessionConfig::default(), disconnected on_tick/on_disconnected/unsubscribe, whitespace,
    // Book/Trades/other push frames, ActionResponse rl with budget=None, invalid UTF-8 codec.
    let cfg = WsSessionConfig::default();
    let mut ws = WsSession::new(cfg);
    assert_eq!(ws.config(), cfg);
    ws.on_disconnected();
    ws.on_tick(500);
    assert!(ws.poll_outbound().is_none());

    let prices_sub = WsSubscribeSource::Prices;
    assert!(!ws.unsubscribe(&prices_sub, &codec).unwrap());
    assert!(ws.subscribe(prices_sub.clone(), &codec).unwrap());
    assert!(ws.unsubscribe(&prices_sub, &codec).unwrap());
    assert!(ws.poll_outbound().is_none());

    ws.on_connected(1_000, &codec).unwrap();
    let _ = ws.poll_event();

    // Whitespace-only text frame is ignored.
    ws.on_text_frame(1_050, "   \r\n\t ", None, &codec).unwrap();
    assert!(ws.poll_event().is_none());

    // Book push (with and without `li`), Trades push, and generic `other` push (Prices).
    ws.on_text_frame(
      1_100,
      r#"{"channel":"book","data":{"s":"BTC","l":[[],[]],"t":1100,"li":10}}"#,
      None,
      &codec,
    )
    .unwrap();
    assert_eq!(
      ws.last_id(&Symbol::from_static("BTC")),
      Some(LastId::new(10))
    );
    assert!(ws.poll_event().unwrap().is_push());

    ws.on_text_frame(
      1_150,
      r#"{"channel":"book","data":{"s":"BTC","l":[[],[]],"t":1150}}"#,
      None,
      &codec,
    )
    .unwrap();
    assert!(ws.poll_event().unwrap().is_push());

    ws.on_text_frame(
      1_200,
      r#"{"channel":"trades","data":[{"h":1,"s":"SOL","a":"1","p":"150","d":"open_long","tc":"normal","t":1200,"li":20}]}"#,
      None,
      &codec,
    )
    .unwrap();
    assert_eq!(
      ws.last_id(&Symbol::from_static("SOL")),
      Some(LastId::new(20))
    );
    assert!(ws.poll_event().unwrap().is_push());

    ws.on_text_frame(1_250, r#"{"channel":"prices","data":[]}"#, None, &codec)
      .unwrap();
    assert!(ws.poll_event().unwrap().is_push());

    // ActionResponse with `rl` and `budget: None`.
    ws.on_text_frame(
      1_300,
      r#"{"code":200,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1300,"type":"create_order","rl":{"r":9990,"q":10000,"t":1000}}"#,
      None,
      &codec,
    )
    .unwrap();
    assert!(ws.poll_event().unwrap().is_action_ok());

    // Non-UTF-8 codec triggers InvalidUtf8 error path in enqueue_request.
    struct BadUtf8Codec;
    impl JsonCodec for BadUtf8Codec {
      fn encode_vec<T: serde::Serialize + ?Sized>(
        &self,
        _value: &T,
      ) -> Result<std::vec::Vec<u8>, tidecurl_utils::JsonError> {
        Ok(std::vec![0xFF])
      }

      fn decode_slice<T: serde::de::DeserializeOwned>(
        &self,
        bytes: &[u8],
      ) -> Result<T, tidecurl_utils::JsonError> {
        SerdeJson.decode_slice(bytes)
      }
    }
    let err = ws
      .subscribe(WsSubscribeSource::Prices, &BadUtf8Codec)
      .unwrap_err();
    assert!(matches!(
      err,
      WsProtocolError::Decode(DecodeError::InvalidUtf8(_))
    ));
  }
}
