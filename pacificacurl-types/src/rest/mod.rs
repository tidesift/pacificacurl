//! REST `/api/v1` request and response wire models.

/// Public market metadata, prices, orderbook, trades, candles, funding history, fee tiers,
/// money-market loan pool, spot assets, and bridge parameters.
pub mod market;

/// Signed envelopes, Builder Program order parameters, core orders, batch actions, server-side
/// order strategies, TWAP orders, and Print orders.
pub mod trading;

/// Account info, settings, positions, history, builder approvals, agent keys, API config keys,
/// subaccounts, and 2FA / notification models.
pub mod account;

/// Lake (vault) listing, creation, deposit, withdrawal, and manager administration models.
pub mod vault;
