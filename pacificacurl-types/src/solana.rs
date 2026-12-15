//! Solana Anchor deposit program constants and deposit instruction parameter model.
//!
//! Pacifica deposits settle on-chain through Anchor program [`PROGRAM_ID`](crate::solana::PROGRAM_ID). Instruction byte
//! serialization and PDA derivation live in `pacificacurl-proto`; this module holds the pure
//! Layer 0 constants and wire parameter struct without coupling to any Solana RPC runtime.

#[cfg(all(feature = "serde", any(feature = "std", feature = "alloc")))]
use serde::{Deserialize, Serialize};
#[cfg(any(feature = "std", feature = "alloc"))]
use vitrina::View;

#[cfg(any(feature = "std", feature = "alloc"))]
use crate::{decimal::Decimal, ids::SolanaPubkey};

/// Pacifica Solana Anchor deposit program ID.
pub const PROGRAM_ID: &str = "PCFA5iYgmqK6MqPhWNKg7Yv7auX7VZ4Cx7T1eJyrAMH";

/// Pacifica Anchor `CENTRAL_STATE` account public key.
pub const CENTRAL_STATE: &str = "9Gdmhq4Gv1LnNMp7aiS1HSVd7pNnXNMsbuXALCQRmGjY";

/// Pacifica Anchor `PACIFICA_VAULT` USDC token vault public key.
pub const PACIFICA_VAULT: &str = "72R843XwZxqWhsJceARQQTTbYtWy6Zw9et2YV4FpRHTa";

/// Solana mainnet SPL `USDC_MINT` public key.
pub const USDC_MINT: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";

/// Anchor event-authority PDA seed (`"__event_authority"`).
pub const EVENT_AUTHORITY_SEED: &[u8] = b"__event_authority";

/// Anchor instruction discriminator `sha256("global:deposit")[..8]`.
pub const DEPOSIT_DISCRIMINATOR: [u8; 8] = [0xf2, 0x23, 0xc6, 0x89, 0x52, 0xe1, 0xf2, 0xb6];

/// Decimal precision of SPL USDC on Solana (`6` decimal places).
pub const USDC_DECIMALS: u8 = 6;

/// Minimum on-chain USDC deposit in base units (`10_000_000` = `10.000000` USDC).
pub const MIN_DEPOSIT_USDC_BASE_UNITS: u64 = 10_000_000;

/// Pure Layer 0 parameters describing a Solana Anchor `deposit` instruction into Pacifica.
///
/// The actual Anchor instruction buffer (`DEPOSIT_DISCRIMINATOR || amount_base_units.to_le_bytes()`)
/// and account-meta list are constructed in `pacificacurl-proto`.
#[cfg(any(feature = "std", feature = "alloc"))]
#[cfg_attr(docsrs, doc(cfg(any(feature = "std", feature = "alloc"))))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "strict-serde", serde(deny_unknown_fields))]
pub struct DepositInstructionParams {
  /// Signer and owner wallet initiating the on-chain USDC deposit.
  depositor: SolanaPubkey,
  /// Depositor's SPL USDC associated token account (ATA) supplying the funds.
  depositor_token_account: SolanaPubkey,
  /// Deposit amount in 6-decimal USDC base units (minimum [`MIN_DEPOSIT_USDC_BASE_UNITS`]).
  amount_base_units: u64,
  /// Optional override for the Anchor program ID (defaults to [`PROGRAM_ID`] when `None`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  program_id: Option<SolanaPubkey>,
  /// Optional override for the central state account (defaults to [`CENTRAL_STATE`] when `None`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  central_state: Option<SolanaPubkey>,
  /// Optional override for the vault token account (defaults to [`PACIFICA_VAULT`] when `None`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  vault: Option<SolanaPubkey>,
  /// Optional override for the SPL token mint (defaults to [`USDC_MINT`] when `None`).
  #[view(option, default(value = None))]
  #[cfg_attr(
    feature = "serde",
    serde(default, skip_serializing_if = "Option::is_none")
  )]
  mint: Option<SolanaPubkey>,
}

#[cfg(any(feature = "std", feature = "alloc"))]
impl DepositInstructionParams {
  /// Returns `true` if `amount_base_units` meets or exceeds [`MIN_DEPOSIT_USDC_BASE_UNITS`] ($10 USDC).
  #[inline]
  pub const fn meets_minimum(&self) -> bool {
    self.amount_base_units >= MIN_DEPOSIT_USDC_BASE_UNITS
  }

  /// Converts `amount_base_units` to a human-readable [`Decimal`] USDC value (`scale = 6`).
  #[inline]
  pub fn amount_usdc(&self) -> Option<Decimal> {
    Decimal::from_scaled_u64(self.amount_base_units, USDC_DECIMALS)
  }
}
