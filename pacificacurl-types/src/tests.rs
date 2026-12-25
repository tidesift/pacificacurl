use core::{mem::size_of, str::FromStr, time::Duration};
use std::string::ToString;

use crate::{
  BusinessErrorCode, CandleInterval, DEFAULT_EXPIRY_WINDOW_MS, DeciCredits, Decimal, ExecutionMode,
  HistoryId, InstrumentType, InvalidBuilderFeeError, InvalidSolanaPubkeyError,
  InvalidSolanaSignatureError, InvalidUuidError, LastId, OperationType, OrderId, OrderSide,
  ParseEnumError, ThinVec, TimeInForce, TimestampMs, TradeCause, TradeEventType, TradeSide,
  TriggerDirection, TwapId, Utf8Bytes, WsErrorCode, WsMethod,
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
  assert_eq!(
    TradeCause::from_str("insolvency_liquidation").unwrap(),
    TradeCause::InsolvencyLiquidation
  );
  assert_eq!(
    TradeCause::from_str("game_settlement").unwrap(),
    TradeCause::GameSettlement
  );
  assert_eq!(
    TradeCause::from_str("fulfill_rfq").unwrap(),
    TradeCause::FulfillRfq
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

#[test]
fn decimal_ids_error_codes_and_closed_enums_complete_core() {
  // Decimal parts, FromStr, TryFrom<&str>, integer From, Add, Sub.
  let parts = Decimal::from_parts(12_345, 0, 0, true, 2);
  assert_eq!(parts, Decimal::from_str_exact("-123.45").unwrap());
  assert_eq!(
    Decimal::from_str("42.50").unwrap(),
    Decimal::from_str_exact("42.50").unwrap()
  );
  assert!(Decimal::from_str("nope").is_err());
  assert_eq!(
    Decimal::try_from("42.50").unwrap(),
    Decimal::from_str_exact("42.50").unwrap()
  );
  assert!(Decimal::try_from("nope").is_err());
  assert!(Decimal::from_scaled_i64(1, 29).is_none());
  assert_eq!(Decimal::from(1_u8), Decimal::ONE);
  assert_eq!(Decimal::from(2_u16), Decimal::from(2_u32));
  assert_eq!(Decimal::from(4_u64), Decimal::from(4_u32));
  assert_eq!(Decimal::from(-1_i8), -Decimal::ONE);
  assert_eq!(Decimal::from(-2_i16), Decimal::from(-2_i32));
  assert_eq!(Decimal::from(-4_i64), Decimal::from(-4_i32));
  assert_eq!(Decimal::ONE + Decimal::TEN, Decimal::from(11_u32));
  assert_eq!(Decimal::TEN - Decimal::ONE, Decimal::from(9_u32));

  // Base58 32-byte and 64-byte carry overflow + UUID non-hyphen at exact positions.
  let overflow_32 = "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";
  assert_eq!(overflow_32.len(), 44);
  assert!(!is_valid_solana_pubkey(overflow_32));
  let overflow_64 =
    "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz";
  assert_eq!(overflow_64.len(), 88);
  assert!(!is_valid_solana_signature(overflow_64));
  assert!(!is_valid_uuid_str("12345678x1234-1234-1234-123456789abc"));
  assert!(!is_valid_uuid_str("12345678-1234x1234-1234-123456789abc"));

  // Integer ID newtypes, TimestampMs, DeciCredits From/Display/FromStr.
  assert_eq!(u64::from(OrderId::from(10_u64)), 10);
  assert_eq!(OrderId::new(10).to_string(), "10");
  assert!(OrderId::from_str("bad").is_err());
  assert_eq!(u64::from(LastId::from(11_u64)), 11);
  assert_eq!(LastId::from_str("11").unwrap(), LastId::new(11));
  assert_eq!(u64::from(HistoryId::from(12_u64)), 12);
  assert_eq!(HistoryId::new(12).to_string(), "12");
  assert_eq!(HistoryId::from_str("12").unwrap(), HistoryId::new(12));
  assert_eq!(u64::from(TwapId::from(14_u64)), 14);
  assert_eq!(TwapId::new(14).to_string(), "14");
  assert_eq!(TwapId::from_str("14").unwrap(), TwapId::new(14));

  assert_eq!(i64::from(TimestampMs::from(123_i64)), 123);
  assert_eq!(TimestampMs::new(123).to_string(), "123");
  assert_eq!(TimestampMs::from_str("123").unwrap(), TimestampMs::new(123));
  assert!(TimestampMs::from_str("bad").is_err());

  assert_eq!(u64::from(DeciCredits::from(55_u64)), 55);
  assert_eq!(DeciCredits::from_str("55").unwrap(), DeciCredits::new(55));
  assert!(DeciCredits::from_str("bad").is_err());

  // Error codes & core error types.
  assert_eq!(u16::from(BusinessErrorCode::from(50_u16)), 50);
  assert_eq!(BusinessErrorCode::INVALID_BUILDER_CODE.to_string(), "50");
  assert_eq!(
    BusinessErrorCode::from_str("50").unwrap(),
    BusinessErrorCode::INVALID_BUILDER_CODE
  );
  assert!(BusinessErrorCode::from_str("bad").is_err());

  assert_eq!(WsErrorCode::new(200).get(), 200);
  assert_eq!(u16::from(WsErrorCode::from(429_u16)), 429);
  assert_eq!(WsErrorCode::SUCCESS.to_string(), "200");
  assert_eq!(WsErrorCode::from_str("200").unwrap(), WsErrorCode::SUCCESS);
  assert!(WsErrorCode::from_str("bad").is_err());

  let fee_err = InvalidBuilderFeeError::new(Decimal::ONE, Decimal::ZERO);
  assert_eq!(fee_err.fee_rate(), Decimal::ONE);
  assert_eq!(fee_err.max_fee_rate(), Decimal::ZERO);
  assert!(fee_err.to_string().contains("invalid builder fee rate"));
  let enum_err = ParseEnumError::new("OrderSide");
  assert_eq!(enum_err.expected(), "OrderSide");
  assert!(enum_err.to_string().contains("OrderSide"));
  assert!(!InvalidSolanaPubkeyError::new().to_string().is_empty());
  assert!(!InvalidSolanaSignatureError::new().to_string().is_empty());
  assert!(!InvalidUuidError::new().to_string().is_empty());

  // Closed enum TryFrom<&str>, AsRef<str>, PartialEq, and error branches.
  assert_eq!(OrderSide::from_str("bid").unwrap(), OrderSide::Bid);
  assert_eq!(OrderSide::from_str("ask").unwrap(), OrderSide::Ask);
  assert_eq!(OrderSide::try_from("bid").unwrap(), OrderSide::Bid);
  assert_eq!(
    OrderSide::try_from(Utf8Bytes::from_static("ask")).unwrap(),
    OrderSide::Ask
  );
  assert_eq!(<OrderSide as AsRef<str>>::as_ref(&OrderSide::Bid), "bid");
  assert!(<OrderSide as PartialEq<str>>::eq(&OrderSide::Bid, "bid"));
  assert!(<OrderSide as PartialEq<&str>>::eq(&OrderSide::Bid, &"bid"));
  assert!(<str as PartialEq<OrderSide>>::eq("bid", &OrderSide::Bid));
  assert!(<&str as PartialEq<OrderSide>>::eq(&"bid", &OrderSide::Bid));
  assert!(!<OrderSide as PartialEq<str>>::eq(&OrderSide::Bid, "ask"));

  assert!(InstrumentType::from_str("bad").is_err());
  assert!(ExecutionMode::from_str("bad").is_err());
  assert!(OrderSide::from_str("bad").is_err());
  assert!(TradeSide::from_str("bad").is_err());
  assert!(TradeEventType::from_str("bad").is_err());
  assert!(TradeCause::from_str("bad").is_err());
  assert!(TimeInForce::from_str("bad").is_err());
  assert!(CandleInterval::from_str("bad").is_err());
  assert!(TriggerDirection::from_str("bad").is_err());
  assert!(WsMethod::from_str("bad").is_err());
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

  #[test]
  fn empty_visitor_none_expecting_and_non_string_key() {
    use serde::Deserialize as _;

    struct NoneDeserializer;

    impl<'de> serde::Deserializer<'de> for NoneDeserializer {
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

    assert_eq!(Empty::deserialize(NoneDeserializer).unwrap(), Empty);
    assert!(serde_json::from_str::<Empty>("123").is_err());

    #[cfg(feature = "strict-serde")]
    {
      use serde::de::value::{Error as ValueError, MapDeserializer};
      let map: MapDeserializer<'_, _, ValueError> =
        MapDeserializer::new([(1_u64, 2_u64)].into_iter());
      assert!(Empty::deserialize(map).is_err());
    }
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
mod heap_tests {
  use super::*;
  use crate::{
    ApiError, ApiResponse, BalanceEventType, BuilderCode, ClientOrderId, Cursor,
    DepositInstructionParams, EnvelopeError, ErrorId, LiquidationType, OrderEvent, OrderStatus,
    OrderType, PrivacyMode, SolanaPubkey, SolanaSignature, StrategyId, StrategyStatus,
    StrategyType, Symbol, TriggerPriceType, TwapStatus, WsRequestId,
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

    let strat_id = StrategyId::try_new_uuid("0f8e7c2a-4b1d-4e5f-9a3b-2c1d0e9f8a7b").unwrap();
    assert!(strat_id.is_valid_uuid());
    assert!(StrategyId::is_valid_uuid_str(strat_id.as_str()));
    assert!(StrategyId::try_new_uuid("bad-uuid").is_err());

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

  #[test]
  fn heap_conversions_string_newtypes_open_enums_and_actions_complete() {
    use core::{borrow::Borrow, ops::Deref};
    use std::{boxed::Box, string::String};

    use crate::{
      FieldLocSegment,
      rest::trading::{
        BatchAction, CancelAllOrders, CancelOrder, CancelStopOrder, CreateMarketOrder, EditOrder,
        SignedEnvelope,
      },
      ws::{
        WsBatchOrderParams, WsBookSubscription, WsCancelAllOrdersParams, WsCancelOrderParams,
        WsCandleSubscription, WsCreateMarketOrderParams, WsEditOrderParams, WsEnvelope,
        WsTradingAction,
      },
    };

    // Decimal & closed enum String TryFrom.
    assert_eq!(
      Decimal::try_from(String::from("12.34")).unwrap(),
      Decimal::from_str_exact("12.34").unwrap()
    );
    assert!(Decimal::try_from(String::from("bad")).is_err());
    assert_eq!(
      OrderSide::try_from(String::from("bid")).unwrap(),
      OrderSide::Bid
    );
    assert!(OrderSide::try_from(String::from("bad")).is_err());

    // SolanaPubkey complete trait surface.
    let pk = SolanaPubkey::try_from_utf8(Utf8Bytes::from_static(MAIN_ACCOUNT)).unwrap();
    assert!(SolanaPubkey::try_from_utf8(Utf8Bytes::from_static("bad")).is_err());
    assert!(SolanaPubkey::try_from_static("bad").is_err());
    assert!(SolanaPubkey::is_valid_str(MAIN_ACCOUNT));
    assert!(!SolanaPubkey::is_valid_str("bad"));
    assert_eq!(Deref::deref(&pk), MAIN_ACCOUNT);
    assert_eq!(<SolanaPubkey as AsRef<str>>::as_ref(&pk), MAIN_ACCOUNT);
    assert_eq!(<SolanaPubkey as Borrow<str>>::borrow(&pk), MAIN_ACCOUNT);
    assert_eq!(pk.to_string(), MAIN_ACCOUNT);
    assert_eq!(
      SolanaPubkey::try_from(MAIN_ACCOUNT).unwrap().into_inner(),
      Utf8Bytes::from_static(MAIN_ACCOUNT)
    );
    assert_eq!(
      Utf8Bytes::from(SolanaPubkey::try_from(Utf8Bytes::from_static(MAIN_ACCOUNT)).unwrap()),
      MAIN_ACCOUNT
    );
    assert_eq!(
      SolanaPubkey::try_from(String::from(MAIN_ACCOUNT)).unwrap(),
      pk
    );
    assert!(SolanaPubkey::try_from(String::from("bad")).is_err());
    assert_eq!(SolanaPubkey::from_str(MAIN_ACCOUNT).unwrap(), pk);
    assert!(<SolanaPubkey as PartialEq<str>>::eq(&pk, MAIN_ACCOUNT));
    assert!(<SolanaPubkey as PartialEq<&str>>::eq(&pk, &MAIN_ACCOUNT));
    assert!(<str as PartialEq<SolanaPubkey>>::eq(MAIN_ACCOUNT, &pk));
    assert!(<&str as PartialEq<SolanaPubkey>>::eq(&MAIN_ACCOUNT, &pk));

    // SolanaSignature & UUID helpers.
    let sig = SolanaSignature::try_from_utf8(Utf8Bytes::from_static(ZERO_SIG)).unwrap();
    assert!(SolanaSignature::try_from_utf8(Utf8Bytes::from_static("bad")).is_err());
    assert!(SolanaSignature::is_valid_str(ZERO_SIG));
    assert!(!SolanaSignature::is_valid_str("bad"));
    assert!(ClientOrderId::is_valid_uuid_str(
      "12345678-1234-1234-1234-123456789abc"
    ));
    assert!(!ClientOrderId::is_valid_uuid_str("bad"));
    assert!(WsRequestId::try_new_uuid("bad").is_err());

    // string_id_newtype! complete trait surface.
    let sym = Symbol::new(Utf8Bytes::from_static("BTC"));
    assert_eq!(Deref::deref(&sym), "BTC");
    assert_eq!(<Symbol as AsRef<str>>::as_ref(&sym), "BTC");
    assert_eq!(<Symbol as Borrow<str>>::borrow(&sym), "BTC");
    assert_eq!(sym.to_string(), "BTC");
    assert!(<Symbol as PartialEq<str>>::eq(&sym, "BTC"));
    assert!(<Symbol as PartialEq<&str>>::eq(&sym, &"BTC"));
    assert!(<str as PartialEq<Symbol>>::eq("BTC", &sym));
    assert!(<&str as PartialEq<Symbol>>::eq(&"BTC", &sym));
    assert_eq!(sym.into_inner(), Utf8Bytes::from_static("BTC"));
    let sym2 = Symbol::from(Utf8Bytes::from_static("ETH"));
    assert_eq!(Utf8Bytes::from(sym2), "ETH");
    assert_eq!(Symbol::from("SOL"), Symbol::from(String::from("SOL")));
    assert_eq!(Symbol::from_str("SOL").unwrap(), Symbol::from_static("SOL"));

    // FieldLocSegment Display, EnvelopeError::from(ApiError), ApiResponse::into_optional_data.
    assert_eq!(
      FieldLocSegment::Key(Utf8Bytes::from_static("body")).to_string(),
      "body"
    );
    assert_eq!(FieldLocSegment::Index(4).to_string(), "4");
    let env_from_api = EnvelopeError::from(ApiError::new("boom"));
    assert!(env_from_api.is_api());
    assert_eq!(ApiResponse::ok(10_u64).into_optional_data(), Ok(Some(10)));
    assert!(
      ApiResponse::<u64>::err(None, "fail", None, None)
        .into_optional_data()
        .is_err()
    );

    // SignedEnvelope::into_data & all 6 BatchAction::operation_type arms.
    let ts = TimestampMs::new(1_749_223_025_396);
    let env_limit = SignedEnvelope::new(
      pk.clone(),
      sig.clone(),
      ts,
      CreateLimitOrder::new(
        Symbol::from_static("BTC"),
        Decimal::from(100_u32),
        Decimal::ONE,
        OrderSide::Bid,
        TimeInForce::Gtc,
      ),
    );
    assert_eq!(env_limit.clone().into_data().symbol(), "BTC");
    let env_mkt = SignedEnvelope::new(
      pk.clone(),
      sig.clone(),
      ts,
      CreateMarketOrder::new(
        Symbol::from_static("BTC"),
        Decimal::ONE,
        OrderSide::Bid,
        Decimal::ONE,
      ),
    );
    let env_edit = SignedEnvelope::new(
      pk.clone(),
      sig.clone(),
      ts,
      EditOrder::new(
        Symbol::from_static("BTC"),
        Decimal::from(100_u32),
        Decimal::ONE,
      ),
    );
    let env_cancel = SignedEnvelope::new(
      pk.clone(),
      sig.clone(),
      ts,
      CancelOrder::new(Symbol::from_static("BTC")),
    );
    let env_cancel_stop = SignedEnvelope::new(
      pk.clone(),
      sig.clone(),
      ts,
      CancelStopOrder::new(Symbol::from_static("BTC")),
    );
    let env_cancel_all = SignedEnvelope::new(
      pk.clone(),
      sig.clone(),
      ts,
      CancelAllOrders::new(true, false),
    );
    assert_eq!(
      BatchAction::CreateLimit(Box::new(env_limit)).operation_type(),
      OperationType::CreateOrder
    );
    assert_eq!(
      BatchAction::CreateMarket(Box::new(env_mkt)).operation_type(),
      OperationType::CreateMarketOrder
    );
    assert_eq!(
      BatchAction::Edit(Box::new(env_edit)).operation_type(),
      OperationType::EditOrder
    );
    assert_eq!(
      BatchAction::Cancel(Box::new(env_cancel)).operation_type(),
      OperationType::CancelOrder
    );
    assert_eq!(
      BatchAction::CancelStop(Box::new(env_cancel_stop)).operation_type(),
      OperationType::CancelStopOrder
    );
    assert_eq!(
      BatchAction::CancelAll(Box::new(env_cancel_all)).operation_type(),
      OperationType::CancelAllOrders
    );

    // WsEnvelope::new / into_data.
    let ws_env = WsEnvelope::new("bbo", 7_u64);
    assert_eq!(ws_env.channel(), "bbo");
    assert_eq!(ws_env.into_data(), Some(7));

    // All 17 WsSubscribeSource source_name() and is_private() arms.
    let sym_sub = WsSymbolSubscription::new(Symbol::from_static("BTC"));
    let candle_sub = WsCandleSubscription::new(Symbol::from_static("BTC"), CandleInterval::M1);
    let acct_sub = WsAccountSubscription::new(pk.clone());
    let all_sources = [
      (WsSubscribeSource::Prices, "prices", false),
      (
        WsSubscribeSource::Book(WsBookSubscription::new(Symbol::from_static("BTC"))),
        "book",
        false,
      ),
      (WsSubscribeSource::Bbo(sym_sub.clone()), "bbo", false),
      (WsSubscribeSource::Trades(sym_sub), "trades", false),
      (
        WsSubscribeSource::Candle(candle_sub.clone()),
        "candle",
        false,
      ),
      (
        WsSubscribeSource::MarkPriceCandle(candle_sub),
        "mark_price_candle",
        false,
      ),
      (
        WsSubscribeSource::AccountMargin(acct_sub.clone()),
        "account_margin",
        true,
      ),
      (
        WsSubscribeSource::AccountLeverage(acct_sub.clone()),
        "account_leverage",
        true,
      ),
      (
        WsSubscribeSource::AccountInfo(acct_sub.clone()),
        "account_info",
        true,
      ),
      (
        WsSubscribeSource::AccountPositions(acct_sub.clone()),
        "account_positions",
        true,
      ),
      (
        WsSubscribeSource::AccountOrderUpdates(acct_sub.clone()),
        "account_order_updates",
        true,
      ),
      (
        WsSubscribeSource::AccountOrderStrategyUpdates(acct_sub.clone()),
        "account_order_strategy_updates",
        true,
      ),
      (
        WsSubscribeSource::AccountTwapOrders(acct_sub.clone()),
        "account_twap_orders",
        true,
      ),
      (
        WsSubscribeSource::AccountTwapOrderUpdates(acct_sub.clone()),
        "account_twap_order_updates",
        true,
      ),
      (
        WsSubscribeSource::AccountTrades(acct_sub.clone()),
        "account_trades",
        true,
      ),
      (
        WsSubscribeSource::AccountTransfers(acct_sub.clone()),
        "account_transfers",
        true,
      ),
      (
        WsSubscribeSource::AccountLiquidations(acct_sub),
        "account_liquidations",
        true,
      ),
    ];
    for (src, name, is_priv) in all_sources {
      assert_eq!(src.source_name(), name);
      assert_eq!(src.is_private(), is_priv);
    }

    // All 6 WsTradingAction::operation_type() arms.
    let ws_actions = [
      (
        WsTradingAction::CreateOrder(Box::new(WsCreateOrderParams::new(
          pk.clone(),
          sig.clone(),
          ts,
          Symbol::from_static("BTC"),
          Decimal::from(100_u32),
          Decimal::ONE,
          OrderSide::Bid,
          TimeInForce::Gtc,
        ))),
        OperationType::CreateOrder,
      ),
      (
        WsTradingAction::CreateMarketOrder(Box::new(WsCreateMarketOrderParams::new(
          pk.clone(),
          sig.clone(),
          ts,
          Symbol::from_static("BTC"),
          Decimal::ONE,
          OrderSide::Bid,
          Decimal::ONE,
        ))),
        OperationType::CreateMarketOrder,
      ),
      (
        WsTradingAction::EditOrder(Box::new(WsEditOrderParams::new(
          pk.clone(),
          sig.clone(),
          ts,
          Symbol::from_static("BTC"),
          Decimal::from(100_u32),
          Decimal::ONE,
        ))),
        OperationType::EditOrder,
      ),
      (
        WsTradingAction::CancelOrder(Box::new(WsCancelOrderParams::new(
          pk.clone(),
          sig.clone(),
          ts,
          Symbol::from_static("BTC"),
        ))),
        OperationType::CancelOrder,
      ),
      (
        WsTradingAction::CancelAllOrders(Box::new(WsCancelAllOrdersParams::new(
          pk.clone(),
          sig.clone(),
          ts,
          true,
          false,
        ))),
        OperationType::CancelAllOrders,
      ),
      (
        WsTradingAction::BatchOrder(Box::new(WsBatchOrderParams::new(
          pk,
          sig,
          ts,
          ThinVec::empty(),
        ))),
        OperationType::BatchOrder,
      ),
    ];
    for (action, expected_op) in ws_actions {
      assert_eq!(action.operation_type(), expected_op);
    }

    // All 11 open enums: every known variant, Other, Display, AsRef, From<Utf8Bytes/String>, FromStr, PartialEq.
    macro_rules! check_open_enum {
      ($ty:ty, [$($wire:literal => $variant:expr),+ $(,)?]) => {{
        for (wire, expected) in [$(($wire, $variant)),+] {
          let from_str_slice = <$ty>::from(wire);
          assert_eq!(from_str_slice, expected);
          assert_eq!(from_str_slice.as_str(), wire);
          assert_eq!(from_str_slice.to_string(), wire);
          assert_eq!(<$ty as AsRef<str>>::as_ref(&from_str_slice), wire);
          assert_eq!(<$ty>::from(Utf8Bytes::from_static(wire)), expected);
          assert_eq!(<$ty>::from(String::from(wire)), expected);
          assert_eq!(<$ty>::from_str(wire).unwrap(), expected);
          assert!(<$ty as PartialEq<str>>::eq(&from_str_slice, wire));
          assert!(<$ty as PartialEq<&str>>::eq(&from_str_slice, &wire));
          assert!(<str as PartialEq<$ty>>::eq(wire, &from_str_slice));
          assert!(<&str as PartialEq<$ty>>::eq(&wire, &from_str_slice));
        }
        let other = <$ty>::from("custom_unknown_variant");
        assert!(other.is_other());
        assert_eq!(other.as_str(), "custom_unknown_variant");
        assert_eq!(
          <$ty>::from(Utf8Bytes::from_static("custom_unknown_variant")),
          other
        );
        assert_eq!(
          <$ty>::from(String::from("custom_unknown_variant")),
          other
        );
        assert_eq!(<$ty>::from_str("custom_unknown_variant").unwrap(), other);
      }};
    }

    check_open_enum!(ErrorId, [
      "signature_malformed" => ErrorId::SignatureMalformed,
      "signature_expired" => ErrorId::SignatureExpired,
      "signature_verification_failed" => ErrorId::SignatureVerificationFailed,
      "signed_message_invalid" => ErrorId::SignedMessageInvalid,
      "signer_invalid" => ErrorId::SignerInvalid,
      "input_too_long" => ErrorId::InputTooLong,
      "invalid_fields" => ErrorId::InvalidFields,
      "unspecified" => ErrorId::Unspecified,
      "rate_limit_exceeded" => ErrorId::RateLimitExceeded,
      "insufficient_balance" => ErrorId::InsufficientBalance,
      "order_not_found" => ErrorId::OrderNotFound,
      "position_not_found" => ErrorId::PositionNotFound,
      "account_not_found" => ErrorId::AccountNotFound,
      "book_not_found" => ErrorId::BookNotFound,
      "invalid_builder_code" => ErrorId::InvalidBuilderCode,
      "builder_code_not_supported_for_spot" => ErrorId::BuilderCodeNotSupportedForSpot,
      "open_order_limit_reached" => ErrorId::OpenOrderLimitReached,
      "malformed_request" => ErrorId::MalformedRequest,
      "eip712_signature_malformed" => ErrorId::Eip712SignatureMalformed,
      "input_invalid_character" => ErrorId::InputInvalidCharacter,
      "full_components_unavailable" => ErrorId::FullComponentsUnavailable,
    ]);
    check_open_enum!(OrderStatus, [
      "open" => OrderStatus::Open,
      "partially_filled" => OrderStatus::PartiallyFilled,
      "filled" => OrderStatus::Filled,
      "cancelled" => OrderStatus::Cancelled,
      "rejected" => OrderStatus::Rejected,
      "expired" => OrderStatus::Expired,
    ]);
    check_open_enum!(OrderType, [
      "limit" => OrderType::Limit,
      "market" => OrderType::Market,
      "stop_limit" => OrderType::StopLimit,
      "stop_market" => OrderType::StopMarket,
      "take_profit_limit" => OrderType::TakeProfitLimit,
      "take_profit_market" => OrderType::TakeProfitMarket,
      "stop_loss_limit" => OrderType::StopLossLimit,
      "stop_loss_market" => OrderType::StopLossMarket,
    ]);
    check_open_enum!(OrderEvent, [
      "make" => OrderEvent::Make,
      "cancel" => OrderEvent::Cancel,
      "fulfill_limit" => OrderEvent::FulfillLimit,
      "fulfill_market" => OrderEvent::FulfillMarket,
      "adjust" => OrderEvent::Adjust,
      "stop_create" => OrderEvent::StopCreate,
      "stop_trigger" => OrderEvent::StopTrigger,
      "stop_created" => OrderEvent::StopCreated,
      "twap_created" => OrderEvent::TwapCreated,
      "stop_parent_order_filled" => OrderEvent::StopParentOrderFilled,
      "stop_triggered" => OrderEvent::StopTriggered,
      "stop_upgrade" => OrderEvent::StopUpgrade,
      "twap_triggered" => OrderEvent::TwapTriggered,
      "force_cancel" => OrderEvent::ForceCancel,
      "expired" => OrderEvent::Expired,
      "post_only_rejected" => OrderEvent::PostOnlyRejected,
      "self_trade_prevented" => OrderEvent::SelfTradePrevented,
    ]);
    check_open_enum!(TriggerPriceType, [
      "mark" => TriggerPriceType::Mark,
      "mark_price" => TriggerPriceType::MarkPrice,
      "last_trade_price" => TriggerPriceType::LastTradePrice,
      "mid_price" => TriggerPriceType::MidPrice,
      "oracle" => TriggerPriceType::Oracle,
    ]);
    check_open_enum!(StrategyType, [
      "chase" => StrategyType::Chase,
      "auto_chase" => StrategyType::AutoChase,
      "conditional" => StrategyType::Conditional,
      "conditional_market" => StrategyType::ConditionalMarket,
      "conditional_limit" => StrategyType::ConditionalLimit,
      "oco" => StrategyType::Oco,
      "trailing_stop" => StrategyType::TrailingStop,
      "swarm" => StrategyType::Swarm,
      "trigger_swarm" => StrategyType::TriggerSwarm,
      "atomic" => StrategyType::Atomic,
      "twap" => StrategyType::Twap,
    ]);
    check_open_enum!(StrategyStatus, [
      "active" => StrategyStatus::Active,
      "pending" => StrategyStatus::Pending,
      "triggered" => StrategyStatus::Triggered,
      "completed" => StrategyStatus::Completed,
      "cancelled" => StrategyStatus::Cancelled,
      "expired" => StrategyStatus::Expired,
      "failed" => StrategyStatus::Failed,
      "open" => StrategyStatus::Open,
      "armed" => StrategyStatus::Armed,
      "paused" => StrategyStatus::Paused,
      "running" => StrategyStatus::Running,
      "trigger_failed" => StrategyStatus::TriggerFailed,
    ]);
    check_open_enum!(TwapStatus, [
      "active" => TwapStatus::Active,
      "completed" => TwapStatus::Completed,
      "cancelled" => TwapStatus::Cancelled,
      "expired" => TwapStatus::Expired,
      "failed" => TwapStatus::Failed,
    ]);
    check_open_enum!(PrivacyMode, [
      "none" => PrivacyMode::None,
      "private" => PrivacyMode::Private,
      "anonymous" => PrivacyMode::Anonymous,
      "hidden" => PrivacyMode::Hidden,
    ]);
    check_open_enum!(BalanceEventType, [
      "deposit" => BalanceEventType::Deposit,
      "withdraw" => BalanceEventType::Withdraw,
      "trade" => BalanceEventType::Trade,
      "funding" => BalanceEventType::Funding,
      "liquidation" => BalanceEventType::Liquidation,
      "transfer_in" => BalanceEventType::TransferIn,
      "transfer_out" => BalanceEventType::TransferOut,
      "rebate" => BalanceEventType::Rebate,
      "builder_fee" => BalanceEventType::BuilderFee,
      "print" => BalanceEventType::Print,
      "lake_deposit" => BalanceEventType::LakeDeposit,
      "lake_withdraw" => BalanceEventType::LakeWithdraw,
      "deposit_release" => BalanceEventType::DepositRelease,
      "market_liquidation" => BalanceEventType::MarketLiquidation,
      "backstop_liquidation" => BalanceEventType::BackstopLiquidation,
      "adl_liquidation" => BalanceEventType::AdlLiquidation,
      "subaccount_transfer" => BalanceEventType::SubaccountTransfer,
      "payout" => BalanceEventType::Payout,
      "loan_interest_payout" => BalanceEventType::LoanInterestPayout,
      "loan_interest_payment" => BalanceEventType::LoanInterestPayment,
    ]);
    check_open_enum!(LiquidationType, [
      "market_liquidation" => LiquidationType::Market,
      "backstop_liquidation" => LiquidationType::Backstop,
      "adl" => LiquidationType::Adl,
      "spot_deleverage" => LiquidationType::SpotDeleverage,
    ]);
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
mod serde_wire_tests {
  use std::boxed::Box;

  use serde::Deserialize;

  use super::*;
  use crate::{
    ApiResponse, BuilderCode, ClientOrderId, ErrorId, FieldLocSegment, OrderStatus, OrderType,
    SolanaPubkey, SolanaSignature, StrategyId, Symbol,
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
        CreateOrderStrategy, CreatePrintOrder, OpenOrder, OpenTwapOrder, OrderHistoryEvent,
        OrderHistoryItem, OrderStrategiesPage, OrderStrategy, OrderStrategyParams, SignedEnvelope,
        SigningDocument, StrategyOpaqueObject, TwapRecordsPage,
      },
      vault::{CreateLakeRequest, LakeBlacklistRequest, LakeInfo, LakeListResponse},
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

    let fee_json = r#"{"level":1,"maker_fee_rate":"0.00012","taker_fee_rate":"0.00038"}"#;
    let fee: FeeLevel = serde_json::from_str(fee_json).unwrap();
    assert_eq!(fee.level(), 1);
    assert_eq!(fee.maker_fee_rate().to_string(), "0.00012");

    let pool_json = r#"{"total_borrowed":"4500000","total_borrowable":"10000000","utilization":"0.45","borrow_rate_apr":"0.08","borrow_rate_apy":"0.083","lend_rate_apr":"0.036","lend_rate_apy":"0.037","utilization_max":"0.9","auto_lender_entry_threshold":"100","last_interest_accrual_at":1753806900000,"last_interest_payout_at":1753806900000,"updated_at":1753806934249}"#;
    let pool: LoanPoolState = serde_json::from_str(pool_json).unwrap();
    assert_eq!(pool.utilization().to_string(), "0.45");

    let spot_json = r#"{"symbol":"SOL","tick_size":"0.01","lot_size":"0.00000001","active":true,"collateral_enabled":true,"ltv_ratio":"0.8","created_at":1775859063376,"updated_at":1777334592130}"#;
    let spot: SpotAsset = serde_json::from_str(spot_json).unwrap();
    assert!(spot.collateral_enabled());

    let bridge_json = r#"{"symbol":"USDC","minimum_deposit":"10","withdrawal_fee":"1","bridge_program":"PCFA5iYgmqK6MqPhWNKg7Yv7auX7VZ4Cx7T1eJyrAMH","mint":"EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v","decimals":6}"#;
    let bridge: BridgeInfo = serde_json::from_str(bridge_json).unwrap();
    assert_eq!(bridge.bridge_program().as_str(), PROGRAM_ID);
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

    let strat_json = r#"{"strategy_id":"0f8e7c2a-4b1d-4e5f-9a3b-2c1d0e9f8a7b","revision":1,"account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","strategy_type":"conditional","definition":{"strategy_type":"conditional","params":{"trigger_symbol":"BTC","trigger_price_type":"mark","trigger_direction":"gte","trigger_price":"68000"}},"lifecycle":"open","phase":"armed","state":{},"applied_trade_history_id":0,"applied_order_history_id":0,"expires_at_ms":1716286400000,"scheduled_start_at_ms":null,"scheduled_end_at_ms":null,"created_at_ms":1716200000000,"updated_at_ms":1716200001000,"owned_orders":[]}"#;
    let strat: OrderStrategy = serde_json::from_str(strat_json).unwrap();
    assert_eq!(
      strat.strategy_id(),
      &StrategyId::try_new_uuid("0f8e7c2a-4b1d-4e5f-9a3b-2c1d0e9f8a7b").unwrap()
    );
    let strat_page_json = std::format!(
      r#"{{"strategies":[{strat_json}],"total":1,"limit":100,"offset":0,"has_more":false}}"#
    );
    let strat_page: OrderStrategiesPage = serde_json::from_str(&strat_page_json).unwrap();
    assert_eq!(strat_page.strategies().len(), 1);
    assert!(serde_json::from_str::<StrategyOpaqueObject>("123").is_err());

    let hist_ev_json = r#"{"history_id":24771049564,"order_id":14742304729,"client_order_id":"fa80dc4a-8b66-44f9-a508-c6d4901624c2","parent_id":null,"symbol":"SOL","side":"bid","price":"75.05","initial_amount":"100","filled_amount":"100","cancelled_amount":"0","event_type":"fulfill_market","order_type":"market","order_status":"filled","stop_price":null,"stop_parent_order_id":null,"reduce_only":false,"trigger_price_type":null,"instrument_type":"perpetual","created_at":1795101107929}"#;
    let hist_ev: OrderHistoryEvent = serde_json::from_str(hist_ev_json).unwrap();
    assert_eq!(hist_ev.history_id(), HistoryId::new(24_771_049_564));

    let open_twap_json = r#"{"order_id":13753364,"client_order_id":"f47ac10b-58cc-4372-a567-0e02b2c3d479","symbol":"BTC","side":"bid","initial_amount":"0.121","filled_amount":"0.04","reduce_only":false,"slippage_percent":"0.500000000000","planned_sub_order_amount":"0.001","planned_sub_order_count":121,"past_sub_order_count":40,"total_filled_value":"3496.5","expiration":1716203630000,"created_at":1716200000000,"updated_at":1716201200000}"#;
    let open_twap: OpenTwapOrder = serde_json::from_str(open_twap_json).unwrap();
    assert_eq!(open_twap.order_id(), TwapId::new(13_753_364));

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

    let lake_json = r#"{"address":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","creator":"9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu","manager":"9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu","nickname":"Alpha Lake","lp_shares":"1000","manager_shares":"100","lp_balance":"200000","manager_balance":"50000","last_checked_equity":"250000.00","high_watermark":"250000.00","created_at":1749223025397,"referrer":null,"config":{"deposit_cap":"1000000","withdrawal_notify_period_hours":24}}"#;
    let lake: LakeInfo = serde_json::from_str(lake_json).unwrap();
    assert_eq!(lake.nickname(), Some("Alpha Lake"));
    let lake_list: LakeListResponse =
      serde_json::from_str(&std::format!(r#"{{"lakes":[{lake_json}]}}"#)).unwrap();
    assert_eq!(lake_list.lakes().len(), 1);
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

  #[test]
  fn open_enum_pubkey_field_loc_and_envelope_serde_edge_cases() {
    // Open enum serialize, visit_string (from_value), unknown visit_string, and expecting().
    assert_eq!(
      serde_json::to_string(&ErrorId::OrderNotFound).unwrap(),
      r#""order_not_found""#
    );
    assert_eq!(
      serde_json::from_value::<ErrorId>(serde_json::json!("order_not_found")).unwrap(),
      ErrorId::OrderNotFound
    );
    let owned_unknown = serde_json::from_value::<ErrorId>(serde_json::json!("future_owned_err"));
    #[cfg(feature = "strict-serde")]
    assert!(owned_unknown.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(owned_unknown.unwrap().as_str(), "future_owned_err");
    assert!(serde_json::from_str::<ErrorId>("123").is_err());

    // SolanaPubkey expecting + visit_string (valid & invalid).
    assert!(serde_json::from_str::<SolanaPubkey>("123").is_err());
    assert_eq!(
      serde_json::from_value::<SolanaPubkey>(serde_json::json!(MAIN_ACCOUNT))
        .unwrap()
        .as_str(),
      MAIN_ACCOUNT
    );
    assert!(serde_json::from_value::<SolanaPubkey>(serde_json::json!("bad")).is_err());

    // FieldLocSegment serialize, expecting, visit_string, visit_i64 (valid & negative).
    let seg_key = FieldLocSegment::Key(Utf8Bytes::from_static("body"));
    let seg_idx = FieldLocSegment::Index(2);
    assert_eq!(serde_json::to_string(&seg_key).unwrap(), r#""body""#);
    assert_eq!(serde_json::to_string(&seg_idx).unwrap(), "2");
    assert!(serde_json::from_str::<FieldLocSegment>("true").is_err());
    assert_eq!(
      serde_json::from_value::<FieldLocSegment>(serde_json::json!("body")).unwrap(),
      seg_key
    );
    assert!(serde_json::from_str::<FieldLocSegment>("-1").is_err());
    let from_pos_i64 = FieldLocSegment::deserialize(serde::de::value::I64Deserializer::<
      serde_json::Error,
    >::new(5))
    .unwrap();
    assert_eq!(from_pos_i64, FieldLocSegment::Index(5));

    // ApiResponse missing error message fallback and MissingData.
    let err_no_msg: ApiResponse<u64> = serde_json::from_str(r#"{"success":false}"#).unwrap();
    assert_eq!(
      err_no_msg.into_data().unwrap_err().unwrap_api().message(),
      "unknown Pacifica API error"
    );
    let err_no_msg2: ApiResponse<u64> = serde_json::from_str(r#"{"success":false}"#).unwrap();
    assert_eq!(
      err_no_msg2
        .into_optional_data()
        .unwrap_err()
        .unwrap_api()
        .message(),
      "unknown Pacifica API error"
    );
    let ok_null: ApiResponse<u64> =
      serde_json::from_str(r#"{"success":true,"data":null}"#).unwrap();
    assert_eq!(
      ok_null.clone().into_data().unwrap_err(),
      crate::EnvelopeError::MissingData
    );
    assert_eq!(ok_null.into_optional_data().unwrap(), None);
  }

  #[test]
  fn buffered_value_and_deserializer_exhaustive() {
    use core::fmt;
    use std::{string::String, vec::Vec};

    use serde::de::{Error as DeError, Visitor};

    use crate::utils::serde::BufferedValue;

    enum MockDe {
      Expecting,
      I128(i128),
      U128(u128),
      Char(char),
      Bytes(&'static [u8]),
      ByteBuf(Vec<u8>),
      None,
      SomeU64(u64),
      NewtypeU64(u64),
    }

    impl<'de> serde::Deserializer<'de> for MockDe {
      type Error = serde::de::value::Error;

      fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self {
          Self::Expecting => Err(Self::Error::invalid_type(
            serde::de::Unexpected::Other("unsupported"),
            &visitor,
          )),
          Self::I128(v) => visitor.visit_i128(v),
          Self::U128(v) => visitor.visit_u128(v),
          Self::Char(v) => visitor.visit_char(v),
          Self::Bytes(v) => visitor.visit_bytes(v),
          Self::ByteBuf(v) => visitor.visit_byte_buf(v),
          Self::None => visitor.visit_none(),
          Self::SomeU64(v) => {
            visitor.visit_some(serde::de::value::U64Deserializer::<Self::Error>::new(v))
          }
          Self::NewtypeU64(v) => {
            visitor.visit_newtype_struct(serde::de::value::U64Deserializer::<Self::Error>::new(v))
          }
        }
      }

      serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map struct enum identifier ignored_any
      }
    }

    struct ByteBufTarget(Vec<u8>);

    impl<'de> Deserialize<'de> for ByteBufTarget {
      fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct BytesVisitor;

        impl Visitor<'_> for BytesVisitor {
          type Value = ByteBufTarget;

          fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("byte buffer")
          }

          fn visit_byte_buf<E: DeError>(self, v: Vec<u8>) -> Result<Self::Value, E> {
            Ok(ByteBufTarget(v))
          }
        }

        deserializer.deserialize_byte_buf(BytesVisitor)
      }
    }

    #[derive(Debug, PartialEq, Eq, Deserialize)]
    struct WrapU64(u64);

    assert!(BufferedValue::deserialize(MockDe::Expecting).is_err());

    let null_from_json: BufferedValue = serde_json::from_str("null").unwrap();
    null_from_json
      .deserialize_into::<(), serde_json::Error>()
      .unwrap();

    let null_from_none = BufferedValue::deserialize(MockDe::None).unwrap();
    assert_eq!(
      null_from_none
        .deserialize_into::<Option<u64>, serde_json::Error>()
        .unwrap(),
      None
    );

    let some_u64 = BufferedValue::deserialize(MockDe::SomeU64(7)).unwrap();
    assert_eq!(
      some_u64
        .deserialize_into::<Option<u64>, serde_json::Error>()
        .unwrap(),
      Some(7)
    );

    let newtype_u64 = BufferedValue::deserialize(MockDe::NewtypeU64(8)).unwrap();
    assert_eq!(
      newtype_u64
        .deserialize_into::<WrapU64, serde_json::Error>()
        .unwrap(),
      WrapU64(8)
    );

    let neg_i64: BufferedValue = serde_json::from_str("-42").unwrap();
    assert_eq!(
      neg_i64
        .deserialize_into::<i64, serde_json::Error>()
        .unwrap(),
      -42
    );

    let v_i128 = BufferedValue::deserialize(MockDe::I128(-99)).unwrap();
    assert_eq!(
      v_i128
        .deserialize_into::<i128, serde_json::Error>()
        .unwrap(),
      -99
    );

    let v_u128 = BufferedValue::deserialize(MockDe::U128(99)).unwrap();
    assert_eq!(
      v_u128
        .deserialize_into::<u128, serde_json::Error>()
        .unwrap(),
      99
    );

    let v_f64: BufferedValue = serde_json::from_str("1.25").unwrap();
    let got_f64: f64 = v_f64.deserialize_into::<f64, serde_json::Error>().unwrap();
    assert!((got_f64 - 1.25).abs() < f64::EPSILON);

    let v_char = BufferedValue::deserialize(MockDe::Char('x')).unwrap();
    assert_eq!(
      v_char
        .deserialize_into::<char, serde_json::Error>()
        .unwrap(),
      'x'
    );

    let v_str: BufferedValue = serde_json::from_value(serde_json::json!("owned")).unwrap();
    assert_eq!(
      v_str
        .deserialize_into::<String, serde_json::Error>()
        .unwrap(),
      "owned"
    );

    let v_bytes = BufferedValue::deserialize(MockDe::Bytes(b"ab")).unwrap();
    assert_eq!(
      v_bytes
        .deserialize_into::<ByteBufTarget, serde_json::Error>()
        .unwrap()
        .0,
      b"ab"
    );

    let v_byte_buf = BufferedValue::deserialize(MockDe::ByteBuf(std::vec![3, 4])).unwrap();
    assert_eq!(
      v_byte_buf
        .deserialize_into::<ByteBufTarget, serde_json::Error>()
        .unwrap()
        .0,
      std::vec![3, 4]
    );

    let v_seq: BufferedValue = serde_json::from_str("[1,2,3]").unwrap();
    assert_eq!(
      v_seq
        .deserialize_into::<Vec<u64>, serde_json::Error>()
        .unwrap(),
      std::vec![1, 2, 3]
    );

    // Enum fallback arm on non-string/non-map BufferedValue + IgnoredAny + IntoDeserializer.
    assert!(
      BufferedValue::U64(9)
        .deserialize_into::<OrderSide, serde_json::Error>()
        .is_err()
    );
    let _ = BufferedValue::U64(9)
      .deserialize_into::<serde::de::IgnoredAny, serde_json::Error>()
      .unwrap();
    let _ =
      <BufferedValue as serde::de::IntoDeserializer<'static, serde_json::Error>>::into_deserializer(
        BufferedValue::Null,
      );
  }

  #[test]
  fn ws_subscribe_source_and_request_exhaustive_serde() {
    use crate::ws::{
      WsAccountSubscription, WsBookSubscription, WsCandleSubscription, WsSymbolSubscription,
    };

    let pk = SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap();
    let sym_sub = WsSymbolSubscription::new(Symbol::from_static("BTC"));
    let candle_sub = WsCandleSubscription::new(Symbol::from_static("BTC"), CandleInterval::M5);
    let acct_sub = WsAccountSubscription::new(pk);

    let all_sources = [
      WsSubscribeSource::Prices,
      WsSubscribeSource::Book(WsBookSubscription::new(Symbol::from_static("BTC"))),
      WsSubscribeSource::Book(
        WsBookSubscription::new(Symbol::from_static("BTC")).with_agg_level(10),
      ),
      WsSubscribeSource::Bbo(sym_sub.clone()),
      WsSubscribeSource::Trades(sym_sub),
      WsSubscribeSource::Candle(candle_sub.clone()),
      WsSubscribeSource::MarkPriceCandle(candle_sub),
      WsSubscribeSource::AccountMargin(acct_sub.clone()),
      WsSubscribeSource::AccountLeverage(acct_sub.clone()),
      WsSubscribeSource::AccountInfo(acct_sub.clone()),
      WsSubscribeSource::AccountPositions(acct_sub.clone()),
      WsSubscribeSource::AccountOrderUpdates(acct_sub.clone()),
      WsSubscribeSource::AccountOrderStrategyUpdates(acct_sub.clone()),
      WsSubscribeSource::AccountTwapOrders(acct_sub.clone()),
      WsSubscribeSource::AccountTwapOrderUpdates(acct_sub.clone()),
      WsSubscribeSource::AccountTrades(acct_sub.clone()),
      WsSubscribeSource::AccountTransfers(acct_sub.clone()),
      WsSubscribeSource::AccountLiquidations(acct_sub),
    ];

    for src in all_sources {
      let json = serde_json::to_string(&src).unwrap();
      let decoded: WsSubscribeSource = serde_json::from_str(&json).unwrap();
      assert_eq!(decoded, src);
    }

    // WsSubscribeSource expecting, duplicate fields, missing fields, unknown source, extra fields.
    assert!(serde_json::from_str::<WsSubscribeSource>("123").is_err());
    for bad in [
      r#"{}"#,
      r#"{"source":"prices","source":"prices"}"#,
      r#"{"source":"bbo","symbol":"BTC","symbol":"ETH"}"#,
      r#"{"source":"book","symbol":"BTC","agg_level":1,"agg_level":10}"#,
      r#"{"source":"candle","symbol":"BTC","interval":"1m","interval":"5m"}"#,
      r#"{"source":"account_info","account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","account":"9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu"}"#,
      r#"{"source":"unknown_source"}"#,
      r#"{"source":"book"}"#,
      r#"{"source":"bbo"}"#,
      r#"{"source":"trades"}"#,
      r#"{"source":"candle","symbol":"BTC"}"#,
      r#"{"source":"mark_price_candle","symbol":"BTC"}"#,
      r#"{"source":"account_margin"}"#,
      r#"{"source":"account_leverage"}"#,
      r#"{"source":"account_info"}"#,
      r#"{"source":"account_positions"}"#,
      r#"{"source":"account_order_updates"}"#,
      r#"{"source":"account_order_strategy_updates"}"#,
      r#"{"source":"account_twap_orders"}"#,
      r#"{"source":"account_twap_order_updates"}"#,
      r#"{"source":"account_trades"}"#,
      r#"{"source":"account_transfers"}"#,
      r#"{"source":"account_liquidations"}"#,
    ] {
      assert!(
        serde_json::from_str::<WsSubscribeSource>(bad).is_err(),
        "expected error for source json: {bad}"
      );
    }

    // Unknown field & misplaced fields on each source family.
    for extra in [
      r#"{"source":"prices","unknown":1}"#,
      r#"{"source":"prices","agg_level":1}"#,
      r#"{"source":"prices","interval":"1m"}"#,
      r#"{"source":"prices","account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh"}"#,
      r#"{"source":"book","symbol":"BTC","interval":"1m"}"#,
      r#"{"source":"book","symbol":"BTC","account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh"}"#,
      r#"{"source":"bbo","symbol":"BTC","agg_level":1}"#,
      r#"{"source":"trades","symbol":"BTC","interval":"1m"}"#,
      r#"{"source":"trades","symbol":"BTC","account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh"}"#,
      r#"{"source":"candle","symbol":"BTC","interval":"1m","agg_level":1}"#,
      r#"{"source":"mark_price_candle","symbol":"BTC","interval":"1m","account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh"}"#,
      r#"{"source":"account_info","account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","symbol":"BTC"}"#,
      r#"{"source":"account_margin","account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","agg_level":1}"#,
      r#"{"source":"account_trades","account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","interval":"1m"}"#,
    ] {
      let res = serde_json::from_str::<WsSubscribeSource>(extra);
      #[cfg(feature = "strict-serde")]
      assert!(res.is_err(), "expected strict-serde error for: {extra}");
      #[cfg(not(feature = "strict-serde"))]
      assert!(res.is_ok(), "expected permissive ok for: {extra}");
    }

    // WsRequest: Subscribe, Unsubscribe (normal + reversed), Ping (with params normal + reversed),
    // Action (all 6 variants normal + reversed + serialize roundtrip).
    let unsub_normal: WsRequest =
      serde_json::from_str(r#"{"method":"unsubscribe","params":{"source":"prices"}}"#).unwrap();
    let unsub_rev: WsRequest =
      serde_json::from_str(r#"{"params":{"source":"prices"},"method":"unsubscribe"}"#).unwrap();
    assert_eq!(unsub_normal, unsub_rev);
    assert_eq!(
      serde_json::from_str::<WsRequest>(&serde_json::to_string(&unsub_normal).unwrap()).unwrap(),
      unsub_normal
    );

    let sub_normal: WsRequest =
      serde_json::from_str(r#"{"method":"subscribe","params":{"source":"prices"}}"#).unwrap();
    assert_eq!(
      serde_json::from_str::<WsRequest>(&serde_json::to_string(&sub_normal).unwrap()).unwrap(),
      sub_normal
    );

    let ping_with_params: WsRequest =
      serde_json::from_str(r#"{"method":"ping","params":{}}"#).unwrap();
    let ping_params_first: WsRequest =
      serde_json::from_str(r#"{"params":{},"method":"ping"}"#).unwrap();
    assert_eq!(ping_with_params, WsRequest::Ping);
    assert_eq!(ping_params_first, WsRequest::Ping);

    let action_payloads = [
      r#"{"create_order":{"account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","signature":"1111111111111111111111111111111111111111111111111111111111111111","timestamp":1749223025396,"symbol":"BTC","price":"100000","amount":"0.1","side":"bid","tif":"GTC"}}"#,
      r#"{"create_market_order":{"account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","signature":"1111111111111111111111111111111111111111111111111111111111111111","timestamp":1749223025396,"symbol":"BTC","amount":"0.1","side":"bid","slippage_percent":"0.5"}}"#,
      r#"{"edit_order":{"account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","signature":"1111111111111111111111111111111111111111111111111111111111111111","timestamp":1749223025396,"symbol":"BTC","price":"100500","amount":"0.2","order_id":42}}"#,
      r#"{"cancel_order":{"account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","signature":"1111111111111111111111111111111111111111111111111111111111111111","timestamp":1749223025396,"symbol":"BTC","order_id":42}}"#,
      r#"{"cancel_all_orders":{"account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","signature":"1111111111111111111111111111111111111111111111111111111111111111","timestamp":1749223025396,"all_symbols":true,"exclude_reduce_only":false}}"#,
      r#"{"batch_order":{"account":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","signature":"1111111111111111111111111111111111111111111111111111111111111111","timestamp":1749223025396,"orders":[{"action":"create_order","symbol":"BTC","side":"bid","price":"100000","amount":"0.1","tif":"GTC"}]}}"#,
    ];
    for params in action_payloads {
      let id_first =
        std::format!(r#"{{"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","params":{params}}}"#);
      let params_first =
        std::format!(r#"{{"params":{params},"id":"660065de-8f32-46ad-ba1e-83c93d3e3966"}}"#);
      let a: WsRequest = serde_json::from_str(&id_first).unwrap();
      let b: WsRequest = serde_json::from_str(&params_first).unwrap();
      assert_eq!(a, b);
      let rt: WsRequest = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
      assert_eq!(rt, a);
    }

    // WsRequest errors: expecting, duplicates, mixed id+method, missing params, empty, unknown field.
    for bad in [
      "123",
      "{}",
      r#"{"method":"ping","method":"ping"}"#,
      r#"{"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","id":"660065de-8f32-46ad-ba1e-83c93d3e3966"}"#,
      r#"{"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","method":"ping"}"#,
      r#"{"method":"ping","params":{},"params":{}}"#,
      r#"{"method":"subscribe"}"#,
      r#"{"method":"unsubscribe"}"#,
      r#"{"id":"660065de-8f32-46ad-ba1e-83c93d3e3966"}"#,
    ] {
      assert!(
        serde_json::from_str::<WsRequest>(bad).is_err(),
        "expected error for request json: {bad}"
      );
    }
    let req_extra = serde_json::from_str::<WsRequest>(r#"{"method":"ping","extra":1}"#);
    #[cfg(feature = "strict-serde")]
    assert!(req_extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(req_extra.unwrap(), WsRequest::Ping);
  }

  #[test]
  fn ws_message_all_21_variants_roundtrip_reversed_and_errors() {
    let channel_cases = [
      ("subscribe", r#"{"source":"bbo","symbol":"BTC"}"#),
      ("unsubscribe", r#"{"source":"prices"}"#),
      ("pong", r#"{}"#),
      (
        "prices",
        r#"[{"symbol":"BTC","mark":"87185.5","mid":"87185.5","oracle":"87180.12","funding":"0.0000125","next_funding":"0.0000150","open_interest":"1234567.89","volume_24h":"98765432.10","yesterday_price":"86000","timestamp":1764133203991}]"#,
      ),
      (
        "book",
        r#"{"s":"BTC","l":[[{"p":"87185","a":"1.234","n":3}],[{"p":"87186","a":"0.567","n":2}]],"t":1764133203991,"li":18450249002}"#,
      ),
      (
        "bbo",
        r#"{"s":"BTC","i":1234567890,"li":18450249002,"t":1764133203991,"b":"87185","B":"1.234","a":"87186","A":"0.567"}"#,
      ),
      (
        "trades",
        r#"[{"h":55,"s":"SOL","a":"10","p":"150.25","d":"open_long","tc":"normal","t":1764133203991,"li":999,"it":0}]"#,
      ),
      (
        "candle",
        r#"{"t":1748954160000,"T":1748954220000,"s":"BTC","i":"1m","o":"105376","c":"105376","h":"105376","l":"105376","v":"0.00022","n":2}"#,
      ),
      (
        "mark_price_candle",
        r#"{"t":1748954160000,"T":1748954220000,"s":"BTC","i":"1m","o":"105370","c":"105375","h":"105380","l":"105365"}"#,
      ),
      (
        "account_margin",
        r#"{"u":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","s":"BTC","i":true,"t":1764133203991}"#,
      ),
      (
        "account_leverage",
        r#"{"u":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","s":"BTC","l":12,"t":1764133203991}"#,
      ),
      (
        "account_info",
        r#"{"ae":"10500","as":"9000","aw":"8500","b":"10000","f":1,"t":1764133203991}"#,
      ),
      (
        "account_positions",
        r#"[{"s":"BTC","d":"bid","a":"1.5","p":"100000","i":false,"t":1764133203991}]"#,
      ),
      (
        "account_order_updates",
        r#"[{"i":123,"u":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","s":"BTC","d":"bid","p":"0","ip":"100000","a":"0.1","f":"0","oe":"make","os":"open","ot":"limit","r":false,"ct":1764133203991,"ut":1764133203991,"li":18450249003}]"#,
      ),
      (
        "account_order_strategy_updates",
        r#"[{"strategy_id":"0f8e7c2a-4b1d-4e5f-9a3b-2c1d0e9f8a7b","strategy_type":"chase","status":"active","symbol":"BTC","reason":"started","updated_at":1764133203991}]"#,
      ),
      (
        "account_twap_orders",
        r#"[{"twap_order_id":11,"symbol":"ETH","side":"bid","initial_amount":"10","filled_amount":"2","duration_seconds":3600,"status":"active","created_at":1764133200000,"updated_at":1764133203991}]"#,
      ),
      (
        "account_twap_order_updates",
        r#"[{"twap_order_id":11,"symbol":"ETH","side":"bid","filled_amount":"3","clip_order_id":999,"status":"active","updated_at":1764133203991}]"#,
      ),
      (
        "account_trades",
        r#"[{"h":19329801,"i":315293920,"u":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","s":"BTC","p":"100000","a":"0.1","f":"0.01","n":"5.0","te":"fulfill_maker","ts":"open_long","tc":"normal","t":1764133203991,"li":1001}]"#,
      ),
      (
        "account_transfers",
        r#"[{"u":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","s":"USDC","a":"500","et":"deposit","t":1764133203991}]"#,
      ),
      (
        "account_liquidations",
        r#"[{"u":"CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh","s":"BTC","d":"bid","a":"0.5","p":"80000","lt":"market_liquidation","t":1764133203991}]"#,
      ),
    ];

    for (ch, data) in channel_cases {
      let normal_json = std::format!(r#"{{"channel":"{ch}","data":{data}}}"#);
      let rev_json = std::format!(r#"{{"data":{data},"channel":"{ch}"}}"#);
      let normal: WsMessage = serde_json::from_str(&normal_json).unwrap();
      let rev: WsMessage = serde_json::from_str(&rev_json).unwrap();
      assert_eq!(normal, rev, "channel={ch}");
      assert_eq!(normal.channel_name(), Some(ch));
      let serialized = serde_json::to_string(&normal).unwrap();
      let rt: WsMessage = serde_json::from_str(&serialized).unwrap();
      assert_eq!(rt, normal, "roundtrip channel={ch}");
    }

    // ActionResponse: code-first with data, serialize roundtrip, channel_name() == None.
    let rpc_normal: WsMessage = serde_json::from_str(
      r#"{"code":200,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1749223026120,"type":"create_order","data":{"i":123,"s":"BTC"},"rl":{"r":9994,"q":10000,"t":1000}}"#,
    )
    .unwrap();
    assert_eq!(rpc_normal.channel_name(), None);
    let rpc_rt: WsMessage =
      serde_json::from_str(&serde_json::to_string(&rpc_normal).unwrap()).unwrap();
    assert_eq!(rpc_rt, rpc_normal);

    // WsMessage errors: expecting, empty, missing data, unknown channel (3 paths), mixed fields, duplicates.
    for bad in [
      "123",
      "{}",
      r#"{"channel":"bbo"}"#,
      r#"{"channel":"unknown_ch"}"#,
      r#"{"channel":"unknown_ch","data":{}}"#,
      r#"{"data":{},"channel":"unknown_ch"}"#,
      r#"{"code":200,"channel":"pong"}"#,
      r#"{"channel":"pong","data":{},"data":{}}"#,
      r#"{"code":200,"code":200}"#,
      r#"{"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","id":"660065de-8f32-46ad-ba1e-83c93d3e3966"}"#,
      r#"{"channel":"pong","id":"660065de-8f32-46ad-ba1e-83c93d3e3966"}"#,
      r#"{"type":"create_order","type":"create_order"}"#,
      r#"{"channel":"pong","type":"create_order"}"#,
      r#"{"t":1,"t":2}"#,
      r#"{"channel":"pong","t":1}"#,
      r#"{"err":"a","err":"b"}"#,
      r#"{"channel":"pong","err":"a"}"#,
      r#"{"rl":{"r":1,"q":1,"t":1},"rl":{"r":1,"q":1,"t":1}}"#,
      r#"{"channel":"pong","rl":{"r":1,"q":1,"t":1}}"#,
      r#"{"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1,"type":"create_order"}"#,
      r#"{"code":200,"t":1,"type":"create_order"}"#,
      r#"{"code":200,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","t":1}"#,
      r#"{"code":200,"id":"660065de-8f32-46ad-ba1e-83c93d3e3966","type":"create_order"}"#,
    ] {
      assert!(
        serde_json::from_str::<WsMessage>(bad).is_err(),
        "expected error for message json: {bad}"
      );
    }

    let msg_extra = serde_json::from_str::<WsMessage>(r#"{"channel":"pong","extra":1}"#);
    #[cfg(feature = "strict-serde")]
    assert!(msg_extra.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert_eq!(msg_extra.unwrap(), WsMessage::Pong);
  }

  #[test]
  fn remaining_rest_models_roundtrip_and_strict_serde() {
    use crate::rest::{
      account::{
        AccountFundingHistoryItem, AccountLoanInfo, ApiKeyInfo, ApproveBuilderCodeRequest,
        BalanceHistoryItem, BindAgentWalletRequest, CreateApiKeyRequest, EquityHistoryPoint,
        NotificationItem, RevokeApiKeyRequest, RevokeBuilderCodeRequest, SpotBalanceItem,
        SpotTransferHistoryItem, SpotWithdrawRequest, SubaccountInfo,
        SubaccountSpotTransferRequest, SubaccountTransferRequest, UpdateAccountSettingsRequest,
        UpdateAutoLendingRequest, UpdateIsolatedMarginRequest, UpdateLeverageRequest,
        UpdateMarginModeRequest, UpdateSpotSettingsRequest, WithdrawRequest,
      },
      trading::{CancelTwapOrder, CreateTwapOrder, OrderStrategyTimelineEvent, PrintOrder},
      vault::{
        ClaimLakeManagerRequest, ClaimLakeReferralCodeRequest, LakeDepositRequest,
        LakeMaxLeverageRequest, LakeWhitelistRequest, LakeWithdrawRequest,
        UpdateLakeDepositCapRequest,
      },
    };

    macro_rules! roundtrip {
      ($val:expr, $ty:ty) => {{
        let original: $ty = $val;
        let json = serde_json::to_string(&original).unwrap();
        let decoded: $ty = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, original);
      }};
    }

    let pk = SolanaPubkey::try_new(MAIN_ACCOUNT).unwrap();
    let other_pk = SolanaPubkey::try_new(AGENT_WALLET).unwrap();

    roundtrip!(
      ApproveBuilderCodeRequest::new(BuilderCode::from_static("MYCODE"), Decimal::ONE),
      ApproveBuilderCodeRequest
    );
    roundtrip!(
      RevokeBuilderCodeRequest::new(BuilderCode::from_static("MYCODE")),
      RevokeBuilderCodeRequest
    );
    roundtrip!(
      BindAgentWalletRequest::new(other_pk.clone()),
      BindAgentWalletRequest
    );
    roundtrip!(
      CreateApiKeyRequest::new().with_label(Utf8Bytes::from_static("bot")),
      CreateApiKeyRequest
    );
    roundtrip!(RevokeApiKeyRequest::new("pk_live_123"), RevokeApiKeyRequest);
    roundtrip!(
      UpdateLeverageRequest::new(Symbol::from_static("BTC"), 20),
      UpdateLeverageRequest
    );
    roundtrip!(
      UpdateMarginModeRequest::new(Symbol::from_static("BTC"), true),
      UpdateMarginModeRequest
    );
    roundtrip!(
      UpdateIsolatedMarginRequest::new(Symbol::from_static("BTC"), Decimal::TEN),
      UpdateIsolatedMarginRequest
    );
    roundtrip!(
      WithdrawRequest::new(Decimal::TEN).with_totp_code(Utf8Bytes::from_static("123456")),
      WithdrawRequest
    );
    roundtrip!(
      SpotWithdrawRequest::new(Symbol::from_static("SOL"), Decimal::ONE)
        .with_destination(other_pk.clone()),
      SpotWithdrawRequest
    );
    roundtrip!(
      UpdateSpotSettingsRequest::new(Symbol::from_static("SOL"), true),
      UpdateSpotSettingsRequest
    );
    roundtrip!(
      UpdateAutoLendingRequest::new(true),
      UpdateAutoLendingRequest
    );
    roundtrip!(
      UpdateAccountSettingsRequest::new()
        .with_privacy_mode(crate::PrivacyMode::Private)
        .with_auto_lend_disabled(false),
      UpdateAccountSettingsRequest
    );
    roundtrip!(
      SubaccountTransferRequest::new(other_pk.clone(), Decimal::TEN),
      SubaccountTransferRequest
    );
    roundtrip!(
      SubaccountSpotTransferRequest::new(other_pk, Symbol::from_static("SOL"), Decimal::ONE),
      SubaccountSpotTransferRequest
    );
    roundtrip!(
      CreateTwapOrder::new(
        Symbol::from_static("BTC"),
        OrderSide::Bid,
        Decimal::TEN,
        Decimal::ONE,
        3_600
      )
      .with_randomize(true)
      .with_reduce_only(false),
      CreateTwapOrder
    );
    roundtrip!(
      CancelTwapOrder::new(Symbol::from_static("BTC")).with_twap_order_id(TwapId::new(9)),
      CancelTwapOrder
    );
    roundtrip!(
      ClaimLakeReferralCodeRequest::new(pk.clone(), "REF1"),
      ClaimLakeReferralCodeRequest
    );
    roundtrip!(
      LakeDepositRequest::new(pk.clone(), Decimal::TEN),
      LakeDepositRequest
    );
    roundtrip!(
      ClaimLakeManagerRequest::new(pk.clone()),
      ClaimLakeManagerRequest
    );
    roundtrip!(
      LakeWithdrawRequest::new(pk.clone(), Decimal::TEN),
      LakeWithdrawRequest
    );
    roundtrip!(
      UpdateLakeDepositCapRequest::new(pk.clone(), Decimal::from(500_u32)),
      UpdateLakeDepositCapRequest
    );
    roundtrip!(
      LakeWhitelistRequest::new(pk.clone(), ThinVec::empty()),
      LakeWhitelistRequest
    );
    roundtrip!(
      LakeMaxLeverageRequest::new(pk, Symbol::from_static("BTC")).with_max_leverage(10),
      LakeMaxLeverageRequest
    );

    // Read models decode + serialize roundtrip.
    let api_key: ApiKeyInfo =
      serde_json::from_str(r#"{"api_key":"k1","label":"bot","tier":1,"created_at":100}"#).unwrap();
    roundtrip!(api_key, ApiKeyInfo);
    let funding_item: AccountFundingHistoryItem = serde_json::from_str(
      r#"{"symbol":"BTC","side":"bid","amount":"1","payout":"0.5","rate":"0.0001","created_at":100}"#,
    )
    .unwrap();
    roundtrip!(funding_item, AccountFundingHistoryItem);
    let eq_pt: EquityHistoryPoint =
      serde_json::from_str(r#"{"account_equity":"1000","pnl":"50","timestamp":100}"#).unwrap();
    roundtrip!(eq_pt, EquityHistoryPoint);
    let bal_item: BalanceHistoryItem = serde_json::from_str(
      r#"{"amount":"100","balance":"1100","event_type":"deposit","created_at":100}"#,
    )
    .unwrap();
    roundtrip!(bal_item, BalanceHistoryItem);
    let loan_info: AccountLoanInfo = serde_json::from_str(
      r#"{"borrowed":"10","pending_interest":"0.1","collateral_utilization":"0.2","total_interest_earned":"1.5","total_interest_paid":"0.3","spot_balances":[{"symbol":"SOL","amount":"10","ltv_ratio":"0.8","market_value":"1000","collateral_value":"800"}],"updated_at":100}"#,
    )
    .unwrap();
    roundtrip!(loan_info, AccountLoanInfo);
    let spot_bal: SpotBalanceItem =
      serde_json::from_str(r#"{"symbol":"SOL","total":"10","available":"8","locked":"2"}"#)
        .unwrap();
    roundtrip!(spot_bal, SpotBalanceItem);
    let spot_xfer: SpotTransferHistoryItem = serde_json::from_str(
      r#"{"symbol":"SOL","amount":"1","status":"confirmed","created_at":100}"#,
    )
    .unwrap();
    roundtrip!(spot_xfer, SpotTransferHistoryItem);
    let sub_info: SubaccountInfo = serde_json::from_str(
      r#"{"subaccount":"9Kh7rsNVMPLoEtw7ztX3p26Qomfdca14xdR1oQKMqEbu","balance":"100","fee_level":1,"created_at":100}"#,
    )
    .unwrap();
    roundtrip!(sub_info, SubaccountInfo);
    let notif: NotificationItem = serde_json::from_str(
      r#"{"id":1,"title":"Fill","message":"Order filled","read":false,"created_at":100}"#,
    )
    .unwrap();
    roundtrip!(notif, NotificationItem);
    let timeline: OrderStrategyTimelineEvent = serde_json::from_str(
      r#"{"kind":"order","order_id":99,"order_status":"filled","order_type":"market","price":"66012","amount":"0.01","created_at":"2026-10-20T09:14:02Z"}"#,
    )
    .unwrap();
    roundtrip!(timeline, OrderStrategyTimelineEvent);
    let print_order: PrintOrder = serde_json::from_str(
      r#"{"order_id":1,"symbol":"BTC","side":"bid","amount":"100","target_price":"95000","leverage":5,"premium_earned":"12.5","status":"active","created_at":100,"updated_at":200}"#,
    )
    .unwrap();
    roundtrip!(print_order, PrintOrder);

    // Strict-serde rejects unknown fields on REST structs.
    let unknown_field_res = serde_json::from_str::<UpdateAutoLendingRequest>(
      r#"{"auto_lend_disabled":true,"unexpected_key":1}"#,
    );
    #[cfg(feature = "strict-serde")]
    assert!(unknown_field_res.is_err());
    #[cfg(not(feature = "strict-serde"))]
    assert!(unknown_field_res.unwrap().auto_lend_disabled());
  }
}
