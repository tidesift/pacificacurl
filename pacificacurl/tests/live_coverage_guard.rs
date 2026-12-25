//! Offline regression guard verifying every concrete `HttpOperation` in `pacificacurl-proto` is
//! classified into exactly one of three disjoint buckets — called live without an account
//! (`LIVE_PUBLIC_READ_OPS`), requires an account or signature (`ACCOUNT_REQUIRED_OPS`), or
//! explicitly excluded with a non-empty reason (`EXCLUDED_OPS`) — and that `tests/live_wire.rs`
//! references every live read and never calls account-requiring or excluded operations.

#![cfg(all(feature = "std", not(miri)))]

use std::{
  collections::{BTreeMap, BTreeSet},
  fs,
  path::{Path, PathBuf},
};

/// Public read operations exercised in `tests/live_wire.rs` (`tier0_public_rest_strict_serde` and
/// `pick_active_perp_symbol`) without any account credentials or signing keys.
const LIVE_PUBLIC_READ_OPS: &[&str] = &[
  "GetAccountFundingHistory",
  "GetAccountInfo",
  "GetAccountLoanInfo",
  "GetAccountSettings",
  "GetAccountTrades",
  "GetBalanceHistory",
  "GetBuilderApprovals",
  "GetEquityHistory",
  "GetFeeLevels",
  "GetFundingRateHistory",
  "GetKlines",
  "GetLakeList",
  "GetLoanPool",
  "GetMarkKlines",
  "GetMarketInfo",
  "GetOpenOrderStrategies",
  "GetOpenOrders",
  "GetOpenTwapOrders",
  "GetOrderBook",
  "GetOrderHistory",
  "GetOrderHistoryById",
  "GetOrderStrategyById",
  "GetOrderStrategyTimeline",
  "GetPositions",
  "GetPrices",
  "GetPublicTrades",
  "GetSpotAssets",
  "GetSpotBridgeInfo",
  "GetSpotBridgeParameters",
  "GetTwapRecordsHistory",
];

/// Read operations that require an authenticated account / Solana Ed25519 signature.
///
/// - `GetSubaccountList`: Pacifica serves subaccount listing as a signed
///   `POST /api/v1/account/subaccount/list` requiring an Ed25519 signature (`GET` returns HTTP
///   404 `{"success":false,"data":null,"error":"Not found","code":404,"error_id":"unspecified"}`
///   on both Mainnet and Testnet).
/// - `PostListApiKeys`: signed `POST /api/v1/account/api_keys` (`type: "list_api_keys"`).
/// - `PostTwoFactorStatus`: signed `POST /api/v1/account/2fa/status` (`type: "two_factor_status"`).
const ACCOUNT_REQUIRED_OPS: &[&str] = &[
  "GetSubaccountList",
  "PostListApiKeys",
  "PostTwoFactorStatus",
];

