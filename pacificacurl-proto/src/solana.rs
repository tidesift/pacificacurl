//! Pure zero-crypto Solana Anchor `deposit` instruction data and account-meta builder.
//!
//! Constructs the exact 16-byte Anchor instruction buffer (`DEPOSIT_DISCRIMINATOR ||
//! amount_base_units.to_le_bytes()`) and ordered account metadata without coupling to any Solana
//! RPC or cryptographic runtime.

use std::vec::Vec;

use pacificacurl_types::{
  DepositInstructionParams, SolanaPubkey,
  solana::{
    CENTRAL_STATE, DEPOSIT_DISCRIMINATOR, MIN_DEPOSIT_USDC_BASE_UNITS, PACIFICA_VAULT, PROGRAM_ID,
    USDC_MINT,
  },
};
use vitrina::View;

use crate::error::EncodeError;

/// Canonical Solana SPL Token Program public key (`TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA`).
pub const SPL_TOKEN_PROGRAM_ID: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";

/// Transport-blind Solana instruction account metadata entry (mirroring `solana_instruction::AccountMeta`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct SolanaAccountMeta {
  /// Account public key.
  pubkey: SolanaPubkey,
  /// Whether this account must sign the Solana transaction.
  is_signer: bool,
  /// Whether this account is marked writable in the transaction.
  is_writable: bool,
}

impl SolanaAccountMeta {
  /// Constructs a writable account metadata entry.
  #[inline]
  pub const fn writable(pubkey: SolanaPubkey, is_signer: bool) -> Self {
    Self {
      pubkey,
      is_signer,
      is_writable: true,
    }
  }

  /// Constructs a read-only account metadata entry.
  #[inline]
  pub const fn readonly(pubkey: SolanaPubkey, is_signer: bool) -> Self {
    Self {
      pubkey,
      is_signer,
      is_writable: false,
    }
  }
}

/// Transport-blind Solana Anchor `deposit` instruction ready to hand to any Solana transaction
/// builder (`solana-sdk`, `gill`, or external hardware-wallet bridge).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AnchorDepositInstruction {
  program_id: SolanaPubkey,
  data: [u8; 16],
  accounts: Vec<SolanaAccountMeta>,
}

impl AnchorDepositInstruction {
  /// Constructs an [`AnchorDepositInstruction`] from its program ID, 16-byte payload, and
  /// ordered account metadata entries.
  #[inline]
  pub const fn new(
    program_id: SolanaPubkey,
    data: [u8; 16],
    accounts: Vec<SolanaAccountMeta>,
  ) -> Self {
    Self {
      program_id,
      data,
      accounts,
    }
  }

  /// Returns the target Pacifica Anchor program ID.
  #[inline]
  pub const fn program_id(&self) -> &SolanaPubkey {
    &self.program_id
  }

  /// Returns the 16-byte Borsh Anchor instruction payload
  /// (`DEPOSIT_DISCRIMINATOR || amount_base_units.to_le_bytes()`).
  #[inline]
  pub const fn data(&self) -> &[u8; 16] {
    &self.data
  }

  /// Returns the ordered Solana account metadata entries.
  #[inline]
  pub fn accounts(&self) -> &[SolanaAccountMeta] {
    self.accounts.as_slice()
  }
}

/// Validates that `amount_base_units >= MIN_DEPOSIT_USDC_BASE_UNITS` ($10 USDC) and encodes the
/// exact 16-byte Solana Anchor `deposit` instruction payload.
#[inline]
pub const fn encode_deposit_instruction_data(
  amount_base_units: u64,
) -> Result<[u8; 16], EncodeError> {
  if amount_base_units < MIN_DEPOSIT_USDC_BASE_UNITS {
    return Err(EncodeError::DepositBelowMinimum {
      actual: amount_base_units,
      minimum: MIN_DEPOSIT_USDC_BASE_UNITS,
    });
  }
  let amt = amount_base_units.to_le_bytes();
  Ok([
    DEPOSIT_DISCRIMINATOR[0],
    DEPOSIT_DISCRIMINATOR[1],
    DEPOSIT_DISCRIMINATOR[2],
    DEPOSIT_DISCRIMINATOR[3],
    DEPOSIT_DISCRIMINATOR[4],
    DEPOSIT_DISCRIMINATOR[5],
    DEPOSIT_DISCRIMINATOR[6],
    DEPOSIT_DISCRIMINATOR[7],
    amt[0],
    amt[1],
    amt[2],
    amt[3],
    amt[4],
    amt[5],
    amt[6],
    amt[7],
  ])
}

/// Builds a complete transport-blind [`AnchorDepositInstruction`] from `params` and the derived
/// Anchor `__event_authority` PDA public key (caller supplies the derived PDA so Layer 1A carries
/// zero SHA-256 / curve25519 crypto).
pub fn build_deposit_instruction(
  params: &DepositInstructionParams,
  event_authority: SolanaPubkey,
) -> Result<AnchorDepositInstruction, EncodeError> {
  let data = encode_deposit_instruction_data(params.amount_base_units())?;
  let program_id = match params.program_id() {
    Some(id) => id.clone(),
    None => SolanaPubkey::try_from_static(PROGRAM_ID)?,
  };
  let central_state = match params.central_state() {
    Some(id) => id.clone(),
    None => SolanaPubkey::try_from_static(CENTRAL_STATE)?,
  };
  let vault = match params.vault() {
    Some(id) => id.clone(),
    None => SolanaPubkey::try_from_static(PACIFICA_VAULT)?,
  };
  let mint = match params.mint() {
    Some(id) => id.clone(),
    None => SolanaPubkey::try_from_static(USDC_MINT)?,
  };
  let token_program = SolanaPubkey::try_from_static(SPL_TOKEN_PROGRAM_ID)?;

  let accounts = std::vec![
    SolanaAccountMeta::writable(params.depositor().clone(), true),
    SolanaAccountMeta::writable(params.depositor_token_account().clone(), false),
    SolanaAccountMeta::writable(central_state, false),
    SolanaAccountMeta::writable(vault, false),
    SolanaAccountMeta::readonly(token_program, false),
    SolanaAccountMeta::readonly(mint, false),
    SolanaAccountMeta::readonly(event_authority, false),
    SolanaAccountMeta::readonly(program_id.clone(), false),
  ];

  Ok(AnchorDepositInstruction::new(program_id, data, accounts))
}
