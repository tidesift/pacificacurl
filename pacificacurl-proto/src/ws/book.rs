//! Deterministic Pacifica L2 order book state built on `tidecurl_utils::L2Book` with per-symbol
//! monotonic `LastId` (`li`) freshness checks.

use std::vec::Vec;

use pacificacurl_types::{Decimal, LastId, Symbol, TimestampMs, rest::market::OrderBook};
use tidecurl_utils::L2Book;
use vitrina::View;

/// Outcome of applying a Pacifica [`OrderBook`] snapshot onto [`L2BookState`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, View)]
#[view(view = copy, is(attrs(inline)))]
pub enum BookApplyOutcome {
  /// Snapshot replaced the local order book and advanced `last_id` / `last_timestamp`.
  AppliedSnapshot,
  /// Snapshot carried an older `li` (`LastId`) than already applied and was ignored.
  IgnoredStale,
  /// Snapshot belonged to a different market symbol and was ignored.
  IgnoredOther,
}

/// Deterministic local L2 order book state for a single case-sensitive Pacifica [`Symbol`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L2BookState {
  symbol: Symbol,
  book: L2Book<Decimal, Decimal>,
  last_id: Option<LastId>,
  last_timestamp: Option<TimestampMs>,
  synced: bool,
}

impl L2BookState {
  /// Creates an empty unsynchronized [`L2BookState`] for `symbol`.
  #[inline]
  pub const fn new(symbol: Symbol) -> Self {
    Self {
      symbol,
      book: L2Book::new(),
      last_id: None,
      last_timestamp: None,
      synced: false,
    }
  }

  /// Returns the case-sensitive [`Symbol`] tracked by this book.
  #[inline]
  pub const fn symbol(&self) -> &Symbol {
    &self.symbol
  }

  /// Returns a shared reference to the underlying [`L2Book`].
  #[inline]
  pub const fn book(&self) -> &L2Book<Decimal, Decimal> {
    &self.book
  }

  /// Returns `true` if at least one snapshot has been applied.
  #[inline]
  pub const fn is_synced(&self) -> bool {
    self.synced
  }

  /// Returns the highest applied monotonic [`LastId`] (`li`), if present on received snapshots.
  #[inline]
  pub const fn last_id(&self) -> Option<LastId> {
    self.last_id
  }

  /// Returns the timestamp of the most recently applied snapshot, if any.
  #[inline]
  pub const fn last_timestamp(&self) -> Option<TimestampMs> {
    self.last_timestamp
  }

  /// Clears all book levels and resets synchronization state.
  #[inline]
  pub fn clear(&mut self) {
    self.book.clear();
    self.last_id = None;
    self.last_timestamp = None;
    self.synced = false;
  }

  /// Applies a REST `GET /book` or WebSocket `book` [`OrderBook`] snapshot.
  ///
  /// Ignores snapshots for other symbols ([`BookApplyOutcome::IgnoredOther`]) or snapshots with a
  /// strictly older `li` than already applied ([`BookApplyOutcome::IgnoredStale`]).
  pub fn apply_snapshot(&mut self, snapshot: &OrderBook) -> BookApplyOutcome {
    if snapshot.symbol() != &self.symbol {
      return BookApplyOutcome::IgnoredOther;
    }
    if let (Some(prev_li), Some(next_li)) = (self.last_id, snapshot.last_id())
      && next_li < prev_li
    {
      return BookApplyOutcome::IgnoredStale;
    }
    self.book.replace_snapshot(
      snapshot
        .bids()
        .iter()
        .map(|lvl| (lvl.price(), lvl.amount())),
      snapshot
        .asks()
        .iter()
        .map(|lvl| (lvl.price(), lvl.amount())),
      Decimal::is_positive,
    );
    if let Some(li) = snapshot.last_id() {
      self.last_id = Some(li);
    }
    self.last_timestamp = Some(snapshot.timestamp());
    self.synced = true;
    BookApplyOutcome::AppliedSnapshot
  }

  /// Returns the best bid `(price, amount)`, if any.
  #[inline]
  pub fn best_bid(&self) -> Option<(Decimal, Decimal)> {
    self.book.best_bid().map(|(&p, &s)| (p, s))
  }

  /// Returns the best ask `(price, amount)`, if any.
  #[inline]
  pub fn best_ask(&self) -> Option<(Decimal, Decimal)> {
    self.book.best_ask().map(|(&p, &s)| (p, s))
  }

  /// Returns the exact arithmetic mid price `(best_bid + best_ask) / 2`, if both sides exist.
  #[inline]
  pub fn mid_price(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    bid.checked_add(ask)?.checked_div(Decimal::from(2_u32))
  }

  /// Returns the top-of-book spread `best_ask - best_bid`, if both sides exist.
  #[inline]
  pub fn spread(&self) -> Option<Decimal> {
    let (bid, _) = self.best_bid()?;
    let (ask, _) = self.best_ask()?;
    ask.checked_sub(bid)
  }

  /// Returns up to `depth` best bid levels ordered highest-to-lowest price.
  pub fn top_bids(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    self
      .book
      .bids_desc()
      .take(depth)
      .map(|(&p, &s)| (p, s))
      .collect()
  }

  /// Returns up to `depth` best ask levels ordered lowest-to-highest price.
  pub fn top_asks(&self, depth: usize) -> Vec<(Decimal, Decimal)> {
    self
      .book
      .asks_asc()
      .take(depth)
      .map(|(&p, &s)| (p, s))
      .collect()
  }
}