/// Mutating signed operations intentionally excluded from `tests/live_wire.rs`, each with a
/// non-empty reason.
const EXCLUDED_OPS: &[(&str, &str)] = &[
  (
    "PostAddLakeBlacklist",
    "mutating signed POST /lake/add_blacklist: modifies Lake vault blacklist",
  ),
  (
    "PostAddLakeMaxLeverage",
    "mutating signed POST /lake/add_max_leverage: modifies Lake vault leverage cap",
  ),
  (
    "PostAddLakeWhitelist",
    "mutating signed POST /lake/add_whitelist: modifies Lake vault whitelist",
  ),
  (
    "PostApproveBuilderCode",
    "mutating signed POST /account/builder_codes/approve: mutates account builder approvals",
  ),
  (
    "PostBatchOrders",
    "mutating signed POST /orders/batch: places or cancels live orders",
  ),
  (
    "PostBindAgentWallet",
    "mutating signed POST /agent/bind: binds delegated trading wallet",
  ),
  (
    "PostCancelAllOrders",
    "mutating signed POST /orders/cancel_all: cancels live orders",
  ),
  (
    "PostCancelOrder",
    "mutating signed POST /orders/cancel: cancels a live order",
  ),
  (
    "PostCancelOrderStrategy",
    "mutating signed POST /order_strategies/cancel: cancels a live order strategy",
  ),
  (
    "PostCancelStopOrder",
    "mutating signed POST /orders/stop/cancel: cancels a live stop order",
  ),
  (
    "PostCancelTwapOrder",
    "mutating signed POST /orders/twap/cancel: cancels a live TWAP order",
  ),
  (
    "PostClaimLakeManager",
    "mutating signed POST /lake/claim_manager: claims Lake vault manager authority",
  ),
  (
    "PostClaimLakeReferralCode",
    "mutating signed POST /lake/claim_referral_code: claims Lake vault referral code",
  ),
  (
    "PostCreateApiKey",
    "mutating signed POST /account/api_keys/create: creates a new API config key",
  ),
  (
    "PostCreateLake",
    "mutating signed POST /lake/create: creates a new Lake vault",
  ),
  (
    "PostCreateLimitOrder",
    "mutating signed POST /orders/create: places a live limit order",
  ),
  (
    "PostCreateMarketOrder",
    "mutating signed POST /orders/create_market: executes a live market order",
  ),
  (
    "PostCreateOrderStrategy",
    "mutating signed POST /order_strategies/create: creates a live order strategy",
  ),
  (
    "PostCreatePrintOrder",
    "mutating signed POST /print/create: commits collateral to a Print order",
  ),
  (
    "PostCreateStopOrder",
    "mutating signed POST /orders/stop/create: places a live stop order",
  ),
  (
    "PostCreateSubaccount",
    "mutating dual-signed POST /account/subaccount/create: creates and links a subaccount",
  ),
  (
    "PostCreateTwapOrder",
    "mutating signed POST /orders/twap/create: creates a live TWAP order",
  ),
  (
    "PostEditOrder",
    "mutating signed POST /orders/edit: cancel-replaces a live resting order",
  ),
  (
    "PostEditOrderStrategy",
    "mutating signed POST /order_strategies/edit: modifies a live order strategy",
  ),
  (
    "PostLakeDeposit",
    "mutating signed POST /lake/deposit: deposits USDC into a Lake vault",
  ),
  (
    "PostLakeWithdraw",
    "mutating signed POST /lake/withdraw: withdraws USDC from a Lake vault",
  ),
  (
    "PostPositionTpSl",
    "mutating signed POST /positions/tpsl: modifies position take-profit/stop-loss triggers",
  ),
  (
    "PostRemoveLakeBlacklist",
    "mutating signed POST /lake/remove_blacklist: modifies Lake vault blacklist",
  ),
  (
    "PostRemoveLakeMaxLeverage",
    "mutating signed POST /lake/remove_max_leverage: modifies Lake vault leverage cap",
  ),
  (
    "PostRemoveLakeWhitelist",
    "mutating signed POST /lake/remove_whitelist: modifies Lake vault whitelist",
  ),
  (
    "PostRevokeApiKey",
    "mutating signed POST /account/api_keys/revoke: revokes an API config key",
  ),
  (
    "PostRevokeBuilderCode",
    "mutating signed POST /account/builder_codes/revoke: revokes a builder approval",
  ),
  (
    "PostSpotWithdraw",
    "mutating signed POST /account/spot/withdraw: initiates a spot withdrawal",
  ),
  (
    "PostSubaccountSpotTransfer",
    "mutating signed POST /account/subaccount/spot_transfer: transfers spot assets between accounts",
  ),
  (
    "PostSubaccountTransfer",
    "mutating signed POST /account/subaccount/transfer: transfers USDC between accounts",
  ),
  (
    "PostUpdateAccountSettings",
    "mutating signed POST /account/settings: modifies account preferences",
  ),
  (
    "PostUpdateAutoLending",
    "mutating signed POST /account/auto_lending: toggles money-market auto-lending",
  ),
  (
    "PostUpdateIsolatedMargin",
    "mutating signed POST /account/isolated_margin: adjusts isolated position margin",
  ),
  (
    "PostUpdateLakeDepositCap",
    "mutating signed POST /lake/update_deposit_cap: modifies Lake vault deposit cap",
  ),
  (
    "PostUpdateLeverage",
    "mutating signed POST /account/leverage: changes per-symbol leverage",
  ),
  (
    "PostUpdateMarginMode",
    "mutating signed POST /account/margin: changes cross/isolated margin mode",
  ),
  (
    "PostUpdateSpotSettings",
    "mutating signed POST /account/spot/settings: modifies spot collateral eligibility",
  ),
  (
    "PostWithdraw",
    "mutating signed POST /account/withdraw: initiates a USDC withdrawal",
  ),
];

