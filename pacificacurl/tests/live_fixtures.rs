//! Offline wire-fixture regression tests verifying real Pacifica mainnet and testnet JSON
//! responses decode cleanly through [`HttpOperation::decode`] (including under `strict-serde`).

#![cfg(all(feature = "std", feature = "serde"))]

use pacificacurl_proto::{
  HttpOperation, SerdeJson,
  http::{
    account::{
      GetAccountFundingHistory, GetAccountInfo, GetAccountLoanInfo, GetAccountSettings,
      GetBalanceHistory, GetEquityHistory, GetLakeList, GetPositions,
    },
    market::{
      GetFeeLevels, GetLoanPool, GetSpotAssets, GetSpotBridgeInfo, GetSpotBridgeParameters,
    },
    trading::{
      GetAccountTrades, GetOpenOrderStrategies, GetOpenOrders, GetOrderHistory,
      GetOrderHistoryById, GetTwapRecordsHistory,
    },
  },
};
use pacificacurl_types::{BalanceEventType, OrderId, SolanaPubkey, Symbol};

const SAMPLE_ACCOUNT: &str = "CHGzLSuR3Fxu6hnuq2HT3D4WS1jYzRtiazbXCfNT2kCh";

#[test]
fn live_market_and_bridge_fixtures_decode() {
  let codec = SerdeJson;

  let fees = GetFeeLevels::new()
    .decode(200, include_bytes!("fixtures/info_fees.json"), &codec)
    .expect("decode info_fees fixture");
  assert!(!fees.is_empty());
  assert_eq!(fees[0].level(), 0);

  let pool = GetLoanPool::new()
    .decode(200, include_bytes!("fixtures/loan_pool.json"), &codec)
    .expect("decode loan_pool fixture");
  assert!(pool.updated_at().as_millis() > 0);

  let spot_assets = GetSpotAssets::new()
    .decode(200, include_bytes!("fixtures/spot_assets.json"), &codec)
    .expect("decode spot_assets fixture");
  assert!(!spot_assets.is_empty());
  assert_eq!(spot_assets[0].symbol(), "SOL");

  let bridge_info = GetSpotBridgeInfo::new()
    .decode(
      200,
      include_bytes!("fixtures/spot_bridge_info.json"),
      &codec,
    )
    .expect("decode spot_bridge_info fixture");
  assert!(bridge_info.len() >= 2);
  assert!(bridge_info.iter().any(|b| b.mint().is_none()));
  assert!(bridge_info.iter().any(|b| b.mint().is_some()));

  let bridge_params = GetSpotBridgeParameters::new(Symbol::from_static("SOL"))
    .decode(
      200,
      include_bytes!("fixtures/spot_bridge_parameters.json"),
      &codec,
    )
    .expect("decode spot_bridge_parameters fixture");
  assert_eq!(bridge_params.symbol(), "SOL");
  assert_eq!(bridge_params.decimals(), 9);
}

