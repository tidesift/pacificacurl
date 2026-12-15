use core::{mem::size_of, str::FromStr, time::Duration};
use std::string::ToString;

use crate::{
  BusinessErrorCode, CandleInterval, DEFAULT_EXPIRY_WINDOW_MS, DeciCredits, Decimal, ExecutionMode,
  HistoryId, InstrumentType, LastId, OperationType, OrderId, OrderSide, StrategyId, ThinVec,
  TimeInForce, TimestampMs, TradeCause, TradeEventType, TradeSide, TriggerDirection, TwapId,
  Utf8Bytes, WsErrorCode, WsMethod,
  ids::{
    decode_base58_32, decode_base58_64, is_valid_solana_pubkey, is_valid_solana_signature,
    is_valid_uuid_str,
  },
  solana::{
    CENTRAL_STATE, DEPOSIT_DISCRIMINATOR, EVENT_AUTHORITY_SEED, MIN_DEPOSIT_USDC_BASE_UNITS,
    PACIFICA_VAULT, PROGRAM_ID, USDC_DECIMALS, USDC_MINT,
  },
};

#[test]
fn decimal_exact_precision_and_arithmetic() {
  let wide = Decimal::from_str_exact("117170.4103040000").unwrap();
  assert_eq!(wide.to_string(), "117170.4103040000");
  assert_eq!(wide.normalize().to_string(), "117170.410304");
  assert_eq!(wide.scale(), 10);
  assert!(wide.is_positive());
  assert!(!wide.is_negative());
  assert!(!wide.is_zero());

  let from_utf8 = Decimal::try_from(Utf8Bytes::from_static("0.0000125")).unwrap();
  assert_eq!(from_utf8.to_string(), "0.0000125");
  assert_eq!(from_utf8.scale(), 7);

  let neg = -Decimal::ONE;
  assert!(neg.is_negative());
  assert_eq!(neg.abs(), Decimal::ONE);
  assert!(Decimal::ZERO.is_zero());
  assert!(!Decimal::ZERO.is_negative());
  assert!(!Decimal::ZERO.is_positive());

  let usdc = Decimal::from_scaled_u64(MIN_DEPOSIT_USDC_BASE_UNITS, USDC_DECIMALS).unwrap();
  assert_eq!(usdc.to_string(), "10.000000");
  assert_eq!(
    Decimal::from_scaled_i64(-250, 2).unwrap().to_string(),
    "-2.50"
  );
  assert!(Decimal::from_scaled_u64(1, 29).is_none());

  assert_eq!(
    Decimal::from(2_u32).checked_add(Decimal::from(3_u32)),
    Some(Decimal::from(5_u32))
  );
  assert_eq!(
    Decimal::TEN.checked_sub(Decimal::ONE),
    Some(Decimal::from(9_u32))
  );
  assert_eq!(
    Decimal::TEN.checked_mul(Decimal::TEN),
    Some(Decimal::from(100_u32))
  );
  assert_eq!(Decimal::TEN.checked_div(Decimal::ZERO), None);
  assert!(Decimal::from_str_exact("not-a-decimal").is_err());
}

#[test]
fn ids_deci_credits_and_base58_validation() {
  assert_eq!(DEFAULT_EXPIRY_WINDOW_MS, 30_000);
  assert_eq!(OrderId::new(315_979_358).get(), 315_979_358);
  assert_eq!(OrderId::from_str("42").unwrap(), OrderId::new(42));
  assert_eq!(LastId::new(18_450_249_002).to_string(), "18450249002");
  assert_eq!(HistoryId::new(19_329_801).get(), 19_329_801);
  assert_eq!(StrategyId::new(77).get(), 77);
  assert_eq!(TwapId::new(13_753_364).get(), 13_753_364);

  let ts = TimestampMs::new(1_748_970_123_456);
  assert!(!ts.is_zero());
  assert_eq!(ts.as_millis(), 1_748_970_123_456);
  assert!(TimestampMs::ZERO.is_zero());

  let credits = DeciCredits::new(995);
  assert_eq!(credits.get(), 995);
  assert_eq!(credits.whole_credits(), 99);
  assert_eq!(credits.tenths(), 5);
  assert_eq!(credits.to_string(), "99.5");
  assert_eq!(credits.as_decimal().unwrap().to_string(), "99.5");
  assert_eq!(
    DeciCredits::from_whole_credits(100),
    Some(DeciCredits::new(1_000))
  );
  assert_eq!(DeciCredits::from_whole_credits(u64::MAX), None);
  assert_eq!(DeciCredits::HALF_CREDIT.to_string(), "0.5");
  assert_eq!(DeciCredits::ONE_CREDIT.to_string(), "1.0");

  // Official Pacifica Solana addresses and Anchor discriminator.
  assert_eq!(EVENT_AUTHORITY_SEED, b"__event_authority");
  assert_eq!(
    DEPOSIT_DISCRIMINATOR,
    [0xf2, 0x23, 0xc6, 0x89, 0x52, 0xe1, 0xf2, 0xb6]
  );
  for addr in [
    PROGRAM_ID,
    CENTRAL_STATE,
    PACIFICA_VAULT,
    USDC_MINT,
    "11111111111111111111111111111111",
    "CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh",
    "9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu",
  ] {
    assert!(
      is_valid_solana_pubkey(addr),
      "expected valid pubkey: {addr}"
    );
    assert!(decode_base58_32(addr).is_ok());
  }
  assert_eq!(
    decode_base58_32("11111111111111111111111111111111").unwrap(),
    [0u8; 32]
  );
  for bad in [
    "",
    "1111111",
    "111111111111111111111111111111111",
    "0CFA5iYgmqK6MqPhWNKg7Yv7auX7VZ4Cx7T1eJyrAMH",
    "OCFA5iYgmqK6MqPhWNKg7Yv7auX7VZ4Cx7T1eJyrAMH",
    "ICFA5iYgmqK6MqPhWNKg7Yv7auX7VZ4Cx7T1eJyrAMH",
    "lCFA5iYgmqK6MqPhWNKg7Yv7auX7VZ4Cx7T1eJyrAMH",
    "2g",
  ] {
    assert!(
      !is_valid_solana_pubkey(bad),
      "expected invalid pubkey: {bad}"
    );
  }

  let zero_sig = "1111111111111111111111111111111111111111111111111111111111111111";
  assert!(is_valid_solana_signature(zero_sig));
  assert_eq!(decode_base58_64(zero_sig).unwrap(), [0u8; 64]);
  assert!(!is_valid_solana_signature("too-short"));

  assert!(is_valid_uuid_str("12345678-1234-1234-1234-123456789abc"));
  assert!(!is_valid_uuid_str("12345678123412341234123456789abc"));
  assert!(!is_valid_uuid_str("12345678-1234-1234-1234-123456789abg"));
}