#[derive(Debug, PartialEq, Eq)]
enum Tok {
  Ident(String),
  Punct(char),
}

fn is_ident_start(b: u8) -> bool {
  b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
  b.is_ascii_alphanumeric() || b == b'_'
}

/// Tokenizes Rust source into identifiers and single-character punctuation while stripping line
/// comments, nested block comments, normal/byte/raw string literals, and char literals.
fn tokenize(src: &str) -> Vec<Tok> {
  let bytes = src.as_bytes();
  let mut out = Vec::new();
  let mut i = 0usize;

  while i < bytes.len() {
    let b = bytes[i];

    if b.is_ascii_whitespace() {
      i += 1;
      continue;
    }

    // Line comment
    if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
      i += 2;
      while i < bytes.len() && bytes[i] != b'\n' {
        i += 1;
      }
      continue;
    }

    // Nested block comment
    if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
      i += 2;
      let mut depth = 1usize;
      while i < bytes.len() && depth > 0 {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
          depth += 1;
          i += 2;
        } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
          depth -= 1;
          i += 2;
        } else {
          i += 1;
        }
      }
      continue;
    }

    // Raw string literal: r"...", r#"..."#, br#"..."#, cr#"..."#
    if let Some(after_raw) = try_skip_raw_string(bytes, i) {
      i = after_raw;
      continue;
    }

    // Byte / C string literal: b"...", c"..."
    if matches!(b, b'b' | b'c') && bytes.get(i + 1) == Some(&b'"') {
      i = skip_quoted_string(bytes, i + 1);
      continue;
    }

    // Normal string literal
    if b == b'"' {
      i = skip_quoted_string(bytes, i);
      continue;
    }

    // Byte char literal: b'...'
    if b == b'b' && bytes.get(i + 1) == Some(&b'\'') {
      i = skip_char_literal(src, i + 1);
      continue;
    }

    // Char literal vs lifetime ('a)
    if b == b'\'' {
      if let Some(after_char) = try_skip_char_literal(src, i) {
        i = after_char;
      } else {
        out.push(Tok::Punct('\''));
        i += 1;
      }
      continue;
    }

    // Identifier
    if is_ident_start(b) {
      let start = i;
      i += 1;
      while i < bytes.len() && is_ident_continue(bytes[i]) {
        i += 1;
      }
      out.push(Tok::Ident(src[start..i].to_owned()));
      continue;
    }

    // Non-ASCII character
    if !b.is_ascii() {
      if let Some(ch) = src[i..].chars().next() {
        i += ch.len_utf8();
      } else {
        i += 1;
      }
      continue;
    }

    out.push(Tok::Punct(char::from(b)));
    i += 1;
  }

  out
}

fn try_skip_raw_string(bytes: &[u8], start: usize) -> Option<usize> {
  let r_pos = match bytes[start] {
    b'r' => start,
    b'b' | b'c' if bytes.get(start + 1) == Some(&b'r') => start + 1,
    _ => return None,
  };
  let mut j = r_pos + 1;
  while bytes.get(j) == Some(&b'#') {
    j += 1;
  }
  if bytes.get(j) != Some(&b'"') {
    return None;
  }
  let hashes = j - (r_pos + 1);
  j += 1;
  while j < bytes.len() {
    if bytes[j] == b'"' {
      let mut matched = 0usize;
      while matched < hashes && bytes.get(j + 1 + matched) == Some(&b'#') {
        matched += 1;
      }
      if matched == hashes {
        return Some(j + 1 + hashes);
      }
    }
    j += 1;
  }
  Some(bytes.len())
}

fn skip_quoted_string(bytes: &[u8], quote_pos: usize) -> usize {
  let mut i = quote_pos + 1;
  while i < bytes.len() {
    if bytes[i] == b'\\' {
      i = (i + 2).min(bytes.len());
    } else if bytes[i] == b'"' {
      return i + 1;
    } else {
      i += 1;
    }
  }
  bytes.len()
}

fn try_skip_char_literal(src: &str, quote_pos: usize) -> Option<usize> {
  let bytes = src.as_bytes();
  let next = *bytes.get(quote_pos + 1)?;
  if next == b'\\' {
    return Some(skip_char_literal(src, quote_pos));
  }
  let ch = src[quote_pos + 1..].chars().next()?;
  let closing = quote_pos + 1 + ch.len_utf8();
  if bytes.get(closing) == Some(&b'\'') {
    Some(closing + 1)
  } else {
    None
  }
}

