//! Live Pacifica wire-contract integration tests (`strict-serde` + real REST and WebSocket
//! endpoints).
//!
//! All tests in this file are `#[ignore]` so offline CI stays fast and deterministic.
//! - Tier 0 (`tier0_*`) requires zero secrets and runs via `.github/workflows/live-public.yml`
//!   against both Pacifica Testnet and Mainnet.

#![cfg(all(
  feature = "std",
  feature = "ureq",
  feature = "tungstenite",
  feature = "serde"
))]

use std::{
  collections::BTreeSet,
  thread,
  time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(feature = "reqwest")]
use pacificacurl::ReqwestHttpClient;
#[cfg(feature = "tokio-tungstenite")]
use pacificacurl::TokioTungsteniteWsClient;
use pacificacurl::{
  HttpClientError, TungsteniteWsClient, UreqHttpClient, WsClientOptions,
  http::parse_rate_limit_headers,
  proto::{
    BookApplyOutcome, DecodeError, EndpointOptions, Environment, HttpOperation, L2BookState,
    WsSessionEvent,
    http::{
      account::{
        GetAccountFundingHistory, GetAccountInfo, GetAccountLoanInfo, GetAccountSettings,
        GetBalanceHistory, GetBuilderApprovals, GetEquityHistory, GetLakeList, GetPositions,
      },
      market::{
        GetFeeLevels, GetFundingRateHistory, GetKlines, GetLoanPool, GetMarkKlines, GetMarketInfo,
        GetOrderBook, GetPrices, GetPublicTrades, GetSpotAssets, GetSpotBridgeInfo,
        GetSpotBridgeParameters,
      },
      trading::{
        GetAccountTrades, GetOpenOrderStrategies, GetOpenOrders, GetOpenTwapOrders,
        GetOrderHistory, GetOrderHistoryById, GetOrderStrategyById, GetOrderStrategyTimeline,
        GetTwapRecordsHistory,
      },
    },
    network::{HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS, STANDARD_OP_COST_DECI_CREDITS},
  },
  transport::{HttpClientOptions, WsConnectOptions, http_types::HeaderMap},
  types::{
    CandleInterval, Decimal, OrderId, SolanaPubkey, StrategyId, Symbol, TimestampMs,
    solana::PACIFICA_VAULT,
    ws::{
      WsBookSubscription, WsCandleSubscription, WsMessage, WsSubscribeSource, WsSymbolSubscription,
    },
  },
};

/// Published Pacifica REST unidentified-IP rate limit: 100.0 credits (`1,000` deci-credits) per
/// 60 seconds (`pacificacurl_proto::network::DEFAULT_UNIDENTIFIED_QUOTA_DECI_CREDITS = 1_000`,
/// `DEFAULT_RATE_LIMIT_WINDOW_MS = 60_000`; observed live as `ratelimit-policy: "credits";q=1000;w=60`).
/// Standard GETs cost `1.0` credit (`10` deci-credits); heavy history GETs cost up to `12.0`
/// credits (`120` deci-credits) without an API key.
/// Source: https://docs.pacifica.fi/api-documentation/api/rate-limits
///
/// Half of the published limit is `500` deci-credits per `60,000` ms (`120` ms per deci-credit).
/// Sleeping `125` ms per deci-credit caps throughput at `480` deci-credits / 60 s (`<= 48%` of the
/// published limit), and `pace_after_headers` additionally yields if server `ratelimit` telemetry
/// drops below `200` deci-credits remaining.
const PACE_MS_PER_DECI_CREDIT: u64 = 125;

/// Minimum remaining deci-credits buffer before waiting for the server's `ratelimit` reset window.
const MIN_REMAINING_DECI_CREDITS: u64 = 200;

fn pace(deci_credits: u64) {
  thread::sleep(Duration::from_millis(
    deci_credits.max(1).saturating_mul(PACE_MS_PER_DECI_CREDIT),
  ));
}