#[test]
fn closed_enums_and_all_58_operation_types_round_trip() {
  assert_eq!(OrderSide::Bid.opposite(), OrderSide::Ask);
  assert_eq!(OrderSide::Ask.opposite(), OrderSide::Bid);
  assert_eq!(
    InstrumentType::from_str("perpetual").unwrap(),
    InstrumentType::Perpetual
  );
  assert_eq!(
    InstrumentType::from_str("spot").unwrap(),
    InstrumentType::Spot
  );
  assert_eq!(
    ExecutionMode::from_str("orderbook").unwrap(),
    ExecutionMode::Orderbook
  );
  assert_eq!(ExecutionMode::from_str("rfq").unwrap(), ExecutionMode::Rfq);
  assert_eq!(
    TradeSide::from_str("open_long").unwrap(),
    TradeSide::OpenLong
  );
  assert_eq!(
    TradeSide::from_str("open_short").unwrap(),
    TradeSide::OpenShort
  );
  assert_eq!(
    TradeSide::from_str("close_long").unwrap(),
    TradeSide::CloseLong
  );
  assert_eq!(
    TradeSide::from_str("close_short").unwrap(),
    TradeSide::CloseShort
  );
  assert_eq!(
    TradeEventType::from_str("fulfill_taker").unwrap(),
    TradeEventType::FulfillTaker
  );
  assert_eq!(
    TradeEventType::from_str("fulfill_maker").unwrap(),
    TradeEventType::FulfillMaker
  );
  assert_eq!(TradeCause::from_str("normal").unwrap(), TradeCause::Normal);
  assert_eq!(
    TradeCause::from_str("liquidation").unwrap(),
    TradeCause::Liquidation
  );
  assert_eq!(
    TradeCause::from_str("market_liquidation").unwrap(),
    TradeCause::MarketLiquidation
  );
  assert_eq!(
    TradeCause::from_str("backstop_liquidation").unwrap(),
    TradeCause::BackstopLiquidation
  );
  assert_eq!(
    TradeCause::from_str("settlement").unwrap(),
    TradeCause::Settlement
  );
  assert_eq!(TimeInForce::from_str("GTC").unwrap(), TimeInForce::Gtc);
  assert_eq!(TimeInForce::from_str("IOC").unwrap(), TimeInForce::Ioc);
  assert_eq!(TimeInForce::from_str("ALO").unwrap(), TimeInForce::Alo);
  assert_eq!(TimeInForce::from_str("TOB").unwrap(), TimeInForce::Tob);
  assert_eq!(
    TriggerDirection::from_str("above").unwrap(),
    TriggerDirection::Above
  );
  assert_eq!(
    TriggerDirection::from_str("below").unwrap(),
    TriggerDirection::Below
  );
  assert_eq!(
    WsMethod::from_str("subscribe").unwrap(),
    WsMethod::Subscribe
  );
  assert_eq!(
    WsMethod::from_str("unsubscribe").unwrap(),
    WsMethod::Unsubscribe
  );
  assert_eq!(WsMethod::from_str("ping").unwrap(), WsMethod::Ping);

  let intervals = [
    ("1m", CandleInterval::M1, 60),
    ("3m", CandleInterval::M3, 180),
    ("5m", CandleInterval::M5, 300),
    ("15m", CandleInterval::M15, 900),
    ("30m", CandleInterval::M30, 1_800),
    ("1h", CandleInterval::H1, 3_600),
    ("2h", CandleInterval::H2, 7_200),
    ("4h", CandleInterval::H4, 14_400),
    ("8h", CandleInterval::H8, 28_800),
    ("12h", CandleInterval::H12, 43_200),
    ("1d", CandleInterval::D1, 86_400),
  ];
  for (wire, variant, secs) in intervals {
    assert_eq!(CandleInterval::from_str(wire).unwrap(), variant);
    assert_eq!(variant.as_str(), wire);
    assert_eq!(variant.as_duration(), Duration::from_secs(secs));
  }

  let ops = [
    ("create_order", OperationType::CreateOrder),
    ("create_market_order", OperationType::CreateMarketOrder),
    ("create_stop_order", OperationType::CreateStopOrder),
    ("set_position_tpsl", OperationType::SetPositionTpsl),
    ("edit_order", OperationType::EditOrder),
    ("cancel_order", OperationType::CancelOrder),
    ("cancel_stop_order", OperationType::CancelStopOrder),
    ("cancel_all_orders", OperationType::CancelAllOrders),
    ("batch_order", OperationType::BatchOrder),
    ("create_order_strategy", OperationType::CreateOrderStrategy),
    ("edit_order_strategy", OperationType::EditOrderStrategy),
    ("cancel_order_strategy", OperationType::CancelOrderStrategy),
    ("create_twap_order", OperationType::CreateTwapOrder),
    ("cancel_twap_order", OperationType::CancelTwapOrder),
    ("create_print_order", OperationType::CreatePrintOrder),
    ("approve_builder_code", OperationType::ApproveBuilderCode),
    ("revoke_builder_code", OperationType::RevokeBuilderCode),
    ("bind_agent_wallet", OperationType::BindAgentWallet),
    ("revoke_agent_wallet", OperationType::RevokeAgentWallet),
    ("create_api_key", OperationType::CreateApiKey),
    ("revoke_api_key", OperationType::RevokeApiKey),
    ("list_api_keys", OperationType::ListApiKeys),
    (
      "update_account_settings",
      OperationType::UpdateAccountSettings,
    ),
    ("update_leverage", OperationType::UpdateLeverage),
    ("update_margin_mode", OperationType::UpdateMarginMode),
    (
      "update_isolated_margin",
      OperationType::UpdateIsolatedMargin,
    ),
    ("withdraw", OperationType::Withdraw),
    ("update_spot_settings", OperationType::UpdateSpotSettings),
    ("update_auto_lending", OperationType::UpdateAutoLending),
    ("spot_withdraw", OperationType::SpotWithdraw),
    ("claim_referral_code", OperationType::ClaimReferralCode),
    ("subaccount_initiate", OperationType::SubaccountInitiate),
    ("subaccount_confirm", OperationType::SubaccountConfirm),
    ("subaccount_transfer", OperationType::SubaccountTransfer),
    (
      "subaccount_spot_transfer",
      OperationType::SubaccountSpotTransfer,
    ),
    ("create_lake", OperationType::CreateLake),
    (
      "claim_lake_referral_code",
      OperationType::ClaimLakeReferralCode,
    ),
    ("deposit_lake", OperationType::DepositLake),
    ("claim_lake_manager", OperationType::ClaimLakeManager),
    ("withdraw_lake", OperationType::WithdrawLake),
    (
      "update_lake_deposit_cap",
      OperationType::UpdateLakeDepositCap,
    ),
    ("add_lake_whitelist", OperationType::AddLakeWhitelist),
    ("remove_lake_whitelist", OperationType::RemoveLakeWhitelist),
    ("add_lake_blacklist", OperationType::AddLakeBlacklist),
    ("remove_lake_blacklist", OperationType::RemoveLakeBlacklist),
    ("add_lake_max_leverage", OperationType::AddLakeMaxLeverage),
    (
      "remove_lake_max_leverage",
      OperationType::RemoveLakeMaxLeverage,
    ),
    ("close_lake", OperationType::CloseLake),
    ("two_factor_status", OperationType::TwoFactorStatus),
    ("setup_totp", OperationType::SetupTotp),
    ("verify_totp", OperationType::VerifyTotp),
    ("register_webauthn", OperationType::RegisterWebauthn),
    ("verify_webauthn", OperationType::VerifyWebauthn),
    (
      "remove_two_factor_factor",
      OperationType::RemoveTwoFactorFactor,
    ),
    (
      "generate_recovery_keys",
      OperationType::GenerateRecoveryKeys,
    ),
    ("list_notifications", OperationType::ListNotifications),
    (
      "update_notification_settings",
      OperationType::UpdateNotificationSettings,
    ),
    (
      "mark_notifications_read",
      OperationType::MarkNotificationsRead,
    ),
  ];
  assert_eq!(ops.len(), 58);
  for (wire, variant) in ops {
    assert_eq!(OperationType::from_str(wire).unwrap(), variant);
    assert_eq!(
      OperationType::try_from(Utf8Bytes::from_static(wire)).unwrap(),
      variant
    );
    assert_eq!(variant.as_str(), wire);
    assert_eq!(variant.to_string(), wire);
  }
  assert!(OperationType::from_str("unknown_op").is_err());
}

