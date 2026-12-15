<div align="center">

<h1>pacificacurl-types</h1>

[![GitHub][github-badge]][github-url]
[![Crates.io][crates-badge]][crates-url]
[![Docs.rs][docs-badge]][docs-url]
[![CI][ci-badge]][ci-url]
[![Coverage][codecov-badge]][codecov-url]
[![License][license-badge]](#license)

**Pure `no_std` wire data models and `serde` codecs for Pacifica.**

Typed models for Pacifica's REST and WebSocket APIs with zero HTTP transport, I/O runtime, or cryptographic dependencies.

</div>

---

## What it is

`pacificacurl-types` holds the pure Layer 0 wire data models for Pacifica: strongly-typed identifiers, closed and open enumerations, lossless base-10 decimals, REST envelopes and endpoints (perpetuals, spot, RFQ, unified margin, order strategies, Vaults/Lakes, Builder Program), and WebSocket frames.

The crate uses `#![forbid(unsafe_code)]`, supports `no_std` with independent `alloc` and `std`
tiers, and contains no sockets, HTTP client, async runtime, or signing dependencies.

## MSRV

MSRV: **1.95** (Edition 2024). The MSRV may be raised in a minor release.

## License

`pacificacurl-types` is under the terms of both the MIT license and the Apache License (Version 2.0).

See [LICENSE-APACHE](../LICENSE-APACHE), [LICENSE-MIT](../LICENSE-MIT) for details.

Copyright (c) 2026 TideSift Authors.

[github-badge]: https://img.shields.io/badge/github-tidesift%2Fpacificacurl-0C4A6E?style=flat-square&logo=github&logoColor=38BDF8&labelColor=081822
[crates-badge]: https://img.shields.io/crates/v/pacificacurl-types?style=flat-square&logo=rust&logoColor=38BDF8&label=crates.io&labelColor=081822&color=0284C7
[docs-badge]: https://img.shields.io/docsrs/pacificacurl-types?style=flat-square&logo=docsdotrs&logoColor=38BDF8&label=docs.rs&labelColor=081822&color=0369A1
[ci-badge]: https://img.shields.io/github/actions/workflow/status/tidesift/pacificacurl/ci.yml?branch=main&style=flat-square&logo=githubactions&logoColor=38BDF8&label=ci&labelColor=081822
[codecov-badge]: https://img.shields.io/codecov/c/github/tidesift/pacificacurl?style=flat-square&logo=codecov&logoColor=22D3EE&label=coverage&labelColor=081822
[license-badge]: https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-163A52?style=flat-square&labelColor=081822

[github-url]: https://github.com/tidesift/pacificacurl
[crates-url]: https://crates.io/crates/pacificacurl-types
[docs-url]: https://docs.rs/pacificacurl-types
[ci-url]: https://github.com/tidesift/pacificacurl/actions/workflows/ci.yml
[codecov-url]: https://app.codecov.io/gh/tidesift/pacificacurl
