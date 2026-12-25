# Changelog

All notable changes to this crate are documented here. The project follows semantic versioning;
before 1.0, a minor bump (0.x to 0.y) signals a breaking change.

New entries go under `## Unreleased`. A release renames that section to `## X.Y.Z (YYYY-MM-DD)` and
opens a new, empty `## Unreleased` above it. `ci/changelog.sh` checks this structure on every pull
request, and `release.yml` publishes the released section as the GitHub Release notes.

## Unreleased

### Changed

- **Breaking:** Preserve full HTTP responses on both success and decode failure in `pacificacurl::http`:
  - `SyncHttpClient::execute`, `SyncHttpClient::execute_with_codec`, `AsyncHttpClient::execute`, and `AsyncHttpClient::execute_with_codec` now return `Result<http::Response<Op::Response>, HttpClientError<E>>` (`.into_body()` yields the decoded value; `.status()`, `.version()`, and `.headers()` remain available) by decoding exclusively through `RawHttpResponse::decode_with`.
  - `HttpClientError::Decode` now wraps `FailedResponse<DecodeError>` with `#[from]` (bare `DecodeError` no longer converts into `HttpClientError`), retaining HTTP status, version, headers, and raw body bytes on failure; `FailedResponse` is re-exported from `pacificacurl` and `pacificacurl::http`.
  - `parse_rate_limit_headers` now accepts `&http::HeaderMap` instead of `&RawHttpResponse` so callers can parse `ratelimit`, `ratelimit-policy`, and `retry-after` headers uniformly from both successful `http::Response` and failed `FailedResponse` responses.

### Added

- Initialize the three-crate `pacificacurl` workspace (`pacificacurl-types`, `pacificacurl-proto`, `pacificacurl`) and CI workflows.
- Implement Layer 0 `pacificacurl-types` (`no_std` core + independent `alloc` and `std` tiers, `#![forbid(unsafe_code)]`, native `packvec` `ThinVec<T>` and `Utf8Bytes` with `vitrina::View`, lossless `Decimal`, `serde`, and `strict-serde`) covering Solana Base58 pubkey/signature validation, Anchor deposit constants, 58 signing `OperationType` variants, `BusinessErrorCode` (including shared `114..=118` ambiguity handling) and `WsErrorCode`, `ApiResponse<T>` envelopes, REST public/account/order/strategy/TWAP/Print/Builder/subaccount/Lake vault models, and WebSocket request/subscription/push/trading RPC frames with out-of-order key buffering and offline unit tests.
- Implement Layer 1A `pacificacurl-proto` on `tidecurl-utils` (`no_std` core + independent `alloc`/`std` tiers, `#![forbid(unsafe_code)]`) providing Mainnet/Testnet endpoint validation with `?compress=deflate` support, RFC `ratelimit`/`ratelimit-policy` header parsing and `DeciCredits` sliding-window budgets, zero-crypto recursive key-sorted canonical JSON signing and flattened `SignedEnvelope` encoding with `PacificaSigner` (main/agent wallet + dual-signed subaccount creation) and Solana Anchor deposit instruction builder, bodyless CloudFront-safe public/private REST `HttpOperation`s, and the multiplexed `/ws` `WsSession` + `L2BookState` state machine with 60 s `ping`/`pong` keepalive, `li` ordering checks, subscription replay, and low-latency trading RPC dispatch.
- Implement Layer 2 HTTP and WebSocket clients in `pacificacurl` built on `tidecurl-transport` (`0.0.1`), gated behind optional features (`transport`, `ureq`, `reqwest`, `tungstenite`, `tokio-tungstenite`):
  - `pacificacurl::http`: `SyncHttpClient<T>`, `AsyncHttpClient<T>`, `UreqHttpClient`, `ReqwestHttpClient`, `build_raw_request`, `parse_rate_limit_headers`, and `HttpClientError<E>` with CloudFront-safe bodyless `GET` handling and redacted `PF-API-KEY` headers.
  - `pacificacurl::ws`: `SyncWsClient<T>`, `AsyncWsClient<T>`, `TungsteniteWsClient`, `TokioTungsteniteWsClient`, `WsClientOptions`, and `WsClientError<E>` driving `WsSession` with `?compress=deflate` URL support, optional `CreditBudget` `rl` telemetry syncing, automatic RFC 6455 Ping/Pong replies, and monotonic `ping`/`pong` keepalive timers.