#[test]
fn error_codes_and_packvec_native_layout() {
  assert_eq!(BusinessErrorCode::OPEN_ORDER_LIMIT_REACHED.get(), 10);
  assert_eq!(BusinessErrorCode::INVALID_BUILDER_CODE.get(), 50);
  assert_eq!(
    BusinessErrorCode::BUILDER_CODE_NOT_SUPPORTED_FOR_SPOT.get(),
    108
  );
  assert!(!BusinessErrorCode::INVALID_BUILDER_CODE.is_ambiguous());
  for code in 114..=118 {
    assert!(BusinessErrorCode::new(code).is_ambiguous());
  }
  assert!(!BusinessErrorCode::ORACLE_NOT_AVAILABLE.is_ambiguous());

  assert!(WsErrorCode::SUCCESS.is_success());
  assert!(WsErrorCode::RATE_LIMIT_EXCEEDED.is_rate_limit());
  assert!(WsErrorCode::INVALID_SIGNATURE.is_auth_error());
  assert!(WsErrorCode::INVALID_SIGNER.is_auth_error());
  assert!(WsErrorCode::UNAUTHORIZED_REQUEST.is_auth_error());
  assert!(!WsErrorCode::ENGINE_ERROR.is_auth_error());

  assert_eq!(size_of::<ThinVec<u64>>(), size_of::<usize>());
  assert_eq!(size_of::<Option<ThinVec<u64>>>(), size_of::<usize>());
  let empty: ThinVec<u64> = ThinVec::empty();
  assert!(empty.is_empty());
  assert_eq!(empty.len(), 0);

  let text = Utf8Bytes::from_static("BTC");
  assert_eq!(text.as_str(), "BTC");
  assert_eq!(Utf8Bytes::copy_from_str("ETH"), "ETH");
  assert_eq!(Utf8Bytes::try_copy_from_str("SOL").unwrap(), "SOL");
  assert!(Utf8Bytes::new().is_empty());
}

#[cfg(feature = "serde")]
mod serde_core_tests {
  use super::*;
  use crate::Empty;