fn skip_char_literal(src: &str, quote_pos: usize) -> usize {
  let bytes = src.as_bytes();
  let mut i = quote_pos + 1;
  while i < bytes.len() {
    if bytes[i] == b'\\' {
      i = (i + 2).min(bytes.len());
    } else if bytes[i] == b'\'' {
      return i + 1;
    } else {
      i += 1;
    }
  }
  bytes.len()
}

/// Skips balanced brackets (`<...>`, `(...)`, `[...]`, `{...}`) starting at `tokens[start] == open`.
fn skip_balanced(tokens: &[Tok], start: usize, open: char, close: char) -> Option<usize> {
  if tokens.get(start) != Some(&Tok::Punct(open)) {
    return None;
  }
  let mut depth = 1usize;
  let mut i = start + 1;
  while i < tokens.len() && depth > 0 {
    if tokens[i] == Tok::Punct(open) {
      depth += 1;
    } else if tokens[i] == Tok::Punct(close) {
      depth -= 1;
    }
    i += 1;
  }
  (depth == 0).then_some(i)
}

/// Extracts all concrete `HttpOperation` implementations from Rust source, covering:
/// - direct and generic impls (`impl [<...>] HttpOperation for <Name> [<...>] [where ...] {`), and
/// - `signed_void_post_op!(<Name>, ...)` macro invocations.
///
/// Blanket reference impls (`impl<T: HttpOperation + ?Sized> HttpOperation for &T`) and
/// macro-definition metavariables (`impl HttpOperation for $op`) are intentionally ignored.
fn extract_concrete_http_operations(src: &str) -> Vec<String> {
  let tokens = tokenize(src);
  let mut ops = Vec::new();
  let mut i = 0usize;

  while i < tokens.len() {
    // 1. Macro invocations: `signed_void_post_op!( [#[...]]* OpName, ... )`
    if matches!(&tokens[i], Tok::Ident(id) if id == "signed_void_post_op")
      && tokens.get(i + 1) == Some(&Tok::Punct('!'))
      && tokens.get(i + 2) == Some(&Tok::Punct('('))
    {
      let mut k = i + 3;
      while tokens.get(k) == Some(&Tok::Punct('#'))
        && tokens.get(k + 1) == Some(&Tok::Punct('['))
        && let Some(after_attr) = skip_balanced(&tokens, k + 1, '[', ']')
      {
        k = after_attr;
      }
      if let Some(Tok::Ident(op_name)) = tokens.get(k) {
        ops.push(op_name.clone());
      }
      if let Some(after_call) = skip_balanced(&tokens, i + 2, '(', ')') {
        i = after_call;
        continue;
      }
    }

    // 2. Direct or generic `impl [<...>] HttpOperation for <Name> [<...>] [where ...] {`
    if matches!(&tokens[i], Tok::Ident(id) if id == "impl") {
      let mut j = i + 1;
      if tokens.get(j) == Some(&Tok::Punct('<'))
        && let Some(after) = skip_balanced(&tokens, j, '<', '>')
      {
        j = after;
      }
      if matches!(tokens.get(j), Some(Tok::Ident(id)) if id == "HttpOperation")
        && matches!(tokens.get(j + 1), Some(Tok::Ident(id)) if id == "for")
        && let Some(Tok::Ident(op_name)) = tokens.get(j + 2)
      {
        let mut k = j + 3;
        if tokens.get(k) == Some(&Tok::Punct('<'))
          && let Some(after) = skip_balanced(&tokens, k, '<', '>')
        {
          k = after;
        }
        let is_body_or_where = match tokens.get(k) {
          Some(Tok::Punct('{')) => true,
          Some(Tok::Ident(w)) => w == "where",
          _ => false,
        };
        if is_body_or_where {
          ops.push(op_name.clone());
          i = k + 1;
          continue;
        }
      }
    }

    i += 1;
  }

  ops
}