fn pace_after_headers(deci_credits: u64, headers: Option<&HeaderMap>) {
  if let Some(hdrs) = headers {
    let rl = parse_rate_limit_headers(hdrs);
    if let (Some(rem), Some(reset_secs)) = (rl.remaining(), rl.reset_secs())
      && rem.get() < MIN_REMAINING_DECI_CREDITS
    {
      let wait = Duration::from_secs(reset_secs.saturating_add(1).min(65));
      eprintln!(
        "rate-limit safety pause: server remaining={rem} deci-credits, sleeping {}s",
        wait.as_secs()
      );
      thread::sleep(wait);
      return;
    }
  }
  pace(deci_credits);
}

fn target_environment() -> Environment {
  match std::env::var("PACIFICACURL_LIVE_ENV")
    .unwrap_or_else(|_| String::from("testnet"))
    .to_ascii_lowercase()
    .as_str()
  {
    "mainnet" => Environment::Mainnet,
    "testnet" => Environment::Testnet,
    other => {
      panic!("unsupported PACIFICACURL_LIVE_ENV={other:?}; expected `testnet` or `mainnet`")
    }
  }
}

fn live_http_options() -> HttpClientOptions {
  HttpClientOptions::new()
    .with_connect_timeout(Duration::from_secs(10))
    .with_timeout(Duration::from_secs(20))
}

fn live_http_client(env: Environment) -> UreqHttpClient {
  UreqHttpClient::from_options(&EndpointOptions::official(env), &live_http_options())
    .expect("official Pacifica ureq client options are valid")
}

fn live_ws_options(env: Environment) -> WsClientOptions {
  WsClientOptions::official(env).with_connect_options(
    WsConnectOptions::new(env.ws_url()).with_connect_timeout(Duration::from_secs(10)),
  )
}

fn now_unix_ms() -> TimestampMs {
  let millis = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .expect("system clock precedes UNIX_EPOCH")
    .as_millis();
  TimestampMs::new(i64::try_from(millis).unwrap_or(i64::MAX))
}

/// Discovers a live active perpetual market symbol from `GetMarketInfo` (preferring `BTC` if
/// listed as a perpetual contract, without assuming any fixed index).
fn pick_active_perp_symbol(client: &UreqHttpClient) -> Symbol {
  let resp = client
    .execute(&GetMarketInfo::new())
    .expect("GET /info failed");
  pace_after_headers(STANDARD_OP_COST_DECI_CREDITS, Some(resp.headers()));
  let markets = resp.into_body();
  assert!(!markets.is_empty(), "GET /info returned empty market list");
  markets
    .iter()
    .find(|m| m.symbol() == "BTC" && !m.is_spot())
    .or_else(|| markets.iter().find(|m| !m.is_spot()))
    .or_else(|| markets.first())
    .expect("GET /info must contain at least one market")
    .symbol()
    .clone()
}

fn format_client_error<E: core::fmt::Display>(err: &HttpClientError<E>) -> String {
  if let HttpClientError::Decode(failed) = err {
    let body = String::from_utf8_lossy(failed.response().body());
    let snippet: String = body.chars().take(240).collect();
    format!("{err} [body={snippet:?}]")
  } else {
    err.to_string()
  }
}

fn record_failure(failures: &mut Vec<String>, label: &str, err: impl core::fmt::Display) {
  let msg = format!("{label}: {err}");
  eprintln!("FAIL {msg}");
  failures.push(msg);
}

fn run_op<Op: HttpOperation>(
  client: &UreqHttpClient,
  op: &Op,
  label: &str,
  deci_credits: u64,
  failures: &mut Vec<String>,
) -> Option<Op::Response> {
  let res = client.execute(op);
  match res {
    Ok(resp) => {
      let headers = resp.headers().clone();
      pace_after_headers(deci_credits, Some(&headers));
      Some(resp.into_body())
    }
    Err(err) => {
      let headers = match &err {
        HttpClientError::Decode(failed) => Some(failed.response().headers().clone()),
        _ => None,
      };
      record_failure(failures, label, format_client_error(&err));
      pace_after_headers(deci_credits, headers.as_ref());
      None
    }
  }
}