#[test]
fn live_lake_and_account_fixtures_decode() {
  let codec = SerdeJson;
  let account = SolanaPubkey::try_new(SAMPLE_ACCOUNT).unwrap();

  let lakes = GetLakeList::new()
    .decode(200, include_bytes!("fixtures/lake_list.json"), &codec)
    .expect("decode lake_list fixture");
  assert_eq!(lakes.lakes().len(), 3);
  assert!(lakes.lakes().iter().any(|l| l.creator().starts_with("0x")));
  assert!(lakes.lakes().iter().any(|l| {
    l.config()
      .and_then(|c| c.withdrawal_notify_period_hours())
      .is_some()
  }));
  assert!(
    lakes
      .lakes()
      .iter()
      .any(|l| { l.config().and_then(|c| c.deposit_min_duration_ms()) == Some(-1_000) })
  );

  let acct = GetAccountInfo::new(account.clone())
    .with_full(true)
    .decode(200, include_bytes!("fixtures/account_full.json"), &codec)
    .expect("decode account_full fixture");
  assert!(acct.maker_fee().is_some());
  assert!(acct.print_order_equity().is_some());
  assert!(acct.total_account_equity().is_some());

  let settings = GetAccountSettings::new(account.clone())
    .decode(
      200,
      include_bytes!("fixtures/account_settings.json"),
      &codec,
    )
    .expect("decode account_settings fixture");
  assert!(!settings.margin_settings().is_empty());

  let positions = GetPositions::new(account.clone())
    .decode(200, include_bytes!("fixtures/positions.json"), &codec)
    .expect("decode positions fixture");
  assert!(positions.last_order_id().is_some());
  let pos_rows = positions.data().expect("positions data");
  assert!(!pos_rows.is_empty());
  assert!(pos_rows[0].id().is_some());
  assert!(pos_rows[0].realized_pnl().is_some());
  assert!(pos_rows[0].last_id().is_some());

  let funding = GetAccountFundingHistory::new(account.clone())
    .decode(200, include_bytes!("fixtures/funding_history.json"), &codec)
    .expect("decode funding_history fixture");
  assert_eq!(funding.has_more(), Some(true));
  assert!(
    funding.data().expect("funding data")[0]
      .history_id()
      .is_some()
  );

  let portfolio = GetEquityHistory::new(account.clone(), "7d")
    .decode(200, include_bytes!("fixtures/portfolio_7d.json"), &codec)
    .expect("decode portfolio_7d fixture");
  assert!(!portfolio.is_empty());
  assert!(portfolio[0].print_order_equity().is_some());
  assert!(portfolio[0].spot_equity().is_some());

  let balance_hist = GetBalanceHistory::new(account.clone())
    .with_include_trades(true)
    .decode(200, include_bytes!("fixtures/balance_history.json"), &codec)
    .expect("decode balance_history fixture");
  let rows = balance_hist.data().expect("balance_history data");
  assert_eq!(rows.len(), 3);
  assert_eq!(rows[0].event_type(), &BalanceEventType::BackstopLiquidation);
  assert_eq!(rows[1].event_type(), &BalanceEventType::Funding);
  assert_eq!(rows[2].event_type(), &BalanceEventType::LoanInterestPayout);

  let loan = GetAccountLoanInfo::new(account)
    .decode(200, include_bytes!("fixtures/account_loan.json"), &codec)
    .expect("decode account_loan fixture");
  assert!(!loan.spot_balances().is_empty());
}

#[test]
fn live_trading_fixtures_decode() {
  let codec = SerdeJson;
  let account = SolanaPubkey::try_new(SAMPLE_ACCOUNT).unwrap();

  let open_orders = GetOpenOrders::new(account.clone())
    .decode(200, include_bytes!("fixtures/open_orders.json"), &codec)
    .expect("decode open_orders fixture");
  assert!(open_orders.last_order_id().is_some());
  let oo = open_orders.data().expect("open_orders data");
  assert!(!oo.is_empty());
  assert!(oo[0].instrument_type().is_some());

  let order_hist = GetOrderHistory::new(account.clone())
    .decode(200, include_bytes!("fixtures/order_history.json"), &codec)
    .expect("decode order_history fixture");
  assert_eq!(order_hist.has_more(), Some(true));
  let oh = order_hist.data().expect("order_history data");
  assert!(!oh.is_empty());
  assert!(oh[0].instrument_type().is_some());

  let order_events = GetOrderHistoryById::new(OrderId::new(14_742_304_729))
    .decode(
      200,
      include_bytes!("fixtures/order_history_by_id.json"),
      &codec,
    )
    .expect("decode order_history_by_id fixture");
  assert_eq!(order_events.len(), 2);

  let trades = GetAccountTrades::new(account.clone())
    .decode(200, include_bytes!("fixtures/account_trades.json"), &codec)
    .expect("decode account_trades fixture");
  assert_eq!(trades.has_more(), Some(true));
  assert!(!trades.data().expect("account_trades data").is_empty());

  let strategies = GetOpenOrderStrategies::new(account.clone())
    .decode(
      200,
      include_bytes!("fixtures/open_order_strategies.json"),
      &codec,
    )
    .expect("decode open_order_strategies fixture");
  assert!(strategies.strategies().is_empty());
  assert!(!strategies.has_more());

  let twap_hist = GetTwapRecordsHistory::new(account)
    .decode(
      200,
      include_bytes!("fixtures/twap_records_history.json"),
      &codec,
    )
    .expect("decode twap_records_history fixture");
  let page = twap_hist.data().expect("twap_records_history data");
  assert!(page.records().is_empty());
  assert!(!page.has_more());
}