/// Extracts `fn <name>(...) { ... }` identifier sets from Rust source, keyed by function name.
fn extract_fn_body_idents(src: &str) -> BTreeMap<String, BTreeSet<String>> {
  let tokens = tokenize(src);
  let mut result = BTreeMap::new();
  let mut i = 0usize;
  while i + 2 < tokens.len() {
    if matches!(&tokens[i], Tok::Ident(id) if id == "fn")
      && let Tok::Ident(fn_name) = &tokens[i + 1]
    {
      let mut j = i + 2;
      while j < tokens.len() && tokens[j] != Tok::Punct('{') && tokens[j] != Tok::Punct(';') {
        j += 1;
      }
      if tokens.get(j) == Some(&Tok::Punct('{')) {
        let mut depth = 1usize;
        let mut k = j + 1;
        let mut idents = BTreeSet::new();
        while k < tokens.len() && depth > 0 {
          match &tokens[k] {
            Tok::Punct('{') => depth += 1,
            Tok::Punct('}') => depth -= 1,
            Tok::Ident(id) => {
              idents.insert(id.clone());
            }
            Tok::Punct(_) => {}
          }
          k += 1;
        }
        result.insert(fn_name.clone(), idents);
        i = k;
        continue;
      }
    }
    i += 1;
  }
  result
}

fn collect_proto_src_files(dir: &Path, out: &mut Vec<PathBuf>) {
  let entries =
    fs::read_dir(dir).unwrap_or_else(|err| panic!("failed to read {}: {err}", dir.display()));
  for entry in entries {
    let path = entry
      .unwrap_or_else(|err| panic!("failed to read entry in {}: {err}", dir.display()))
      .path();
    if path.is_dir() {
      collect_proto_src_files(&path, out);
    } else if path.extension().is_some_and(|ext| ext == "rs")
      && path.file_name().is_none_or(|name| name != "tests.rs")
    {
      out.push(path);
    }
  }
}

#[test]
fn scanner_self_test_handles_macros_generics_comments_strings_and_blanket_impls() {
  let sample = r###"
    // impl HttpOperation for FakeLineComment { }
    /* outer /* impl HttpOperation for FakeNestedBlock { } */ */
    const RAW: &str = r#"impl HttpOperation for FakeRawString { }"#;
    const STR: &str = "impl HttpOperation for FakeString { \"escaped\" }";
    macro_rules! signed_void_post_op {
      ($op:ident) => {
        impl HttpOperation for $op {}
      };
    }
    impl<T: HttpOperation + ?Sized> HttpOperation for &T {}
    impl HttpOperation for DirectOp {}
    impl HttpOperation for LifetimeOp<'_> {}
    impl<A> HttpOperation for GenericOp<A> where A: Copy {}
    signed_void_post_op!(
      /// doc comment
      #[allow(dead_code)]
      MacroSignedPostOp,
      path = "/account/example",
      payload = ExamplePayload
    );

    fn sample_tier<'a>(x: &'a str) {
      let _brace = '{';
      let _esc = '\'';
      let _s = "FakeInString";
      // FakeInComment
      let _ = (x, DirectOp, MacroSignedPostOp);
    }
  "###;

  assert_eq!(
    extract_concrete_http_operations(sample),
    vec![
      String::from("DirectOp"),
      String::from("LifetimeOp"),
      String::from("GenericOp"),
      String::from("MacroSignedPostOp"),
    ]
  );

  let fns = extract_fn_body_idents(sample);
  let body = fns.get("sample_tier").expect("sample_tier extracted");
  assert!(body.contains("DirectOp"));
  assert!(body.contains("MacroSignedPostOp"));
  assert!(!body.contains("LifetimeOp"));
  assert!(!body.contains("FakeInString"));
  assert!(!body.contains("FakeInComment"));
}