fn is_strategy_not_found_404<E>(err: &HttpClientError<E>) -> bool {
  let HttpClientError::Decode(failed) = err else {
    return false;
  };
  if failed.response().status_code() != 404 {
    return false;
  }
  matches!(
    failed.error(),
    DecodeError::Api(api)
      if api.status() == 404 && api.message().eq_ignore_ascii_case("strategy not found")
  )
}

#[test]
#[ignore = "hits live Pacifica REST APIs; run via live-public.yml"]
fn tier0_public_rest_strict_serde() {
  let env = target_environment();
  let client = live_http_client(env);
  let mut failures: Vec<String> = Vec::new();

  // ── 1. Public market data, money market, and spot bridge reads (12 ops) ───
  let active_perp_symbol: Option<Symbol> = run_op(
    &client,
    &GetMarketInfo::new(),
    "GET /info",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  )
  .and_then(|markets| {
    if markets.is_empty() {
      record_failure(&mut failures, "GET /info", "returned empty market list");
      return None;
    }
    markets
      .iter()
      .find(|m| m.symbol() == "BTC" && !m.is_spot())
      .or_else(|| markets.iter().find(|m| !m.is_spot()))
      .or_else(|| markets.first())
      .map(|m| m.symbol().clone())
  });

  if let Some(prices) = run_op(
    &client,
    &GetPrices::new(),
    "GET /info/prices",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  ) && prices.is_empty()
  {
    record_failure(&mut failures, "GET /info/prices", "returned empty list");
  }

  let now_ms = now_unix_ms();
  let start_6h = TimestampMs::new(now_ms.as_millis().saturating_sub(6 * 3_600 * 1_000));

  if let Some(ref sym) = active_perp_symbol {
    if let Some(book) = run_op(
      &client,
      &GetOrderBook::new(sym.clone()).with_agg_level(1),
      "GET /book",
      STANDARD_OP_COST_DECI_CREDITS,
      &mut failures,
    ) && book.symbol() != sym
    {
      record_failure(
        &mut failures,
        "GET /book",
        format!("expected symbol {sym}, got {}", book.symbol()),
      );
    }

    if let Some(trades) = run_op(
      &client,
      &GetPublicTrades::new(sym.clone()),
      "GET /trades",
      STANDARD_OP_COST_DECI_CREDITS,
      &mut failures,
    ) && trades.data().is_none()
    {
      record_failure(&mut failures, "GET /trades", "missing data array");
    }

    let _ = run_op(
      &client,
      &GetKlines::new(sym.clone(), CandleInterval::H1, start_6h).with_end_time(now_ms),
      "GET /kline",
      HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS,
      &mut failures,
    );

    let _ = run_op(
      &client,
      &GetMarkKlines::new(sym.clone(), CandleInterval::H1, start_6h).with_end_time(now_ms),
      "GET /kline/mark",
      HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS,
      &mut failures,
    );

    let _ = run_op(
      &client,
      &GetFundingRateHistory::new(sym.clone()).with_limit(5),
      "GET /funding_rate/history",
      HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS,
      &mut failures,
    );
  } else {
    record_failure(
      &mut failures,
      "GET /book, /trades, /kline, /kline/mark, /funding_rate/history",
      "skipped because GET /info did not return an active market symbol",
    );
  }

  if let Some(fees) = run_op(
    &client,
    &GetFeeLevels::new(),
    "GET /info/fees",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  ) && fees.is_empty()
  {
    record_failure(&mut failures, "GET /info/fees", "returned empty fee table");
  }

  let _ = run_op(
    &client,
    &GetLoanPool::new(),
    "GET /loan_pool",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let spot_assets = run_op(
    &client,
    &GetSpotAssets::new(),
    "GET /spot_assets",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let bridge_symbol = run_op(
    &client,
    &GetSpotBridgeInfo::new(),
    "GET /spot_assets/bridge/info",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  )
  .and_then(|infos| infos.first().map(|b| b.symbol().clone()))
  .or_else(|| {
    spot_assets
      .as_ref()
      .and_then(|assets| assets.first().map(|a| a.symbol().clone()))
  });

  if let Some(sym) = bridge_symbol {
    if let Some(params) = run_op(
      &client,
      &GetSpotBridgeParameters::new(sym.clone()),
      "GET /spot_assets/bridge/parameters/{symbol}",
      STANDARD_OP_COST_DECI_CREDITS,
      &mut failures,
    ) && params.symbol() != &sym
    {
      record_failure(
        &mut failures,
        "GET /spot_assets/bridge/parameters/{symbol}",
        format!("expected symbol {sym}, got {}", params.symbol()),
      );
    }
  } else {
    record_failure(
      &mut failures,
      "GET /spot_assets/bridge/parameters/{symbol}",
      "skipped because neither /spot_assets/bridge/info nor /spot_assets returned a symbol",
    );
  }

  // ── 2. Lake vault discovery (1 op -> dynamic Solana accounts) ─────────────
  let lakes_resp = run_op(
    &client,
    &GetLakeList::new(),
    "GET /lake/list",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let mut primary_account: Option<SolanaPubkey> = None;
  let mut manager_account: Option<SolanaPubkey> = None;
  if let Some(ref resp) = lakes_resp {
    let mut best_equity = Decimal::ZERO;
    for lake in resp.lakes() {
      let Ok(addr) = SolanaPubkey::try_new(lake.address()) else {
        continue;
      };
      if primary_account.is_none() || lake.last_checked_equity() > best_equity {
        best_equity = lake.last_checked_equity();
        primary_account = Some(addr);
        manager_account = lake
          .manager()
          .and_then(|m| SolanaPubkey::try_new(m).ok())
          .or_else(|| SolanaPubkey::try_new(lake.creator()).ok());
      }
    }
  }

  let primary_account = primary_account.unwrap_or_else(|| {
    SolanaPubkey::try_from_static(PACIFICA_VAULT).expect("PACIFICA_VAULT is valid Base58")
  });
  let manager_account = manager_account.unwrap_or_else(|| primary_account.clone());

  // ── 3. Public account-scoped reads (8 ops, zero credentials) ──────────────
  let _ = run_op(
    &client,
    &GetAccountInfo::new(primary_account.clone()).with_full(true),
    "GET /account?full=true",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let _ = run_op(
    &client,
    &GetAccountSettings::new(primary_account.clone()),
    "GET /account/settings",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  if let Some(positions) = run_op(
    &client,
    &GetPositions::new(primary_account.clone()),
    "GET /positions",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  ) && positions.data().is_none()
  {
    record_failure(&mut failures, "GET /positions", "missing data array");
  }

  let _ = run_op(
    &client,
    &GetAccountFundingHistory::new(primary_account.clone()).with_limit(5),
    "GET /funding/history",
    HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS,
    &mut failures,
  );

  let _ = run_op(
    &client,
    &GetEquityHistory::new(primary_account.clone(), "7d").with_limit(10),
    "GET /portfolio",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let _ = run_op(
    &client,
    &GetBalanceHistory::new(primary_account.clone())
      .with_limit(5)
      .with_include_trades(true),
    "GET /account/balance/history",
    HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS,
    &mut failures,
  );

  let _ = run_op(
    &client,
    &GetAccountLoanInfo::new(manager_account.clone()),
    "GET /account/loan",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let _ = run_op(
    &client,
    &GetBuilderApprovals::new(primary_account.clone()),
    "GET /account/builder_codes/approvals",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  // ── 4. Public order, strategy, and TWAP reads (9 ops, zero credentials) ───
  let open_orders = run_op(
    &client,
    &GetOpenOrders::new(primary_account.clone()),
    "GET /orders",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let order_history = run_op(
    &client,
    &GetOrderHistory::new(primary_account.clone()).with_limit(5),
    "GET /orders/history",
    HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS,
    &mut failures,
  );

  let mut discovered_order_id = order_history
    .as_ref()
    .and_then(|env_resp| env_resp.data())
    .and_then(|rows| rows.first().map(|r| r.order_id()))
    .or_else(|| {
      open_orders
        .as_ref()
        .and_then(|env_resp| env_resp.data())
        .and_then(|rows| rows.first().map(|r| r.order_id()))
    });

  if discovered_order_id.is_none()
    && manager_account != primary_account
    && let Some(mgr_hist) = run_op(
      &client,
      &GetOrderHistory::new(manager_account.clone()).with_limit(5),
      "GET /orders/history (manager)",
      HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS,
      &mut failures,
    )
  {
    discovered_order_id = mgr_hist
      .data()
      .and_then(|rows| rows.first().map(|r| r.order_id()));
  }

  let lookup_order_id = discovered_order_id.unwrap_or(OrderId::new(1));
  let _ = run_op(
    &client,
    &GetOrderHistoryById::new(lookup_order_id),
    "GET /orders/history_by_id",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let _ = run_op(
    &client,
    &GetAccountTrades::new(primary_account.clone()).with_limit(5),
    "GET /trades/history",
    HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS,
    &mut failures,
  );

  let strategies_page = run_op(
    &client,
    &GetOpenOrderStrategies::new(primary_account.clone()).with_limit(5),
    "GET /order_strategies",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let discovered_strategy_id = strategies_page
    .as_ref()
    .and_then(|page| page.strategies().first().map(|s| s.strategy_id().clone()));
  let lookup_strategy_id = discovered_strategy_id.clone().unwrap_or_else(|| {
    StrategyId::try_new_uuid("00000000-0000-0000-0000-000000000000")
      .expect("nil UUID is valid StrategyId")
  });

  // When the dynamically discovered account has no active order strategy, querying the nil UUID
  // probes the real `/order_strategies/{strategy_id}?account=...` route and accepts Pacifica's
  // documented HTTP 404 structured error:
  // `{"success":false,"data":null,"error":"strategy not found","code":404,"error_id":"unspecified"}`.
  match client.execute(&GetOrderStrategyById::new(
    lookup_strategy_id.clone(),
    primary_account.clone(),
  )) {
    Ok(resp) => {
      let headers = resp.headers().clone();
      let strat = resp.into_body();
      if strat.strategy_id() != &lookup_strategy_id {
        record_failure(
          &mut failures,
          "GET /order_strategies/{strategy_id}",
          format!(
            "expected strategy_id {}, got {}",
            lookup_strategy_id,
            strat.strategy_id()
          ),
        );
      }
      pace_after_headers(STANDARD_OP_COST_DECI_CREDITS, Some(&headers));
    }
    Err(err) if discovered_strategy_id.is_none() && is_strategy_not_found_404(&err) => {
      let headers = match &err {
        HttpClientError::Decode(failed) => Some(failed.response().headers().clone()),
        _ => None,
      };
      eprintln!(
        "note: GET /order_strategies/{{strategy_id}} on {env} with fallback nil UUID returned \
         expected HTTP 404: strategy not found"
      );
      pace_after_headers(STANDARD_OP_COST_DECI_CREDITS, headers.as_ref());
    }
    Err(err) => {
      let headers = match &err {
        HttpClientError::Decode(failed) => Some(failed.response().headers().clone()),
        _ => None,
      };
      record_failure(
        &mut failures,
        "GET /order_strategies/{strategy_id}",
        format_client_error(&err),
      );
      pace_after_headers(STANDARD_OP_COST_DECI_CREDITS, headers.as_ref());
    }
  }

  // Same documented HTTP 404 handling for `/order_strategies/{strategy_id}/timeline?account=...`
  // when no live open strategy was discovered on the queried account.
  match client.execute(&GetOrderStrategyTimeline::new(
    lookup_strategy_id,
    primary_account.clone(),
  )) {
    Ok(resp) => {
      let headers = resp.headers().clone();
      let _ = resp.into_body();
      pace_after_headers(STANDARD_OP_COST_DECI_CREDITS, Some(&headers));
    }
    Err(err) if discovered_strategy_id.is_none() && is_strategy_not_found_404(&err) => {
      let headers = match &err {
        HttpClientError::Decode(failed) => Some(failed.response().headers().clone()),
        _ => None,
      };
      eprintln!(
        "note: GET /order_strategies/{{strategy_id}}/timeline on {env} with fallback nil UUID \
         returned expected HTTP 404: strategy not found"
      );
      pace_after_headers(STANDARD_OP_COST_DECI_CREDITS, headers.as_ref());
    }
    Err(err) => {
      let headers = match &err {
        HttpClientError::Decode(failed) => Some(failed.response().headers().clone()),
        _ => None,
      };
      record_failure(
        &mut failures,
        "GET /order_strategies/{strategy_id}/timeline",
        format_client_error(&err),
      );
      pace_after_headers(STANDARD_OP_COST_DECI_CREDITS, headers.as_ref());
    }
  }

  let _ = run_op(
    &client,
    &GetOpenTwapOrders::new(primary_account.clone()),
    "GET /orders/twap",
    STANDARD_OP_COST_DECI_CREDITS,
    &mut failures,
  );

  let _ = run_op(
    &client,
    &GetTwapRecordsHistory::new(primary_account).with_limit(5),
    "GET /twaps/history",
    HEAVY_GET_UNIDENTIFIED_COST_DECI_CREDITS,
    &mut failures,
  );

  assert!(
    failures.is_empty(),
    "Tier 0 public REST failures on {env} ({}):\n  - {}",
    failures.len(),
    failures.join("\n  - ")
  );
}

#[cfg(feature = "reqwest")]
#[tokio::test]
#[ignore = "hits live Pacifica REST API via reqwest; run via live-public.yml"]
async fn tier0_public_rest_strict_serde_async() {
  let env = target_environment();
  let client =
    ReqwestHttpClient::from_options(&EndpointOptions::official(env), &live_http_options())
      .expect("official Pacifica reqwest client options are valid");

  let info_resp = client
    .execute(&GetMarketInfo::new())
    .await
    .expect("async GET /info failed under strict-serde");
  let rl = parse_rate_limit_headers(info_resp.headers());
  eprintln!(
    "async GET /info on {env}: markets={} ratelimit={rl:?}",
    info_resp.body().len()
  );
  assert!(!info_resp.body().is_empty(), "async GET /info is empty");
  tokio::time::sleep(Duration::from_millis(
    STANDARD_OP_COST_DECI_CREDITS.saturating_mul(PACE_MS_PER_DECI_CREDIT),
  ))
  .await;

  let prices_resp = client
    .execute(&GetPrices::new())
    .await
    .expect("async GET /info/prices failed under strict-serde");
  assert!(
    !prices_resp.body().is_empty(),
    "async GET /info/prices is empty"
  );
  tokio::time::sleep(Duration::from_millis(
    STANDARD_OP_COST_DECI_CREDITS.saturating_mul(PACE_MS_PER_DECI_CREDIT),
  ))
  .await;

  let fees_resp = client
    .execute(&GetFeeLevels::new())
    .await
    .expect("async GET /info/fees failed under strict-serde");
  assert!(
    !fees_resp.body().is_empty(),
    "async GET /info/fees is empty"
  );
  tokio::time::sleep(Duration::from_millis(
    STANDARD_OP_COST_DECI_CREDITS.saturating_mul(PACE_MS_PER_DECI_CREDIT),
  ))
  .await;

  let pool_resp = client
    .execute(&GetLoanPool::new())
    .await
    .expect("async GET /loan_pool failed under strict-serde");
  assert!(
    pool_resp.body().updated_at().as_millis() > 0,
    "async GET /loan_pool updated_at is zero"
  );
}

#[test]
#[ignore = "hits live Pacifica WebSocket API via tungstenite; run via live-public.yml"]
fn tier0_public_ws_sync_strict_serde() {
  let env = target_environment();
  let http = live_http_client(env);
  let active_sym = pick_active_perp_symbol(&http);

  let mut ws =
    TungsteniteWsClient::connect_default(&live_ws_options(env)).expect("sync WS connect failed");

  let prices_sub = WsSubscribeSource::Prices;
  let book_sub =
    WsSubscribeSource::Book(WsBookSubscription::new(active_sym.clone()).with_agg_level(1));
  let bbo_sub = WsSubscribeSource::Bbo(WsSymbolSubscription::new(active_sym.clone()));
  let trades_sub = WsSubscribeSource::Trades(WsSymbolSubscription::new(active_sym.clone()));
  let candle_sub = WsSubscribeSource::Candle(WsCandleSubscription::new(
    active_sym.clone(),
    CandleInterval::M1,
  ));
  let mark_candle_sub = WsSubscribeSource::MarkPriceCandle(WsCandleSubscription::new(
    active_sym.clone(),
    CandleInterval::M1,
  ));

  assert!(ws.subscribe(prices_sub).expect("subscribe prices"));
  assert!(ws.subscribe(book_sub).expect("subscribe book"));
  assert!(ws.subscribe(bbo_sub.clone()).expect("subscribe bbo"));
  assert!(ws.subscribe(trades_sub).expect("subscribe trades"));
  assert!(ws.subscribe(candle_sub).expect("subscribe candle"));
  assert!(
    ws.subscribe(mark_candle_sub)
      .expect("subscribe mark_price_candle")
  );

  let mut confirmed: BTreeSet<&'static str> = BTreeSet::new();
  let mut saw_prices = false;
  let mut saw_book = false;
  let mut book_state = L2BookState::new(active_sym.clone());

  let deadline = Instant::now() + Duration::from_secs(25);
  while Instant::now() < deadline && (confirmed.len() < 6 || !saw_prices || !saw_book) {
    match ws
      .next_event(Some(Duration::from_secs(5)))
      .expect("sync WS decode failed under strict-serde")
    {
      Some(WsSessionEvent::Subscribed(src)) => {
        confirmed.insert(src.source_name());
      }
      Some(WsSessionEvent::Push(msg)) => match *msg {
        WsMessage::Prices(rows) => {
          assert!(!rows.is_empty(), "WS prices frame returned empty list");
          saw_prices = true;
        }
        WsMessage::Book(book) => {
          let outcome = book_state.apply_snapshot(&book);
          assert!(
            matches!(
              outcome,
              BookApplyOutcome::AppliedSnapshot | BookApplyOutcome::IgnoredStale
            ),
            "unexpected book apply outcome for {active_sym}: {outcome:?}"
          );
          saw_book = true;
        }
        WsMessage::Bbo(_)
        | WsMessage::Trades(_)
        | WsMessage::Candle(_)
        | WsMessage::MarkCandle(_) => {}
        other => {
          eprintln!(
            "note: observed additional WS message: {:?}",
            other.channel_name()
          );
        }
      },
      Some(_) | None => {}
    }
  }

  for expected in [
    "prices",
    "book",
    "bbo",
    "trades",
    "candle",
    "mark_price_candle",
  ] {
    assert!(
      confirmed.contains(expected),
      "missing sync WS subscribe ACK for `{expected}` on {env}; confirmed={confirmed:?}"
    );
  }
  assert!(saw_prices, "did not receive live WS prices push on {env}");
  assert!(saw_book, "did not receive live WS book push on {env}");

  assert!(ws.unsubscribe(&bbo_sub).expect("unsubscribe bbo"));
  let unsub_deadline = Instant::now() + Duration::from_secs(10);
  let mut saw_unsub = false;
  while Instant::now() < unsub_deadline && !saw_unsub {
    match ws
      .next_event(Some(Duration::from_secs(5)))
      .expect("sync WS decode failed awaiting unsubscribe ACK")
    {
      Some(WsSessionEvent::Unsubscribed(src)) if src == bbo_sub => {
        saw_unsub = true;
      }
      Some(_) | None => {}
    }
  }
  assert!(
    saw_unsub,
    "did not receive sync WS unsubscribe ACK on {env}"
  );

  ws.close().expect("sync WS close failed");
}

#[cfg(feature = "tokio-tungstenite")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "hits live Pacifica WebSocket API via tokio-tungstenite; run via live-public.yml"]
async fn tier0_public_ws_async_strict_serde() {
  let env = target_environment();
  let http = live_http_client(env);
  let active_sym = pick_active_perp_symbol(&http);

  let mut ws = TokioTungsteniteWsClient::connect_default(&live_ws_options(env))
    .await
    .expect("async WS connect failed");

  let prices_sub = WsSubscribeSource::Prices;
  let book_sub =
    WsSubscribeSource::Book(WsBookSubscription::new(active_sym.clone()).with_agg_level(1));
  assert!(
    ws.subscribe(prices_sub)
      .await
      .expect("async subscribe prices")
  );
  assert!(
    ws.subscribe(book_sub.clone())
      .await
      .expect("async subscribe book")
  );

  let mut confirmed: BTreeSet<&'static str> = BTreeSet::new();
  let mut saw_push = false;
  let deadline = Instant::now() + Duration::from_secs(20);
  while Instant::now() < deadline && (confirmed.len() < 2 || !saw_push) {
    match tokio::time::timeout(Duration::from_secs(5), ws.next_event()).await {
      Ok(Ok(WsSessionEvent::Subscribed(src))) => {
        confirmed.insert(src.source_name());
      }
      Ok(Ok(WsSessionEvent::Push(msg))) => match *msg {
        WsMessage::Prices(rows) => {
          assert!(
            !rows.is_empty(),
            "async WS prices frame returned empty list"
          );
          saw_push = true;
        }
        WsMessage::Book(book) => {
          assert_eq!(book.symbol(), &active_sym);
          saw_push = true;
        }
        _ => {}
      },
      Ok(Ok(_)) => {}
      Ok(Err(err)) => panic!("async WS decode/transport failed under strict-serde: {err}"),
      Err(_) => {}
    }
  }

  for expected in ["prices", "book"] {
    assert!(
      confirmed.contains(expected),
      "missing async WS subscribe ACK for `{expected}` on {env}; confirmed={confirmed:?}"
    );
  }
  assert!(
    saw_push,
    "did not receive live async WS prices/book push on {env}"
  );

  assert!(
    ws.unsubscribe(&book_sub)
      .await
      .expect("async unsubscribe book")
  );
  let unsub_deadline = Instant::now() + Duration::from_secs(10);
  let mut saw_unsub = false;
  while Instant::now() < unsub_deadline && !saw_unsub {
    match tokio::time::timeout(Duration::from_secs(5), ws.next_event()).await {
      Ok(Ok(WsSessionEvent::Unsubscribed(src))) if src == book_sub => {
        saw_unsub = true;
      }
      Ok(Ok(_)) => {}
      Ok(Err(err)) => panic!("async WS failed awaiting unsubscribe ACK: {err}"),
      Err(_) => {}
    }
  }
  assert!(
    saw_unsub,
    "did not receive async WS unsubscribe ACK on {env}"
  );

  ws.close().await.expect("async WS close failed");
}
