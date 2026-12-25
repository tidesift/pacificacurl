//! Strongly-typed Pacifica identifiers, Solana Base58 primitives, timestamps, and rate-limit units.

use core::{fmt, str::FromStr};

#[cfg(any(feature = "std", feature = "alloc"))]
use core::{borrow::Borrow, ops::Deref};

#[cfg(any(feature = "std", feature = "alloc"))]
use packvec::Utf8Bytes;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::error::InvalidUuidError;
use crate::{
  decimal::Decimal,
  error::{InvalidSolanaPubkeyError, InvalidSolanaSignatureError},
};

/// Default signature expiry window in milliseconds (`30_000` ms = 30 seconds).
pub const DEFAULT_EXPIRY_WINDOW_MS: u64 = 30_000;

/// Maps a single Bitcoin/Solana Base58 ASCII character to its value `0..58`, or `0xFF` if invalid.
const fn base58_digit(byte: u8) -> u8 {
  match byte {
    b'1'..=b'9' => byte - b'1',
    b'A'..=b'H' => byte - b'A' + 9,
    b'J'..=b'N' => byte - b'J' + 17,
    b'P'..=b'Z' => byte - b'P' + 22,
    b'a'..=b'k' => byte - b'a' + 33,
    b'm'..=b'z' => byte - b'm' + 44,
    _ => 0xFF,
  }
}

/// Decodes a canonical Base58 string into an exact `N`-byte big-endian buffer.
///
/// Rejects empty strings, non-Base58 characters, overflows, and non-canonical lengths (such as
/// missing or extra leading `'1'` digits).
const fn decode_base58_fixed<const N: usize>(s: &str, max_len: usize) -> Option<[u8; N]> {
  let bytes = s.as_bytes();
  let len = bytes.len();
  if len < N || len > max_len {
    return None;
  }

  let mut leading_ones = 0usize;
  while leading_ones < len && bytes[leading_ones] == b'1' {
    leading_ones += 1;
  }

  let mut out = [0u8; N];
  let mut idx = 0usize;
  while idx < len {
    let digit = base58_digit(bytes[idx]);
    if digit == 0xFF {
      return None;
    }

    let mut carry = digit as u32;
    let mut pos = N;
    while pos > 0 {
      pos -= 1;
      let val = (out[pos] as u32) * 58 + carry;
      out[pos] = (val & 0xFF) as u8;
      carry = val >> 8;
    }
    if carry != 0 {
      return None;
    }
    idx += 1;
  }

  let mut first_nonzero = 0usize;
  while first_nonzero < N && out[first_nonzero] == 0 {
    first_nonzero += 1;
  }
  let significant = N - first_nonzero;
  if leading_ones + significant != N {
    return None;
  }

  Some(out)
}

/// Decodes a canonical Base58-encoded 32-byte Solana public key into raw bytes.
#[inline]
pub const fn decode_base58_32(s: &str) -> Result<[u8; 32], InvalidSolanaPubkeyError> {
  match decode_base58_fixed::<32>(s, 44) {
    Some(bytes) => Ok(bytes),
    None => Err(InvalidSolanaPubkeyError::new()),
  }
}

/// Returns `true` if `s` is a valid canonical Base58-encoded 32-byte Solana public key.
#[inline]
pub const fn is_valid_solana_pubkey(s: &str) -> bool {
  decode_base58_32(s).is_ok()
}

/// Decodes a canonical Base58-encoded 64-byte Solana Ed25519 signature into raw bytes.
#[inline]
pub const fn decode_base58_64(s: &str) -> Result<[u8; 64], InvalidSolanaSignatureError> {
  match decode_base58_fixed::<64>(s, 88) {
    Some(bytes) => Ok(bytes),
    None => Err(InvalidSolanaSignatureError::new()),
  }
}

/// Returns `true` if `s` is a valid canonical Base58-encoded 64-byte Solana Ed25519 signature.
#[inline]
pub const fn is_valid_solana_signature(s: &str) -> bool {
  decode_base58_64(s).is_ok()
}

