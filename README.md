<div align="center">

<h1>pacificacurl</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**A Sans-I/O Pacifica API client family for Rust.**

Pure `no_std` wire data models, transport-blind REST & WebSocket protocol and Solana Ed25519 signing cores, pluggable HTTP & WebSocket drivers, and an optional CLI.

</div>

---

## Introduction

`pacificacurl` splits Pacifica's wire models and protocol logic from I/O using a flat three-crate Sans-I/O
workspace architecture covering perpetuals, spot, RFQ execution, unified margin, money market, order strategies, Vaults/Lakes, and Solana Ed25519 signing:

| Crate | Role |
|-------|------|
| [`pacificacurl`] | Umbrella facade re-exporting `pacificacurl-types`, `pacificacurl-proto`, and optional `tidecurl-transport` sync/async HTTP (`ureq` / `reqwest`) and WebSocket (`tungstenite` / `tokio-tungstenite`) clients |
| [`pacificacurl-proto`] | Transport-blind Sans-I/O protocol core (endpoint resolution, typed REST codecs, cursor pagination, rate-limit tracking, WS state machines, and Ed25519 / Solana Anchor instruction builders) |
| [`pacificacurl-types`] | Pure `no_std` wire data models and `serde` / `strict-serde` codecs for Pacifica's REST and WebSocket APIs |

## Status

**Pre-release (`0.0.1`).** Under active development; the public API may change before `1.0`.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## Disclaimer

This project is an independent, unofficial open-source SDK developed by the TideSift Authors. It is not affiliated with, endorsed by, sponsored by, or officially connected to Pacifica or any of its affiliates. All product names, trademarks, and registered trademarks are the property of their respective owners.

This software is provided "as is" and "as available", without warranty of any kind, express or implied, including but not limited to warranties of merchantability, fitness for a particular purpose, accuracy, reliability, or uninterrupted operation.

Digital asset, perpetual futures, and derivatives trading involve substantial risk of loss and are not suitable for every user. You are solely responsible for your API credentials, private keys, trading strategies, order execution, risk management, and compliance with Pacifica's terms of service and applicable laws and regulations in your jurisdiction. Test thoroughly on testnet (where available) or with small amounts before using real funds.

Nothing in this repository constitutes financial, investment, legal, or tax advice. To the maximum extent permitted by applicable law, the authors and contributors shall not be liable for any direct, indirect, incidental, special, consequential, or punitive damages, including trading losses, missed executions, liquidations, or loss of funds or data, arising out of or in connection with the use of or inability to use this software, even if advised of the possibility of such damages.

## License

`pacificacurl` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](LICENSE-APACHE), [LICENSE-MIT](LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[`pacificacurl`]: https://crates.io/crates/pacificacurl
[`pacificacurl-proto`]: https://crates.io/crates/pacificacurl-proto
[`pacificacurl-types`]: https://crates.io/crates/pacificacurl-types
[github-badge]: https://img.shields.io/badge/github-tidesift%2Fpacificacurl-0C4A6E?style=flat-square&logo=github&logoColor=38BDF8&labelColor=081822
[crates-badge]: https://img.shields.io/crates/v/pacificacurl?style=flat-square&logo=rust&logoColor=38BDF8&label=crates.io&labelColor=081822&color=0284C7
[docs-badge]: https://img.shields.io/docsrs/pacificacurl?style=flat-square&logo=docsdotrs&logoColor=38BDF8&label=docs.rs&labelColor=081822&color=0369A1
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/pacificacurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=38BDF8&label=ci&labelColor=081822
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/pacificacurl?style=flat-square&logo=codecov&logoColor=22D3EE&label=coverage&labelColor=081822
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-163A52?style=flat-square&labelColor=081822

[github-url]: https://github.com/tidesift/pacificacurl
[crates-url]: https://crates.io/crates/pacificacurl
[docs-url]: https://docs.rs/pacificacurl
[ci-url]: https://github.com/tidesift/pacificacurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/pacificacurl