#[test]
fn every_http_operation_is_classified_and_exercised_in_live_wire() {
  let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
  let workspace_root = crate_dir
    .parent()
    .expect("pacificacurl crate lives under workspace root");
  let proto_src_dir = workspace_root.join("pacificacurl-proto").join("src");
  assert!(
    proto_src_dir.is_dir(),
    "expected pacificacurl-proto src directory at {}",
    proto_src_dir.display()
  );

  // 1. Discover every concrete HttpOperation across pacificacurl-proto/src/**/*.rs.
  let mut proto_files = Vec::new();
  collect_proto_src_files(&proto_src_dir, &mut proto_files);
  proto_files.sort();
  assert!(!proto_files.is_empty(), "no .rs files found in proto_src");

  let mut discovered = BTreeSet::new();
  for path in &proto_files {
    let src = fs::read_to_string(path)
      .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    for op in extract_concrete_http_operations(&src) {
      assert!(
        discovered.insert(op.clone()),
        "duplicate HttpOperation discovered for `{op}`"
      );
    }
  }
  assert!(
    discovered.len() >= 76,
    "expected at least 76 HttpOperation impls, discovered {}",
    discovered.len()
  );

  // 2. Verify all three buckets are duplicate-free, pairwise disjoint, have non-empty exclusion
  //    reasons, and partition `discovered` exactly (no missing ops, no stale names).
  let mut live_set = BTreeSet::new();
  for &op in LIVE_PUBLIC_READ_OPS {
    assert!(
      live_set.insert(op.to_owned()),
      "duplicate entry `{op}` in LIVE_PUBLIC_READ_OPS"
    );
  }

  let mut account_set = BTreeSet::new();
  for &op in ACCOUNT_REQUIRED_OPS {
    assert!(
      account_set.insert(op.to_owned()),
      "duplicate entry `{op}` in ACCOUNT_REQUIRED_OPS"
    );
    assert!(
      !live_set.contains(op),
      "`{op}` listed in both LIVE_PUBLIC_READ_OPS and ACCOUNT_REQUIRED_OPS"
    );
  }

  let mut excluded_set = BTreeSet::new();
  for &(op, reason) in EXCLUDED_OPS {
    assert!(
      !reason.trim().is_empty(),
      "excluded operation `{op}` must carry a non-empty reason"
    );
    assert!(
      excluded_set.insert(op.to_owned()),
      "duplicate entry `{op}` in EXCLUDED_OPS"
    );
    assert!(
      !live_set.contains(op),
      "`{op}` listed in both LIVE_PUBLIC_READ_OPS and EXCLUDED_OPS"
    );
    assert!(
      !account_set.contains(op),
      "`{op}` listed in both ACCOUNT_REQUIRED_OPS and EXCLUDED_OPS"
    );
  }

  let mut classified = BTreeSet::new();
  classified.extend(live_set.iter().cloned());
  classified.extend(account_set.iter().cloned());
  classified.extend(excluded_set.iter().cloned());

  let missing: Vec<&String> = discovered.difference(&classified).collect();
  let stale: Vec<&String> = classified.difference(&discovered).collect();
  assert!(
    missing.is_empty() && stale.is_empty(),
    "HttpOperation classification mismatch:\n  missing from lists: {missing:?}\n  stale in lists: {stale:?}"
  );

  // 3. Parse `pacificacurl/tests/live_wire.rs` and assert every live public read is referenced
  //    inside executable Tier 0 function bodies (not merely imports or comments), and neither
  //    account-requiring nor excluded operations are called there.
  let live_wire_path = crate_dir.join("tests").join("live_wire.rs");
  let live_wire_src = fs::read_to_string(&live_wire_path)
    .unwrap_or_else(|err| panic!("failed to read {}: {err}", live_wire_path.display()));
  let fn_bodies = extract_fn_body_idents(&live_wire_src);

  let mut tier0_idents = BTreeSet::new();
  for helper in ["pick_active_perp_symbol", "tier0_public_rest_strict_serde"] {
    let body = fn_bodies
      .get(helper)
      .unwrap_or_else(|| panic!("missing expected Tier 0 function `{helper}` in live_wire.rs"));
    tier0_idents.extend(body.iter().cloned());
  }

  let missing_in_tier0: Vec<&str> = LIVE_PUBLIC_READ_OPS
    .iter()
    .copied()
    .filter(|&op| !tier0_idents.contains(op))
    .collect();
  assert!(
    missing_in_tier0.is_empty(),
    "LIVE_PUBLIC_READ_OPS entries not referenced in Tier 0 live_wire.rs bodies: {missing_in_tier0:?}"
  );

  let mut all_live_fn_idents = BTreeSet::new();
  for idents in fn_bodies.values() {
    all_live_fn_idents.extend(idents.iter().cloned());
  }

  for &op in ACCOUNT_REQUIRED_OPS {
    assert!(
      !all_live_fn_idents.contains(op),
      "account-requiring operation `{op}` must not be called in tests/live_wire.rs"
    );
  }
  for &(op, _) in EXCLUDED_OPS {
    assert!(
      !all_live_fn_idents.contains(op),
      "excluded operation `{op}` must not be called in tests/live_wire.rs"
    );
  }
}