/// Returns `true` if `s` is a valid hyphenated 36-character UUID (`8-4-4-4-12` ASCII hex).
#[inline]
pub const fn is_valid_uuid_str(s: &str) -> bool {
  let bytes = s.as_bytes();
  if bytes.len() != 36 {
    return false;
  }
  let mut i = 0usize;
  while i < 36 {
    let b = bytes[i];
    if i == 8 || i == 13 || i == 18 || i == 23 {
      if b != b'-' {
        return false;
      }
    } else if !b.is_ascii_hexdigit() {
      return false;
    }
    i += 1;
  }
  true
}

int_id_newtype!(
  /// Exchange-assigned order identifier (`u64`).
  OrderId(u64)
);

int_id_newtype!(
  /// Monotonic per-symbol or exchange-wide Last ID sequence number (`li`, `last_order_id`, `u64`).
  ///
  /// Used to strictly order WebSocket events and detect stream gaps across snapshots and deltas.
  LastId(u64)
);

int_id_newtype!(
  /// Exchange-assigned trade / fill history identifier (`history_id` / `h`, `u64`).
  HistoryId(u64)
);

int_id_newtype!(
  /// Server-side TWAP order identifier (`twap_order_id`, `u64`).
  TwapId(u64)
);

/// Unix epoch timestamp in **milliseconds** (`i64`).
///
/// Used across all Pacifica REST and WebSocket timestamp fields (`created_at`, `updated_at`,
/// `timestamp`, `t`, `T`, `ct`, `ut`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct TimestampMs(i64);

impl TimestampMs {
  /// Sentinel zero timestamp (`0`).
  pub const ZERO: Self = Self(0);

  /// Creates a [`TimestampMs`] from raw Unix milliseconds.
  #[inline]
  pub const fn new(millis: i64) -> Self {
    Self(millis)
  }

  /// Returns the raw Unix milliseconds value.
  #[inline]
  pub const fn as_millis(self) -> i64 {
    self.0
  }

  /// Returns `true` if this timestamp equals `0`.
  #[inline]
  pub const fn is_zero(self) -> bool {
    self.0 == 0
  }
}

impl From<i64> for TimestampMs {
  #[inline]
  fn from(millis: i64) -> Self {
    Self(millis)
  }
}

impl From<TimestampMs> for i64 {
  #[inline]
  fn from(ts: TimestampMs) -> Self {
    ts.0
  }
}

impl fmt::Display for TimestampMs {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(&self.0, f)
  }
}

impl FromStr for TimestampMs {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<i64>().map(Self)
  }
}

/// Rate-limit credit amount scaled by `10x` (tenths of a credit).
///
/// Pacifica scales credit values in HTTP `ratelimit` / `ratelimit-policy` headers and WebSocket
/// `rl` frames by `10` so `0.5`-credit order cancels are represented exactly as `5` without
/// floating-point loss (for example, `990` represents `99.0` credits and `1000` represents
/// `100.0` credits).
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, View)]
#[view(view = copy, skip)]
#[repr(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct DeciCredits(u64);

impl DeciCredits {
  /// Wire scaling factor (`10` deci-credits per whole credit).
  pub const SCALE: u64 = 10;

  /// Zero credits (`0`).
  pub const ZERO: Self = Self(0);

  /// Cost of a standard order cancel (`0.5` credits = `5` deci-credits).
  pub const HALF_CREDIT: Self = Self(5);

  /// Cost of one whole credit (`1.0` credit = `10` deci-credits).
  pub const ONE_CREDIT: Self = Self(10);

  /// Creates a [`DeciCredits`] value from raw wire deci-credits (`10x` scaled).
  #[inline]
  pub const fn new(raw: u64) -> Self {
    Self(raw)
  }

  /// Creates a [`DeciCredits`] value from whole credits (`credits * 10`), returning `None` on
  /// `u64` overflow.
  #[inline]
  pub const fn from_whole_credits(credits: u64) -> Option<Self> {
    match credits.checked_mul(Self::SCALE) {
      Some(raw) => Some(Self(raw)),
      None => None,
    }
  }