  #[test]
  fn decimal_rejects_json_numbers_and_preserves_trailing_zeros() {
    let val: Decimal = serde_json::from_str(r#""100000.0000""#).unwrap();
    assert_eq!(serde_json::to_string(&val).unwrap(), r#""100000.0000""#);
    assert!(serde_json::from_str::<Decimal>("100000.0").is_err());

    let from_val: Decimal = serde_json::from_value(serde_json::json!("0.0000125")).unwrap();
    assert_eq!(from_val, Decimal::from_str_exact("0.0000125").unwrap());
  }

  #[test]
  fn empty_accepts_null_and_empty_object_and_enforces_strict_serde() {
    assert_eq!(serde_json::from_str::<Empty>("null").unwrap(), Empty);
    assert_eq!(serde_json::from_str::<Empty>("{}").unwrap(), Empty);
    assert_eq!(serde_json::to_string(&Empty).unwrap(), "{}");

    let extra = serde_json::from_str::<Empty>(r#"{"unexpected":true}"#);
    #[cfg(feature = "strict-serde")]
    assert!(extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(extra.unwrap(), Empty);
  }

  #[test]
  fn utf8_bytes_serde_round_trip() {
    let text: Utf8Bytes = serde_json::from_str(r#""BTC""#).unwrap();
    assert_eq!(text.as_str(), "BTC");
    assert_eq!(serde_json::to_string(&text).unwrap(), r#""BTC""#);
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod heap_tests {
  use super::*;
  use crate::{
    ApiError, ApiResponse, BalanceEventType, BuilderCode, ClientOrderId, Cursor,
    DepositInstructionParams, EnvelopeError, ErrorId, LiquidationType, OrderEvent, OrderStatus,
    OrderType, PrivacyMode, SolanaPubkey, SolanaSignature, StrategyStatus, StrategyType, Symbol,
    TriggerPriceType, TwapStatus, WsRequestId,
    rest::trading::{BuilderOrderParams, CreateLimitOrder},
    ws::{WsAccountSubscription, WsCreateOrderParams, WsSubscribeSource, WsSymbolSubscription},
  };

  const MAIN_ACCOUNT: &str = "CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh";
  const AGENT_WALLET: &str = "9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu";
  const ZERO_SIG: &str = "1111111111111111111111111111111111111111111111111111111111111111";

  #[test]
  fn solana_ids_builder_params_and_deposit_model() {
    let pk = SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap();
    assert_eq!(pk.as_str(), MAIN_ACCOUNT);
    assert_eq!(pk.to_bytes().len(), 32);
    assert_eq!(
      SolanaPubkey::try_from_static(PROGRAM_ID).unwrap().as_str(),
      PROGRAM_ID
    );
    assert!(SolanaPubkey::try_new("not-valid-base58").is_err());

    let sig = SolanaSignature::try_new(ZERO_SIG).unwrap();
    assert!(sig.is_valid());
    assert_eq!(sig.to_bytes().unwrap(), [0u8; 64]);

    let sym = Symbol::from_static("BTC");
    assert_eq!(sym, "BTC");
    assert_ne!(sym, "btc");

    let cloid = ClientOrderId::try_new_uuid("12345678-1234-1234-1234-123456789abc").unwrap();
    assert!(cloid.is_valid_uuid());
    assert!(ClientOrderId::try_new_uuid("bad-uuid").is_err());

    let req_id = WsRequestId::try_new_uuid("660065de-8f32-46ad-ba1e-83c93d3e3966").unwrap();
    assert!(req_id.is_valid_uuid());

    let cur = Cursor::from_static("1111Hyd74");
    assert_eq!(cur, "1111Hyd74");

    let deposit = DepositInstructionParams::new(
      SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
      SolanaPubkey::try_new(AGENT_WALLET).unwrap(),
      MIN_DEPOSIT_USDC_BASE_UNITS,
    );
    assert!(deposit.meets_minimum());
    assert_eq!(deposit.amount_usdc().unwrap().to_string(), "10.000000");

    let small_deposit = DepositInstructionParams::new(
      SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
      SolanaPubkey::try_new(AGENT_WALLET).unwrap(),
      MIN_DEPOSIT_USDC_BASE_UNITS - 1,
    );
    assert!(!small_deposit.meets_minimum());

    let cap = Decimal::from_str_exact("0.001").unwrap();
    let builder = BuilderOrderParams::try_with_fee_rate(
      BuilderCode::from_static("MYCODE"),
      Decimal::from_str_exact("0.0005").unwrap(),
      cap,
    )
    .unwrap();
    assert_eq!(builder.builder_code().as_str(), "MYCODE");
    assert_eq!(builder.fee_rate().unwrap().to_string(), "0.0005");
    assert!(
      BuilderOrderParams::try_with_fee_rate(
        BuilderCode::from_static("MYCODE"),
        Decimal::from_str_exact("0.002").unwrap(),
        cap,
      )
      .is_err()
    );
    assert!(
      BuilderOrderParams::try_with_fee_rate(
        BuilderCode::from_static("MYCODE"),
        -Decimal::ONE,
        cap,
      )
      .is_err()
    );
  }

  #[test]
  fn open_enums_and_view_builders() {
    assert_eq!(
      ErrorId::from("signature_expired"),
      ErrorId::SignatureExpired
    );
    let custom_err = ErrorId::from("future_error_id");
    assert!(custom_err.is_other());
    assert_eq!(custom_err.as_str(), "future_error_id");

    assert!(OrderStatus::from("partially_filled").is_partially_filled());
    assert!(OrderType::from("stop_limit").is_stop_limit());
    assert!(OrderEvent::from("fulfill_limit").is_fulfill_limit());
    assert!(TriggerPriceType::from("mark_price").is_mark_price());
    assert!(StrategyType::from("trailing_stop").is_trailing_stop());
    assert!(StrategyStatus::from("triggered").is_triggered());
    assert!(TwapStatus::from("completed").is_completed());
    assert!(PrivacyMode::from("none").is_none());
    assert!(BalanceEventType::from("builder_fee").is_builder_fee());
    assert!(LiquidationType::from("spot_deleverage").is_spot_deleverage());

    let limit = CreateLimitOrder::new(
      Symbol::from_static("BTC"),
      Decimal::from(100_000_u32),
      Decimal::from_str_exact("0.1").unwrap(),
      OrderSide::Bid,
      TimeInForce::Gtc,
    )
    .with_reduce_only(false)
    .with_builder_code(BuilderCode::from_static("MYCODE"));
    assert_eq!(limit.symbol().as_str(), "BTC");
    assert_eq!(limit.builder_code().unwrap().as_str(), "MYCODE");

    let ws_create = WsCreateOrderParams::new(
      SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
      SolanaSignature::try_new(ZERO_SIG).unwrap(),
      TimestampMs::new(1_749_223_025_396),
      Symbol::from_static("BTC"),
      Decimal::from_str_exact("100000.00").unwrap(),
      Decimal::from_str_exact("0.001").unwrap(),
      OrderSide::Bid,
      TimeInForce::Gtc,
    )
    .with_expiry_window(5_000);
    assert_eq!(ws_create.expiry_window(), Some(5_000));

    let public_src = WsSubscribeSource::Bbo(WsSymbolSubscription::new(Symbol::from_static("BTC")));
    assert!(!public_src.is_private());
    let private_src = WsSubscribeSource::AccountInfo(WsAccountSubscription::new(
      SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
    ));
    assert!(private_src.is_private());

    let api_err = ApiError::new("expired")
      .with_code(400)
      .with_error_id(ErrorId::SignatureExpired);
    let msg: &str = api_err.message();
    assert_eq!(msg, "expired");
    assert_eq!(
      api_err.business_error_code(),
      Some(BusinessErrorCode::new(400))
    );

    let env_ok = ApiResponse::ok(42_u64);
    assert!(env_ok.is_ok());
    assert_eq!(env_ok.into_data().unwrap(), 42);

    let env_err: ApiResponse<u64> = ApiResponse::err(
      Some(50),
      "invalid builder",
      Some(ErrorId::InvalidBuilderCode),
      None,
    );
    assert!(env_err.is_err());
    assert_eq!(
      env_err.business_error_code(),
      Some(BusinessErrorCode::INVALID_BUILDER_CODE)
    );
    let err = env_err.into_data().unwrap_err();
    assert!(matches!(err, EnvelopeError::Api(_)));
    assert_eq!(err.unwrap_api().message(), "invalid builder");
    assert!(size_of::<EnvelopeError>() <= 2 * size_of::<usize>());
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_wire_tests {
  use std::boxed::Box;

  use serde::Deserialize;

  use super::*;
  use crate::{
    ApiResponse, BuilderCode, ClientOrderId, ErrorId, FieldLocSegment, OrderStatus, OrderType,
    SolanaPubkey, SolanaSignature, Symbol,
    rest::{
      account::{
        AccountInfo, AccountSettings, BuilderApproval, CreateSubaccountRequest, Position,
        TwoFactorStatusResponse,
      },
      market::{
        BridgeInfo, Candle, FeeLevel, FundingHistoryItem, LoanPoolState, MarkCandle, MarketInfo,
        MarketPrice, OrderBook, PublicTrade, SpotAsset,
      },
      trading::{
        AccountTrade, BatchAction, BatchOrderRequest, CancelOrder, CreateLimitOrder,
        CreateOrderStrategy, CreatePrintOrder, OpenOrder, OrderHistoryItem, OrderStrategy,
        OrderStrategyParams, SignedEnvelope, SigningDocument, TwapRecordsPage,
      },
      vault::{CreateLakeRequest, LakeBlacklistRequest, LakeInfo},
    },
    ws::{WsEnvelope, WsMessage, WsRequest, WsSubscribeSource},
  };

  const MAIN_ACCOUNT: &str = "CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh";
  const AGENT_WALLET: &str = "9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu";
  const ZERO_SIG: &str = "1111111111111111111111111111111111111111111111111111111111111111";

  #[derive(Debug, PartialEq, Eq, Deserialize)]
  struct NonDefaultPayload {
    value: u64,
  }

  #[test]
  fn generic_envelopes_do_not_require_t_default() {
    let ok_json = r#"{"success":true,"data":{"value":7},"error":null,"code":null}"#;
    let parsed: ApiResponse<NonDefaultPayload> = serde_json::from_str(ok_json).unwrap();
    assert_eq!(parsed.into_data().unwrap(), NonDefaultPayload { value: 7 });

    let err_json = r#"{"success":false,"error":"nope","code":400}"#;
    let parsed_err: ApiResponse<NonDefaultPayload> = serde_json::from_str(err_json).unwrap();
    assert!(parsed_err.is_err());

    let ws_pong_json = r#"{"channel":"pong"}"#;
    let ws_env: WsEnvelope<NonDefaultPayload> = serde_json::from_str(ws_pong_json).unwrap();
    assert_eq!(ws_env.channel(), "pong");
    assert_eq!(ws_env.data(), None);

    let ws_data_json = r#"{"channel":"custom","data":{"value":9}}"#;
    let ws_env2: WsEnvelope<NonDefaultPayload> = serde_json::from_str(ws_data_json).unwrap();
    assert_eq!(ws_env2.data(), Some(&NonDefaultPayload { value: 9 }));
  }

  #[test]
  fn canonical_signing_document_regression_vector() {
    let canonical = r#"{"data":{"amount":"0.1","client_order_id":"12345678-1234-1234-1234-123456789abc","price":"100000","reduce_only":false,"side":"bid","symbol":"BTC","tif":"GTC"},"expiry_window":5000,"timestamp":1748970123456,"type":"create_order"}"#;
    let doc: SigningDocument<CreateLimitOrder> = serde_json::from_str(canonical).unwrap();
    assert_eq!(doc.operation_type(), OperationType::CreateOrder);
    assert_eq!(doc.expiry_window(), 5_000);
    assert_eq!(doc.timestamp(), TimestampMs::new(1_748_970_123_456));
    assert_eq!(doc.data().symbol().as_str(), "BTC");
    assert_eq!(doc.data().price().to_string(), "100000");
    assert_eq!(doc.data().amount().to_string(), "0.1");
    assert_eq!(doc.data().side(), OrderSide::Bid);
    assert_eq!(doc.data().tif(), TimeInForce::Gtc);
    assert!(!doc.data().reduce_only());
    assert_eq!(
      doc.data().client_order_id().unwrap().as_str(),
      "12345678-1234-1234-1234-123456789abc"
    );

    let via_val: SigningDocument<CreateLimitOrder> =
      serde_json::from_value(serde_json::from_str(canonical).unwrap()).unwrap();
    assert_eq!(via_val, doc);
  }

  #[test]
  fn rest_public_market_data_fixtures_round_trip() {
    let info_json = r#"{
      "success": true,
      "data": [
        {
          "symbol": "ETH",
          "tick_size": "0.1",
          "min_tick": "0",
          "max_tick": "1000000",
          "lot_size": "0.0001",
          "max_leverage": 50,
          "isolated_only": false,
          "min_order_size": "10",
          "max_order_size": "5000000",
          "funding_rate": "0.0000125",
          "next_funding_rate": "0.0000125",
          "created_at": 1748881333944,
          "instrument_type": "perpetual",
          "base_asset": "ETH",
          "execution_modes": ["orderbook", "rfq"]
        }
      ],
      "error": null,
      "code": null
    }"#;
    let info: ApiResponse<ThinVec<MarketInfo>> = serde_json::from_str(info_json).unwrap();
    let markets = info.into_data().unwrap();
    assert_eq!(markets.len(), 1);
    assert_eq!(markets[0].symbol().as_str(), "ETH");
    assert!(markets[0].supports_rfq());
    assert!(!markets[0].is_spot());

    let prices_json = r#"{
      "success": true,
      "data": [
        {
          "symbol": "BTC",
          "mark": "87185.5",
          "mid": "87185.5",
          "oracle": "87180.12",
          "funding": "0.0000125",
          "next_funding": "0.0000150",
          "open_interest": "1234567.89",
          "volume_24h": "98765432.10",
          "yesterday_price": "86000",
          "timestamp": 1764133203991
        }
      ],
      "error": null,
      "code": null
    }"#;
    let prices: ApiResponse<ThinVec<MarketPrice>> = serde_json::from_str(prices_json).unwrap();
    assert_eq!(prices.data().unwrap()[0].symbol().as_str(), "BTC");

    let book_json = r#"{
      "success": true,
      "data": {
        "s": "BTC",
        "l": [
          [{"p": "87185", "a": "1.234", "n": 3}],
          [{"p": "87186", "a": "0.567", "n": 2}]
        ],
        "t": 1764133203991,
        "li": 18450249002
      },
      "error": null,
      "code": null
    }"#;
    let book: ApiResponse<OrderBook> = serde_json::from_str(book_json).unwrap();
    let book_data = book.into_data().unwrap();
    assert_eq!(book_data.bids().len(), 1);
    assert_eq!(book_data.asks().len(), 1);
    assert_eq!(book_data.bids()[0].price().to_string(), "87185");
    assert_eq!(book_data.asks()[0].order_count(), 2);

    let trades_json = r#"{
      "success": true,
      "data": [
        {
          "event_type": "fulfill_taker",
          "price": "87186",
          "amount": "0.25",
          "side": "open_long",
          "cause": "normal",
          "created_at": 1764133203991
        }
      ],
      "error": null,
      "code": null,
      "last_order_id": 1557431179
    }"#;
    let trades: ApiResponse<ThinVec<PublicTrade>> = serde_json::from_str(trades_json).unwrap();
    assert_eq!(trades.last_order_id(), Some(LastId::new(1_557_431_179)));
    assert_eq!(trades.data().unwrap()[0].side(), TradeSide::OpenLong);

    let kline_json = r#"{
      "success": true,
      "data": [
        {
          "t": 1748954160000,
          "T": 1748954220000,
          "s": "BTC",
          "i": "1m",
          "o": "105376",
          "c": "105376",
          "h": "105376",
          "l": "105376",
          "v": "0.00022",
          "n": 2
        }
      ],
      "error": null,
      "code": null
    }"#;
    let candles: ApiResponse<ThinVec<Candle>> = serde_json::from_str(kline_json).unwrap();
    assert_eq!(candles.data().unwrap()[0].interval(), CandleInterval::M1);

    let mark_kline_json = r#"{"t":1748954160000,"T":1748954220000,"s":"BTC","i":"1m","o":"105370","c":"105375","h":"105380","l":"105365"}"#;
    let mark_candle: MarkCandle = serde_json::from_str(mark_kline_json).unwrap();
    assert_eq!(mark_candle.volume(), None);

    let funding_json = r#"{
      "success": true,
      "data": [
        {
          "oracle_price": "117170.410304",
          "bid_impact_price": "117126",
          "ask_impact_price": "117142",
          "funding_rate": "0.0000125",
          "next_funding_rate": "0.0000125",
          "created_at": 1753806934249
        }
      ],
      "next_cursor": "11114Lz77",
      "has_more": true
    }"#;
    let funding: ApiResponse<ThinVec<FundingHistoryItem>> =
      serde_json::from_str(funding_json).unwrap();
    assert_eq!(funding.next_cursor().unwrap().as_str(), "11114Lz77");
    assert_eq!(funding.has_more(), Some(true));

    let fee_json = r#"{"tier":1,"name":"Tier 1","min_volume_30d":"0","maker_fee":"0.00015","taker_fee":"0.00040"}"#;
    let fee: FeeLevel = serde_json::from_str(fee_json).unwrap();
    assert_eq!(fee.name(), Some("Tier 1"));

    let pool_json = r#"{"asset":"USDC","total_supplied":"10000000","total_borrowed":"4500000","utilization_rate":"0.45","borrow_rate":"0.08","lend_rate":"0.036","updated_at":1753806934249}"#;
    let pool: LoanPoolState = serde_json::from_str(pool_json).unwrap();
    assert_eq!(pool.utilization_rate().to_string(), "0.45");

    let spot_json = r#"{"symbol":"SOL","mint":"EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v","decimals":9,"collateral_eligible":true,"haircut":"0.15","ltv":"0.85","max_collateral_limit":"500000"}"#;
    let spot: SpotAsset = serde_json::from_str(spot_json).unwrap();
    assert!(spot.collateral_eligible());

    let bridge_json = r#"{"symbol":"USDC","program_id":"PCFA5iYgmqK6MqPhWNKg7Yv7auX7VZ4Cx7T1eJyrAMH","vault":"72R843XwZxqWhsJceARQQTTbYtWy6Zw9et2YV4FpRHTa","mint":"EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v","min_deposit":"10","withdraw_fee":"1","min_withdraw":"10","daily_withdraw_limit":"1000000"}"#;
    let bridge: BridgeInfo = serde_json::from_str(bridge_json).unwrap();
    assert_eq!(bridge.program_id().unwrap().as_str(), PROGRAM_ID);
  }

  #[test]
  fn rest_error_envelopes_validation_details_and_accounts() {
    let err400_json = r#"{
      "success": false,
      "data": null,
      "error": "Validation failed",
      "code": 400,
      "error_id": "input_too_long",
      "details": {
        "type": "invalid_fields",
        "fields": [
          {"loc": ["body", "symbol"], "error_id": "input_too_long", "message": "too long"},
          {"loc": ["body", "actions", 0, "price"], "error_id": "invalid_fields", "message": "bad tick"}
        ]
      }
    }"#;
    let err400: ApiResponse<OrderBook> = serde_json::from_str(err400_json).unwrap();
    assert!(err400.is_err());
    assert_eq!(err400.error_id(), Some(&ErrorId::InputTooLong));
    let details = err400.details().unwrap();
    assert_eq!(details.detail_type(), "invalid_fields");
    assert_eq!(details.fields().len(), 2);
    assert_eq!(details.fields()[1].loc()[2], FieldLocSegment::Index(0));

    let err422_json = r#"{
      "success": false,
      "data": null,
      "error": "Builder code not approved",
      "code": 50,
      "error_id": "invalid_builder_code"
    }"#;
    let err422: ApiResponse<OrderBook> = serde_json::from_str(err422_json).unwrap();
    assert_eq!(
      err422.business_error_code(),
      Some(BusinessErrorCode::INVALID_BUILDER_CODE)
    );

    let orders_json = r#"{
      "success": true,
      "data": [
        {
          "order_id": 315979358,
          "client_order_id": "add9a4b5-c7f7-4124-b57f-86982d86d479",
          "symbol": "ASTER",
          "side": "ask",
          "price": "1.836",
          "initial_amount": "85.33",
          "filled_amount": "0",
          "cancelled_amount": "0",
          "stop_price": null,
          "order_type": "limit",
          "stop_parent_order_id": null,
          "reduce_only": false,
          "created_at": 1759224706737,
          "updated_at": 1759224706737,
          "li": 1557370337
        }
      ],
      "error": null,
      "code": null,
      "last_order_id": 1557370337
    }"#;
    let open_orders: ApiResponse<ThinVec<OpenOrder>> = serde_json::from_str(orders_json).unwrap();
    assert_eq!(
      open_orders.data().unwrap()[0].order_type(),
      &OrderType::Limit
    );

    let hist_json = r#"{
      "success": true,
      "data": [
        {
          "order_id": 315992721,
          "client_order_id": "ade",
          "symbol": "XPL",
          "side": "ask",
          "initial_price": "1.0865",
          "average_filled_price": "0",
          "amount": "984",
          "filled_amount": "0",
          "order_status": "open",
          "order_type": "limit",
          "stop_price": null,
          "stop_parent_order_id": null,
          "reduce_only": false,
          "reason": null,
          "created_at": 1759224893638,
          "updated_at": 1759224893638
        }
      ],
      "next_cursor": "1111Hyd74",
      "has_more": true
    }"#;
    let hist: ApiResponse<ThinVec<OrderHistoryItem>> = serde_json::from_str(hist_json).unwrap();
    assert_eq!(hist.data().unwrap()[0].order_status(), &OrderStatus::Open);

    let fills_json = r#"{
      "success": true,
      "data": [
        {
          "history_id": 19329801,
          "order_id": 315293920,
          "client_order_id": "add9a4b5-c7f7-4124-b57f-86982d86d479",
          "symbol": "LDO",
          "amount": "0.1",
          "price": "1.1904",
          "entry_price": "1.176247",
          "fee": "0",
          "pnl": "-0.001415",
          "event_type": "fulfill_maker",
          "side": "close_short",
          "created_at": 1759215599188,
          "cause": "normal"
        }
      ]
    }"#;
    let fills: ApiResponse<ThinVec<AccountTrade>> = serde_json::from_str(fills_json).unwrap();
    assert_eq!(
      fills.data().unwrap()[0].event_type(),
      TradeEventType::FulfillMaker
    );