  /// Returns the raw wire value (`10x` scaled credits).
  #[inline]
  pub const fn get(self) -> u64 {
    self.0
  }

  /// Returns the integer whole-credit portion (`raw / 10`).
  #[inline]
  pub const fn whole_credits(self) -> u64 {
    self.0 / Self::SCALE
  }

  /// Returns the fractional tenth-credit digit (`0..=9`).
  #[inline]
  pub const fn tenths(self) -> u8 {
    (self.0 % Self::SCALE) as u8
  }

  /// Converts to an exact [`Decimal`] with scale `1` (for example, `995` -> `99.5`).
  #[inline]
  pub fn as_decimal(self) -> Option<Decimal> {
    Decimal::from_scaled_u64(self.0, 1)
  }
}

impl From<u64> for DeciCredits {
  #[inline]
  fn from(raw: u64) -> Self {
    Self(raw)
  }
}

impl From<DeciCredits> for u64 {
  #[inline]
  fn from(credits: DeciCredits) -> Self {
    credits.0
  }
}

impl fmt::Display for DeciCredits {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}.{}", self.whole_credits(), self.tenths())
  }
}

impl FromStr for DeciCredits {
  type Err = core::num::ParseIntError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, core::num::ParseIntError> {
    s.parse::<u64>().map(Self)
  }
}

/// Validated canonical Base58-encoded 32-byte Solana public key (`account`, `agent_wallet`,
/// `lake`, program/mint addresses).
///
/// Every construction path (`try_new`, `try_from_utf8`, `FromStr`, `TryFrom`, and
/// `serde::Deserialize`) verifies that the string decodes canonically to exactly 32 bytes.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, View)]
#[view(skip)]
#[repr(transparent)]
pub struct SolanaPubkey(Utf8Bytes);

#[cfg(any(feature = "std", feature = "alloc"))]
impl SolanaPubkey {
  /// Validates and constructs a [`SolanaPubkey`] from a Base58 string slice representing 32 bytes.
  #[inline]
  pub fn try_new(value: &str) -> Result<Self, InvalidSolanaPubkeyError> {
    decode_base58_32(value)?;
    Ok(Self(Utf8Bytes::copy_from_str(value)))
  }

  /// Validates and adopts a [`Utf8Bytes`] handle as a [`SolanaPubkey`] without copying.
  #[inline]
  pub fn try_from_utf8(value: Utf8Bytes) -> Result<Self, InvalidSolanaPubkeyError> {
    decode_base58_32(value.as_str())?;
    Ok(Self(value))
  }

  /// Validates and borrows a static Base58 string slice without allocating.
  #[inline]
  pub const fn try_from_static(value: &'static str) -> Result<Self, InvalidSolanaPubkeyError> {
    match decode_base58_32(value) {
      Ok(_) => Ok(Self(Utf8Bytes::from_static(value))),
      Err(err) => Err(err),
    }
  }

  /// Returns `true` if `s` is a valid canonical Base58-encoded 32-byte Solana public key.
  #[inline]
  pub const fn is_valid_str(s: &str) -> bool {
    is_valid_solana_pubkey(s)
  }

  /// Returns the Base58 string slice.
  #[inline]
  pub fn as_str(&self) -> &str {
    self.0.as_str()
  }

  /// Decodes this validated public key into its 32-byte representation.
  #[inline]
  pub fn to_bytes(&self) -> [u8; 32] {
    // Construction invariants guarantee canonical 32-byte Base58.
    decode_base58_32(self.0.as_str()).unwrap_or([0u8; 32])
  }

  /// Consumes `self` and returns the inner [`Utf8Bytes`].
  #[inline]
  pub fn into_inner(self) -> Utf8Bytes {
    self.0
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Deref for SolanaPubkey {
  type Target = str;

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.0.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl AsRef<str> for SolanaPubkey {
  #[inline]
  fn as_ref(&self) -> &str {
    self.0.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl Borrow<str> for SolanaPubkey {
  #[inline]
  fn borrow(&self) -> &str {
    self.0.as_str()
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl fmt::Display for SolanaPubkey {
  #[inline]
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.0.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl From<SolanaPubkey> for Utf8Bytes {
  #[inline]
  fn from(pubkey: SolanaPubkey) -> Self {
    pubkey.0
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TryFrom<&str> for SolanaPubkey {
  type Error = InvalidSolanaPubkeyError;

  #[inline]
  fn try_from(s: &str) -> Result<Self, InvalidSolanaPubkeyError> {
    Self::try_new(s)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TryFrom<Utf8Bytes> for SolanaPubkey {
  type Error = InvalidSolanaPubkeyError;

  #[inline]
  fn try_from(s: Utf8Bytes) -> Result<Self, InvalidSolanaPubkeyError> {
    Self::try_from_utf8(s)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl TryFrom<std::string::String> for SolanaPubkey {
  type Error = InvalidSolanaPubkeyError;

  #[inline]
  fn try_from(s: std::string::String) -> Result<Self, InvalidSolanaPubkeyError> {
    decode_base58_32(s.as_str())?;
    Ok(Self(crate::utf8_from_string(s)))
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl FromStr for SolanaPubkey {
  type Err = InvalidSolanaPubkeyError;

  #[inline]
  fn from_str(s: &str) -> Result<Self, InvalidSolanaPubkeyError> {
    Self::try_new(s)
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PartialEq<str> for SolanaPubkey {
  #[inline]
  fn eq(&self, other: &str) -> bool {
    self.0 == other
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PartialEq<&str> for SolanaPubkey {
  #[inline]
  fn eq(&self, other: &&str) -> bool {
    self.0 == *other
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PartialEq<SolanaPubkey> for str {
  #[inline]
  fn eq(&self, other: &SolanaPubkey) -> bool {
    other.0 == self
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl PartialEq<SolanaPubkey> for &str {
  #[inline]
  fn eq(&self, other: &SolanaPubkey) -> bool {
    other.0 == *self
  }
}

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
const _: () = {
  use serde::{
    Deserializer, Serializer,
    de::{Error as DeError, Visitor},
  };

  impl Serialize for SolanaPubkey {
    #[inline]
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
      serializer.serialize_str(self.0.as_str())
    }
  }

  impl<'de> Deserialize<'de> for SolanaPubkey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
      struct SolanaPubkeyVisitor;

      impl Visitor<'_> for SolanaPubkeyVisitor {
        type Value = SolanaPubkey;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
          formatter.write_str("a canonical Base58-encoded 32-byte Solana public key")
        }

        fn visit_str<E: DeError>(self, value: &str) -> Result<Self::Value, E> {
          SolanaPubkey::try_new(value).map_err(|_| {
            E::custom(format_args!(
              "invalid Base58 32-byte Solana public key `{value}`"
            ))
          })
        }

        fn visit_string<E: DeError>(self, value: std::string::String) -> Result<Self::Value, E> {
          SolanaPubkey::try_from(value)
            .map_err(|_| E::custom("invalid Base58 32-byte Solana public key"))
        }
      }

      deserializer.deserialize_string(SolanaPubkeyVisitor)
    }
  }
};

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Base58-encoded 64-byte Ed25519 signature string carried in signed Pacifica requests.
  SolanaSignature
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl SolanaSignature {
  /// Validates and constructs a [`SolanaSignature`] from a canonical 64-byte Base58 string slice.
  #[inline]
  pub fn try_new(value: &str) -> Result<Self, InvalidSolanaSignatureError> {
    decode_base58_64(value)?;
    Ok(Self(Utf8Bytes::copy_from_str(value)))
  }

  /// Validates and adopts a [`Utf8Bytes`] handle as a [`SolanaSignature`] without copying.
  #[inline]
  pub fn try_from_utf8(value: Utf8Bytes) -> Result<Self, InvalidSolanaSignatureError> {
    decode_base58_64(value.as_str())?;
    Ok(Self(value))
  }

  /// Returns `true` if `s` is a valid canonical Base58-encoded 64-byte Ed25519 signature.
  #[inline]
  pub const fn is_valid_str(s: &str) -> bool {
    is_valid_solana_signature(s)
  }

  /// Returns `true` if this signature string decodes to a canonical 64-byte Ed25519 signature.
  #[inline]
  pub fn is_valid(&self) -> bool {
    Self::is_valid_str(self.as_str())
  }

  /// Decodes this signature into raw 64 bytes if valid Base58.
  #[inline]
  pub fn to_bytes(&self) -> Result<[u8; 64], InvalidSolanaSignatureError> {
    decode_base58_64(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Case-sensitive Pacifica market or asset symbol (for example, `BTC`, `ETH`, `SOL`).
  ///
  /// Symbols on Pacifica are strictly case-sensitive and must not be normalized.
  Symbol
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Client-assigned order identifier (`client_order_id` / `I`, canonically a hyphenated UUID).
  ClientOrderId
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl ClientOrderId {
  /// Validates and constructs a [`ClientOrderId`] formatted as a hyphenated 36-character UUID.
  #[inline]
  pub fn try_new_uuid(value: &str) -> Result<Self, InvalidUuidError> {
    if is_valid_uuid_str(value) {
      Ok(Self(Utf8Bytes::copy_from_str(value)))
    } else {
      Err(InvalidUuidError::new())
    }
  }

  /// Returns `true` if `s` is a valid hyphenated 36-character UUID string.
  #[inline]
  pub const fn is_valid_uuid_str(s: &str) -> bool {
    is_valid_uuid_str(s)
  }

  /// Returns `true` if the stored identifier is a valid hyphenated 36-character UUID.
  #[inline]
  pub fn is_valid_uuid(&self) -> bool {
    is_valid_uuid_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Pacifica Builder Program code attached to orders and approvals (`builder_code`).
  BuilderCode
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Opaque cursor string returned in paginated REST responses (`next_cursor`).
  Cursor
);

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Server-side order strategy identifier (`strategy_id` / `parent_id`, hyphenated UUID).
  StrategyId
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl StrategyId {
  /// Validates and constructs a [`StrategyId`] formatted as a hyphenated 36-character UUID.
  #[inline]
  pub fn try_new_uuid(value: &str) -> Result<Self, InvalidUuidError> {
    if is_valid_uuid_str(value) {
      Ok(Self(Utf8Bytes::copy_from_str(value)))
    } else {
      Err(InvalidUuidError::new())
    }
  }

  /// Returns `true` if `s` is a valid hyphenated 36-character UUID string.
  #[inline]
  pub const fn is_valid_uuid_str(s: &str) -> bool {
    is_valid_uuid_str(s)
  }

  /// Returns `true` if the stored identifier is a valid hyphenated 36-character UUID.
  #[inline]
  pub fn is_valid_uuid(&self) -> bool {
    is_valid_uuid_str(self.as_str())
  }
}

#[cfg(any(feature = "std", feature = "alloc"))]
string_id_newtype!(
  /// Client-supplied request correlation identifier for WebSocket trading RPCs (`id`, UUID).
  WsRequestId
);

#[cfg(any(feature = "std", feature = "alloc"))]
impl WsRequestId {
  /// Validates and constructs a [`WsRequestId`] formatted as a hyphenated 36-character UUID.
  #[inline]
  pub fn try_new_uuid(value: &str) -> Result<Self, InvalidUuidError> {
    if is_valid_uuid_str(value) {
      Ok(Self(Utf8Bytes::copy_from_str(value)))
    } else {
      Err(InvalidUuidError::new())
    }
  }

  /// Returns `true` if the stored identifier is a valid hyphenated 36-character UUID.
  #[inline]
  pub fn is_valid_uuid(&self) -> bool {
    is_valid_uuid_str(self.as_str())
  }
}