    let pos_json = r#"{
      "success": true,
      "data": [
        {
          "symbol": "AAVE",
          "side": "ask",
          "amount": "223.72",
          "entry_price": "279.283134",
          "margin": "0",
          "funding": "13.159593",
          "isolated": false,
          "liquidation_price": null,
          "created_at": 1754928414996,
          "updated_at": 1759223365538
        }
      ],
      "error": null,
      "code": null,
      "last_order_id": 1557431179
    }"#;
    let positions: ApiResponse<ThinVec<Position>> = serde_json::from_str(pos_json).unwrap();
    assert_eq!(positions.data().unwrap()[0].side(), OrderSide::Ask);

    let acct_json = r#"{"balance":"10000.50","fee_level":1,"account_equity":"10250.75","available_to_spend":"8000.00","available_to_withdraw":"7500.00","pending_balance":"0","total_margin_used":"2250.75","cross_mmr":"500.00","positions_count":2,"orders_count":4,"stop_orders_count":1,"updated_at":1759223365538}"#;
    let acct: AccountInfo = serde_json::from_str(acct_json).unwrap();
    assert_eq!(acct.positions_count(), 2);

    let settings_json = r#"{"auto_lend_disabled":null,"privacy_mode":"none","margin_settings":[{"symbol":"WLFI","isolated":false,"leverage":5,"created_at":1758085929703,"updated_at":1758086074002}],"spot_settings":[{"symbol":"SOL","unified_margin_excluded":false}]}"#;
    let settings: AccountSettings = serde_json::from_str(settings_json).unwrap();
    assert_eq!(settings.margin_settings().len(), 1);
    assert_eq!(settings.spot_settings().len(), 1);

    let approval_json = r#"{"builder_code":"MYCODE","description":"Partner UI","max_fee_rate":"0.001","updated_at":1759223365538}"#;
    let approval: BuilderApproval = serde_json::from_str(approval_json).unwrap();
    assert_eq!(approval.builder_code().as_str(), "MYCODE");

    let twap_page_json = r#"{
      "records": [
        {
          "identity": {"kind": "order", "order_id": 13753364},
          "symbol": "BTC",
          "side": "bid",
          "initial_amount": "0.121000000000000000",
          "filled_amount": "0.121000000000000000",
          "average_fill_price": "87398.2",
          "reduce_only": false,
          "duration_seconds": 3630,
          "randomize": false,
          "slippage_percent": "0.500000000000",
          "price_limit": null,
          "number_of_clips": 121,
          "placed_clip_count": 121,
          "status": "completed",
          "terminal_reason": null,
          "created_at_ms": 1716200000000,
          "updated_at_ms": 1716203600000,
          "capabilities": []
        }
      ]
    }"#;
    let twaps: TwapRecordsPage = serde_json::from_str(twap_page_json).unwrap();
    assert_eq!(twaps.records().len(), 1);
    assert_eq!(twaps.records()[0].identity().unwrap().kind(), "order");

    let strat_req = CreateOrderStrategy::new(
      crate::StrategyType::Conditional,
      OrderStrategyParams::new()
        .with_trigger_symbol(Symbol::from_static("BTC"))
        .with_trigger_price_type(crate::TriggerPriceType::Mark)
        .with_trigger_direction(TriggerDirection::Above)
        .with_trigger_price(Decimal::from(68_000_u32)),
    )
    .with_builder_code(BuilderCode::from_static("MYCODE"))
    .with_fee_rate(Decimal::from_str_exact("0.0002").unwrap());
    let strat_rt: CreateOrderStrategy =
      serde_json::from_str(&serde_json::to_string(&strat_req).unwrap()).unwrap();
    assert_eq!(strat_rt, strat_req);

    let strat_json = r#"{"strategy_id":42,"strategy_type":"conditional","status":"active","params":{"trigger_symbol":"BTC","trigger_price_type":"mark","trigger_direction":"above","trigger_price":"68000"},"created_at":1716200000000,"updated_at":1716200001000}"#;
    let strat: OrderStrategy = serde_json::from_str(strat_json).unwrap();
    assert_eq!(strat.strategy_id(), StrategyId::new(42));

    let print_req = CreatePrintOrder::new(
      Symbol::from_static("BTC"),
      OrderSide::Bid,
      Decimal::from(1_000_u32),
      Decimal::from(90_000_u32),
      5,
      86_400,
    )
    .with_auto_rollover(true)
    .with_builder_code(BuilderCode::from_static("MYCODE"));
    let print_rt: CreatePrintOrder =
      serde_json::from_str(&serde_json::to_string(&print_req).unwrap()).unwrap();
    assert_eq!(print_rt, print_req);

    let batch_create = BatchAction::CreateLimit(Box::new(
      SignedEnvelope::new(
        SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
        SolanaSignature::try_new(ZERO_SIG).unwrap(),
        TimestampMs::new(1_749_223_025_396),
        CreateLimitOrder::new(
          Symbol::from_static("BTC"),
          Decimal::from(90_000_u32),
          Decimal::from_str_exact("0.5").unwrap(),
          OrderSide::Bid,
          TimeInForce::Gtc,
        ),
      )
      .with_agent_wallet(SolanaPubkey::try_new(AGENT_WALLET).unwrap()),
    ));
    let batch_cancel = BatchAction::Cancel(Box::new(SignedEnvelope::new(
      SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
      SolanaSignature::try_new(ZERO_SIG).unwrap(),
      TimestampMs::new(1_749_223_025_397),
      CancelOrder::new(Symbol::from_static("BTC")).with_order_id(OrderId::new(123_456)),
    )));
    #[cfg(target_has_atomic = "ptr")]
    {
      let batch = BatchOrderRequest::new(ThinVec::from([batch_create, batch_cancel]));
      let batch_json = serde_json::to_string(&batch).unwrap();
      let batch_rt: BatchOrderRequest = serde_json::from_str(&batch_json).unwrap();
      assert_eq!(batch_rt, batch);
      assert_eq!(
        batch_rt.actions()[0].operation_type(),
        OperationType::CreateOrder
      );
      assert_eq!(
        batch_rt.actions()[1].operation_type(),
        OperationType::CancelOrder
      );
    }
    #[cfg(not(target_has_atomic = "ptr"))]
    {
      let create_rt: BatchAction =
        serde_json::from_str(&serde_json::to_string(&batch_create).unwrap()).unwrap();
      assert_eq!(create_rt, batch_create);
      assert_eq!(create_rt.operation_type(), OperationType::CreateOrder);
      let cancel_rt: BatchAction =
        serde_json::from_str(&serde_json::to_string(&batch_cancel).unwrap()).unwrap();
      assert_eq!(cancel_rt, batch_cancel);
      assert_eq!(cancel_rt.operation_type(), OperationType::CancelOrder);
      let empty_batch = BatchOrderRequest::new(ThinVec::empty());
      let empty_batch_rt: BatchOrderRequest =
        serde_json::from_str(&serde_json::to_string(&empty_batch).unwrap()).unwrap();
      assert_eq!(empty_batch_rt, empty_batch);
    }

    let subacct = CreateSubaccountRequest::new(
      SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap(),
      SolanaPubkey::try_new(AGENT_WALLET).unwrap(),
      SolanaSignature::try_new(ZERO_SIG).unwrap(),
      SolanaSignature::try_new(ZERO_SIG).unwrap(),
      TimestampMs::new(1_749_223_025_397),
    );
    let subacct_rt: CreateSubaccountRequest =
      serde_json::from_str(&serde_json::to_string(&subacct).unwrap()).unwrap();
    assert_eq!(subacct_rt, subacct);

    let lake_json = r#"{"lake":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","name":"Alpha Lake","description":"MM Vault","manager":"9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu","equity":"250000.00","deposit_cap":"1000000","whitelisted_only":true,"created_at":1749223025397}"#;
    let lake: LakeInfo = serde_json::from_str(lake_json).unwrap();
    assert_eq!(lake.name(), "Alpha Lake");
    let create_lake = CreateLakeRequest::new("Alpha Lake");
    assert_eq!(create_lake.name(), "Alpha Lake");
    let bl = LakeBlacklistRequest::new(SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap());
    assert!(bl.symbols().is_empty());

    let tfa: TwoFactorStatusResponse =
      serde_json::from_str(r#"{"enabled":true,"totp_enabled":true,"webauthn_enabled":false,"recovery_keys_remaining":8}"#).unwrap();
    assert!(tfa.enabled());
  }

  #[test]
  fn ws_requests_and_messages_normal_reversed_and_from_value() {
    // Ping / Pong
    let ping: WsRequest = serde_json::from_str(r#"{"method":"ping"}"#).unwrap();
    assert_eq!(ping, WsRequest::Ping);
    assert_eq!(
      serde_json::to_string(&ping).unwrap(),
      r#"{"method":"ping"}"#
    );

    let pong: WsMessage = serde_json::from_str(r#"{"channel":"pong"}"#).unwrap();
    assert_eq!(pong, WsMessage::Pong);
    assert_eq!(
      serde_json::to_string(&pong).unwrap(),
      r#"{"channel":"pong"}"#
    );

    // Out-of-order WS subscribe request (params before method, AND agg_level before source!)
    let rev_sub =
      r#"{"params":{"agg_level":10,"symbol":"BTC","source":"book"},"method":"subscribe"}"#;
    let sub: WsRequest = serde_json::from_str(rev_sub).unwrap();
    let sub_from_val: WsRequest =
      serde_json::from_value(serde_json::from_str(rev_sub).unwrap()).unwrap();
    assert_eq!(sub, sub_from_val);
    let src = sub.unwrap_subscribe();
    assert_eq!(src.source_name(), "book");
    assert_eq!(src.unwrap_book().agg_level(), Some(10));

    // All-symbols prices subscription
    let prices_sub: WsSubscribeSource = serde_json::from_str(r#"{"source":"prices"}"#).unwrap();
    assert_eq!(prices_sub, WsSubscribeSource::Prices);

    // Out-of-order WS trading RPC request (params before id!)
    let ws_rpc_rev = r#"{
      "params": {
        "create_order": {
          "account": "CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh",
          "signature": "1111111111111111111111111111111111111111111111111111111111111111",
          "timestamp": 1749223025396,
          "expiry_window": 5000,
          "symbol": "BTC",
          "price": "100000.00",
          "reduce_only": false,
          "amount": "0.001",
          "side": "bid",
          "tif": "GTC",
          "client_order_id": "79f948fd-7556-4066-a128-083f3ea49322",
          "builder_code": "MYCODE"
        }
      },
      "id": "660065de-8f32-46ad-ba1e-83c93d3e3966"
    }"#;
    let rpc_req: WsRequest = serde_json::from_str(ws_rpc_rev).unwrap();
    let rpc_from_val: WsRequest =
      serde_json::from_value(serde_json::from_str(ws_rpc_rev).unwrap()).unwrap();
    assert_eq!(rpc_req, rpc_from_val);
    assert!(rpc_req.is_action());

    // BBO push: normal order, reversed order (data before channel), and from_value
    let bbo_normal = r#"{
      "channel": "bbo",
      "data": {
        "s": "BTC",
        "i": 1234567890,
        "li": 18450249002,
        "t": 1764133203991,
        "b": "87185",
        "B": "1.234",
        "a": "87186",
        "A": "0.567"
      }
    }"#;
    let bbo_reversed = r#"{
      "data": {
        "A": "0.567",
        "a": "87186",
        "B": "1.234",
        "b": "87185",
        "t": 1764133203991,
        "li": 18450249002,
        "i": 1234567890,
        "s": "BTC"
      },
      "channel": "bbo"
    }"#;
    let m1: WsMessage = serde_json::from_str(bbo_normal).unwrap();
    let m2: WsMessage = serde_json::from_str(bbo_reversed).unwrap();
    let m3: WsMessage = serde_json::from_value(serde_json::from_str(bbo_normal).unwrap()).unwrap();
    assert_eq!(m1, m2);
    assert_eq!(m1, m3);
    let bbo = m1.unwrap_bbo();
    assert_eq!(bbo.last_id(), LastId::new(18_450_249_002));
    assert_eq!(bbo.bid_amount().to_string(), "1.234");
    assert_eq!(bbo.ask_amount().to_string(), "0.567");

    // WS trades, account_leverage, account_info, account_order_updates
    let ws_trades_json = r#"{"channel":"trades","data":[{"h":55,"s":"SOL","a":"10","p":"150.25","d":"open_long","tc":"normal","t":1764133203991,"li":999,"it":0}]}"#;
    let ws_trades: WsMessage = serde_json::from_str(ws_trades_json).unwrap();
    assert_eq!(ws_trades.unwrap_trades().len(), 1);

    let ws_lev_json = r#"{"data":{"u":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","s":"BTC","l":12,"t":1764133203991},"channel":"account_leverage"}"#;
    let ws_lev: WsMessage = serde_json::from_str(ws_lev_json).unwrap();
    assert_eq!(ws_lev.unwrap_account_leverage().leverage(), 12);

    let ws_acct_json = r#"{"channel":"account_info","data":{"ae":"10500","as":"9000","aw":"8500","b":"10000","f":1,"cae":"10200","poe":"300","tae":"10500","sb":[{"s":"SOL","t":"5","a":"4","l":"1"}],"t":1764133203991}}"#;
    let ws_acct: WsMessage = serde_json::from_str(ws_acct_json).unwrap();
    assert_eq!(ws_acct.unwrap_account_info().spot_balances().len(), 1);

    let ws_ord_json = r#"{"channel":"account_order_updates","data":[{"i":123,"I":"79f948fd-7556-4066-a128-083f3ea49322","u":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","s":"BTC","d":"bid","p":"0","ip":"100000","a":"0.1","f":"0","oe":"make","os":"open","ot":"limit","tp":"mark_price","r":false,"ct":1764133203991,"ut":1764133203991,"li":18450249003}]}"#;
    let ws_ord: WsMessage = serde_json::from_str(ws_ord_json).unwrap();
    assert_eq!(
      ws_ord.unwrap_account_order_updates()[0].order_id(),
      OrderId::new(123)
    );

    // WS trading action response (normal + reversed data-first + error reply)
    let ws_action_ok = r#"{
      "data": {"I": "79f948fd-7556-4066-a128-083f3ea49322", "i": 123456789, "s": "BTC"},
      "code": 200,
      "id": "660065de-8f32-46ad-ba1e-83c93d3e3966",
      "t": 1749223026120,
      "type": "create_order",
      "rl": {"r": 9994, "q": 10000, "t": 1000}
    }"#;
    let act_msg: WsMessage = serde_json::from_str(ws_action_ok).unwrap();
    let act_from_val: WsMessage =
      serde_json::from_value(serde_json::from_str(ws_action_ok).unwrap()).unwrap();
    assert_eq!(act_msg, act_from_val);
    let act = act_msg.unwrap_action_response();
    assert!(act.is_ok());
    assert_eq!(
      act.rate_limit().unwrap().remaining(),
      DeciCredits::new(9_994)
    );
    assert_eq!(
      act.data().unwrap().client_order_id().unwrap().as_str(),
      "79f948fd-7556-4066-a128-083f3ea49322"
    );

    let ws_action_err = r#"{"code":401,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1749223026120,"type":"create_order","err":"invalid signature"}"#;
    let err_msg: WsMessage = serde_json::from_str(ws_action_err).unwrap();
    let err_act = err_msg.unwrap_action_response();
    assert!(!err_act.is_ok());
    assert_eq!(err_act.err(), Some("invalid signature"));
  }

  #[test]
  fn strict_serde_and_malformed_wire_rejection() {
    // Unknown open enum variant
    let open_res = serde_json::from_str::<ErrorId>(r#""brand_new_backend_error""#);
    #[cfg(feature = "strict-serde")]
    assert!(open_res.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(open_res.unwrap().as_str(), "brand_new_backend_error");

    // Unknown field inside buffered out-of-order WS message
    let buffered_extra = r#"{"data":{"s":"BTC","i":1,"li":2,"t":3,"b":"1","B":"1","a":"2","A":"2","extra_field":true},"channel":"bbo"}"#;
    let buf_res = serde_json::from_str::<WsMessage>(buffered_extra);
    #[cfg(feature = "strict-serde")]
    assert!(buf_res.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(buf_res.is_ok());

    // Extra misplaced field on `source: "prices"`
    let misplaced = r#"{"source":"prices","symbol":"BTC"}"#;
    let misplaced_res = serde_json::from_str::<WsSubscribeSource>(misplaced);
    #[cfg(feature = "strict-serde")]
    assert!(misplaced_res.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(misplaced_res.unwrap(), WsSubscribeSource::Prices);

    // Extra field on pong data
    let bad_pong = r#"{"channel":"pong","data":{"unexpected":1}}"#;
    let pong_res = serde_json::from_str::<WsMessage>(bad_pong);
    #[cfg(feature = "strict-serde")]
    assert!(pong_res.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(pong_res.unwrap(), WsMessage::Pong);

    // Always-invalid wire cases (duplicate keys, mixed discriminators, invalid Base58 pubkey)
    assert!(serde_json::from_str::<WsRequest>(r#"{"method":"ping","id":"abc"}"#).is_err());
    assert!(serde_json::from_str::<WsMessage>(r#"{"channel":"pong","code":200}"#).is_err());
    assert!(serde_json::from_str::<WsMessage>(r#"{"channel":"bbo","channel":"bbo"}"#).is_err());
    assert!(serde_json::from_str::<SolanaPubkey>(r#""0invalid_pubkey""#).is_err());

    // ClientOrderId accepts non-UUID server history strings transparently.
    let cloid: ClientOrderId = serde_json::from_str(r#""ade""#).unwrap();
    assert_eq!(cloid.as_str(), "ade");
    assert!(!cloid.is_valid_uuid());
  }
}
