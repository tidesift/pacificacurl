//! Zero-crypto Pacifica recursive key-sorted canonical JSON builder, flattened `SignedEnvelope`
//! wire encoder, Solana hardware-wallet off-chain message framing, and external [`PacificaSigner`]
//! boundary.
//!
//! No Ed25519 or cryptographic key primitives live in `pacificacurl-proto` Layer 1A. Callers
//! implement [`PacificaSigner`] to sign the exact canonical UTF-8 JSON bytes prepared here.

use std::vec::Vec;
#[cfg(feature = "serde")]
use std::{collections::BTreeMap, string::String};

use pacificacurl_types::{OperationType, SolanaPubkey, SolanaSignature, TimestampMs};
#[cfg(feature = "serde")]
use pacificacurl_types::{
  Utf8Bytes,
  rest::{
    account::CreateSubaccountRequest,
    trading::{BatchAction, BatchOrderRequest, SignedEnvelope, SigningDocument},
  },
};
#[cfg(feature = "serde")]
use serde::{
  Deserialize, Deserializer, Serialize, Serializer,
  de::{Error as DeError, MapAccess, SeqAccess, Visitor},
  ser::{SerializeMap, SerializeSeq},
};
#[cfg(feature = "serde")]
use tidecurl_utils::JsonCodec;

#[cfg(feature = "serde")]
use crate::error::EncodeError;
use crate::{error::SigningError, network::SOLANA_OFFCHAIN_MESSAGE_PREFIX};

/// Prepends Solana's hardware-wallet off-chain signing prefix (`\xffsolana offchain`) onto
/// `canonical_payload`.
pub fn frame_hardware_wallet_message(canonical_payload: &[u8]) -> Vec<u8> {
  let mut out = Vec::with_capacity(
    SOLANA_OFFCHAIN_MESSAGE_PREFIX
      .len()
      .saturating_add(canonical_payload.len()),
  );
  out.extend_from_slice(SOLANA_OFFCHAIN_MESSAGE_PREFIX);
  out.extend_from_slice(canonical_payload);
  out
}

/// Complete, validated Ed25519 signing request passed across the [`PacificaSigner`] boundary.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PacificaSignRequest {
  operation_type: OperationType,
  timestamp: TimestampMs,
  expiry_window: u64,
  canonical_payload: Vec<u8>,
  hardware_wallet: bool,
}

impl PacificaSignRequest {
  /// Constructs a [`PacificaSignRequest`] from pre-built canonical JSON bytes.
  #[inline]
  pub const fn new(
    operation_type: OperationType,
    timestamp: TimestampMs,
    expiry_window: u64,
    canonical_payload: Vec<u8>,
  ) -> Self {
    Self {
      operation_type,
      timestamp,
      expiry_window,
      canonical_payload,
      hardware_wallet: false,
    }
  }

  /// Marks this request for hardware-wallet off-chain message framing (`\xffsolana offchain`).
  #[inline]
  #[must_use]
  pub const fn with_hardware_wallet(mut self, enabled: bool) -> Self {
    self.hardware_wallet = enabled;
    self
  }

  /// Returns the Pacifica [`OperationType`] being signed.
  #[inline]
  pub const fn operation_type(&self) -> OperationType {
    self.operation_type
  }

  /// Returns the signing timestamp in Unix milliseconds.
  #[inline]
  pub const fn timestamp(&self) -> TimestampMs {
    self.timestamp
  }

  /// Returns the signature validity window in milliseconds.
  #[inline]
  pub const fn expiry_window(&self) -> u64 {
    self.expiry_window
  }

  /// Returns whether Solana hardware-wallet off-chain prefix framing is enabled.
  #[inline]
  pub const fn is_hardware_wallet(&self) -> bool {
    self.hardware_wallet
  }

  /// Returns the recursively key-sorted compact UTF-8 JSON signing bytes.
  #[inline]
  pub fn canonical_payload(&self) -> &[u8] {
    self.canonical_payload.as_slice()
  }

  /// Returns the exact bytes to pass to Ed25519 signing (applying [`frame_hardware_wallet_message`]
  /// when `is_hardware_wallet()` is `true`).
  pub fn signing_bytes(&self) -> Vec<u8> {
    if self.hardware_wallet {
      frame_hardware_wallet_message(self.canonical_payload.as_slice())
    } else {
      self.canonical_payload.clone()
    }
  }
}

/// Zero-crypto external Ed25519 signer boundary for Pacifica (supporting main wallets, bound
/// delegated API Agent Keys, and hardware-wallet signers).
pub trait PacificaSigner {
  /// Returns the main Solana account public key owning the Pacifica account.
  fn account(&self) -> SolanaPubkey;

  /// Returns the bound delegated agent wallet public key when signing via an API Agent Key, or
  /// `None` when signing directly with the main account keypair.
  #[inline]
  fn agent_wallet(&self) -> Option<SolanaPubkey> {
    None
  }

  /// Returns `true` if this signer requires Solana hardware-wallet off-chain prefix framing.
  #[inline]
  fn uses_hardware_wallet_prefix(&self) -> bool {
    false
  }

  /// Signs `request` with Ed25519 and returns the Base58-encoded 64-byte [`SolanaSignature`].
  fn sign_ed25519(&self, request: &PacificaSignRequest) -> Result<SolanaSignature, SigningError>;
}

/// Feature-unification-proof recursive key-sorted JSON AST (`BTreeMap` keys are always sorted in
/// ascending UTF-8 lexicographical order regardless of downstream `serde_json/preserve_order`).
#[cfg(feature = "serde")]
#[derive(Debug, Clone, PartialEq, Eq)]
enum CanonicalJsonValue {
  Null,
  Bool(bool),
  I64(i64),
  U64(u64),
  Str(String),
  Array(Vec<Self>),
  Object(BTreeMap<String, Self>),
}

#[cfg(feature = "serde")]
impl Serialize for CanonicalJsonValue {
  fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    match self {
      Self::Null => serializer.serialize_unit(),
      Self::Bool(v) => serializer.serialize_bool(*v),
      Self::I64(v) => serializer.serialize_i64(*v),
      Self::U64(v) => serializer.serialize_u64(*v),
      Self::Str(v) => serializer.serialize_str(v),
      Self::Array(items) => {
        let mut seq = serializer.serialize_seq(Some(items.len()))?;
        for item in items {
          seq.serialize_element(item)?;
        }
        seq.end()
      }
      Self::Object(entries) => {
        let mut map = serializer.serialize_map(Some(entries.len()))?;
        for (k, v) in entries {
          map.serialize_entry(k, v)?;
        }
        map.end()
      }
    }
  }
}

#[cfg(feature = "serde")]
impl<'de> Deserialize<'de> for CanonicalJsonValue {
  fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
    struct CanonicalVisitor;

    impl<'de> Visitor<'de> for CanonicalVisitor {
      type Value = CanonicalJsonValue;

      fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("a deterministic canonical JSON value")
      }

      fn visit_unit<E: DeError>(self) -> Result<Self::Value, E> {
        Ok(CanonicalJsonValue::Null)
      }

      fn visit_none<E: DeError>(self) -> Result<Self::Value, E> {
        Ok(CanonicalJsonValue::Null)
      }

      fn visit_bool<E: DeError>(self, v: bool) -> Result<Self::Value, E> {
        Ok(CanonicalJsonValue::Bool(v))
      }

      fn visit_i64<E: DeError>(self, v: i64) -> Result<Self::Value, E> {
        Ok(CanonicalJsonValue::I64(v))
      }

      fn visit_u64<E: DeError>(self, v: u64) -> Result<Self::Value, E> {
        Ok(CanonicalJsonValue::U64(v))
      }

      fn visit_str<E: DeError>(self, v: &str) -> Result<Self::Value, E> {
        Ok(CanonicalJsonValue::Str(String::from(v)))
      }

      fn visit_string<E: DeError>(self, v: String) -> Result<Self::Value, E> {
        Ok(CanonicalJsonValue::Str(v))
      }

      fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
        while let Some(elem) = seq.next_element()? {
          items.push(elem);
        }
        Ok(CanonicalJsonValue::Array(items))
      }

      fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = BTreeMap::new();
        while let Some((k, v)) = map.next_entry::<String, CanonicalJsonValue>()? {
          entries.insert(k, v);
        }
        Ok(CanonicalJsonValue::Object(entries))
      }
    }

    deserializer.deserialize_any(CanonicalVisitor)
  }
}

#[cfg(feature = "serde")]
fn to_canonical_value<T: Serialize, C: JsonCodec>(
  value: &T,
  codec: &C,
) -> Result<CanonicalJsonValue, tidecurl_utils::JsonError> {
  let raw = codec.encode_vec(value)?;
  codec.decode_slice(&raw)
}

/// Serializes a Pacifica [`SigningDocument`] into recursively key-sorted compact UTF-8 JSON bytes
/// with zero whitespace (`{"data":{...},"expiry_window":...,"timestamp":...,"type":"..."}`).
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
pub fn canonicalize_signing_document<T: Serialize, C: JsonCodec>(
  document: &SigningDocument<T>,
  codec: &C,
) -> Result<Vec<u8>, SigningError> {
  if document.expiry_window() == 0 {
    return Err(SigningError::InvalidExpiryWindow);
  }
  let canonical = to_canonical_value(document, codec)?;
  codec.encode_vec(&canonical).map_err(SigningError::from)
}

#[cfg(feature = "serde")]
fn flatten_signed_envelope_value<T: Serialize, C: JsonCodec>(
  envelope: &SignedEnvelope<T>,
  codec: &C,
) -> Result<CanonicalJsonValue, EncodeError> {
  envelope.signature().to_bytes()?;
  let CanonicalJsonValue::Object(mut fields) = to_canonical_value(envelope.data(), codec)? else {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "signed envelope payload must serialize to a JSON object",
    )));
  };
  fields.insert(
    String::from("account"),
    CanonicalJsonValue::Str(String::from(envelope.account().as_str())),
  );
  if let Some(agent) = envelope.agent_wallet() {
    fields.insert(
      String::from("agent_wallet"),
      CanonicalJsonValue::Str(String::from(agent.as_str())),
    );
  }
  fields.insert(
    String::from("signature"),
    CanonicalJsonValue::Str(String::from(envelope.signature().as_str())),
  );
  fields.insert(
    String::from("timestamp"),
    CanonicalJsonValue::I64(envelope.timestamp().as_millis()),
  );
  if let Some(window) = envelope.expiry_window() {
    if window == 0 {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "expiry_window must be greater than zero milliseconds",
      )));
    }
    fields.insert(
      String::from("expiry_window"),
      CanonicalJsonValue::U64(window),
    );
  }
  Ok(CanonicalJsonValue::Object(fields))
}

/// Encodes a [`SignedEnvelope`] into Pacifica's flattened REST POST JSON body
/// (`{"account": ..., "agent_wallet"?: ..., "signature": ..., "timestamp": ..., "expiry_window"?: ..., ...payload}`).
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
pub fn encode_signed_envelope_body<T: Serialize, C: JsonCodec>(
  envelope: &SignedEnvelope<T>,
  codec: &C,
) -> Result<Vec<u8>, EncodeError> {
  let flattened = flatten_signed_envelope_value(envelope, codec)?;
  codec.encode_vec(&flattened).map_err(EncodeError::from)
}

/// Encodes a [`BatchOrderRequest`] for `POST /api/v1/orders/batch`, flattening each individually
/// signed [`BatchAction`] into `{"type": "<op>", "data": { ...flattened_envelope }}`.
#[cfg(feature = "serde")]
pub(crate) fn encode_batch_orders_body<C: JsonCodec>(
  batch: &BatchOrderRequest,
  codec: &C,
) -> Result<Vec<u8>, EncodeError> {
  if !(1..=10).contains(&batch.actions().len()) {
    return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
      "batch order request must contain between 1 and 10 actions",
    )));
  }
  let mut encoded_actions = Vec::with_capacity(batch.actions().len());
  for action in batch.actions() {
    let (op, data) = match action {
      BatchAction::CreateLimit(env) => ("Create", flatten_signed_envelope_value(env, codec)?),
      BatchAction::CreateMarket(env) => {
        ("CreateMarket", flatten_signed_envelope_value(env, codec)?)
      }
      BatchAction::Edit(env) => {
        let edit = env.data();
        if edit.order_id().is_some() == edit.client_order_id().is_some() {
          return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
            "edit_order requires exactly one of order_id or client_order_id",
          )));
        }
        ("Edit", flatten_signed_envelope_value(env, codec)?)
      }
      BatchAction::Cancel(env) => ("Cancel", flatten_signed_envelope_value(env, codec)?),
      BatchAction::CancelStop(env) => (
        "CancelStopOrder",
        flatten_signed_envelope_value(env, codec)?,
      ),
      BatchAction::CancelAll(_) => {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "cancel-all is not supported in a batch order request",
        )));
      }
      _ => {
        return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
          "unsupported batch action variant",
        )));
      }
    };
    let mut entry = BTreeMap::new();
    entry.insert(String::from("data"), data);
    entry.insert(
      String::from("type"),
      CanonicalJsonValue::Str(String::from(op)),
    );
    encoded_actions.push(CanonicalJsonValue::Object(entry));
  }
  let mut root = BTreeMap::new();
  root.insert(
    String::from("actions"),
    CanonicalJsonValue::Array(encoded_actions),
  );
  codec
    .encode_vec(&CanonicalJsonValue::Object(root))
    .map_err(EncodeError::from)
}

/// Canonicalizes `data` inside a [`SigningDocument`], signs it via `signer`, verifies the returned
/// Base58 64-byte [`SolanaSignature`], and constructs a [`SignedEnvelope`].
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
pub fn sign_envelope<T: Serialize, S: PacificaSigner + ?Sized, C: JsonCodec>(
  signer: &S,
  operation_type: OperationType,
  data: T,
  timestamp: TimestampMs,
  expiry_window: u64,
  codec: &C,
) -> Result<SignedEnvelope<T>, SigningError> {
  let doc = SigningDocument::new(&data, expiry_window, timestamp, operation_type);
  let canonical = canonicalize_signing_document(&doc, codec)?;
  let req = PacificaSignRequest::new(operation_type, timestamp, expiry_window, canonical)
    .with_hardware_wallet(signer.uses_hardware_wallet_prefix());
  let signature = signer.sign_ed25519(&req)?;
  signature.to_bytes()?;
  let mut env = SignedEnvelope::new(signer.account(), signature, timestamp, data)
    .with_expiry_window(expiry_window);
  if let Some(agent) = signer.agent_wallet() {
    env = env.with_agent_wallet(agent);
  }
  Ok(env)
}

#[cfg(feature = "serde")]
#[derive(Serialize)]
struct SubaccountInitiatePayload<'a> {
  account: &'a SolanaPubkey,
}

#[cfg(feature = "serde")]
#[derive(Serialize)]
struct SubaccountConfirmPayload<'a> {
  signature: &'a SolanaSignature,
}

/// Dual-signs a [`CreateSubaccountRequest`] for `POST /api/v1/account/subaccount/create`:
/// `main_signer` signs `subaccount_initiate` (`{"account": subaccount}`), and `sub_signer` signs
/// `subaccount_confirm` (`{"signature": main_signature}`).
#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
pub fn sign_subaccount_create<M, Sub, C>(
  main_signer: &M,
  sub_signer: &Sub,
  timestamp: TimestampMs,
  expiry_window: u64,
  codec: &C,
) -> Result<CreateSubaccountRequest, SigningError>
where
  M: PacificaSigner + ?Sized,
  Sub: PacificaSigner + ?Sized,
  C: JsonCodec,
{
  let main_account = main_signer.account();
  let subaccount = sub_signer.account();
  if main_account == subaccount {
    return Err(SigningError::InvalidParameter(Utf8Bytes::from_static(
      "subaccount public key must differ from main_account",
    )));
  }

  let init_doc = SigningDocument::new(
    SubaccountInitiatePayload {
      account: &subaccount,
    },
    expiry_window,
    timestamp,
    OperationType::SubaccountInitiate,
  );
  let init_bytes = canonicalize_signing_document(&init_doc, codec)?;
  let init_req = PacificaSignRequest::new(
    OperationType::SubaccountInitiate,
    timestamp,
    expiry_window,
    init_bytes,
  )
  .with_hardware_wallet(main_signer.uses_hardware_wallet_prefix());
  let main_sig = main_signer.sign_ed25519(&init_req)?;
  main_sig.to_bytes()?;

  let confirm_doc = SigningDocument::new(
    SubaccountConfirmPayload {
      signature: &main_sig,
    },
    expiry_window,
    timestamp,
    OperationType::SubaccountConfirm,
  );
  let confirm_bytes = canonicalize_signing_document(&confirm_doc, codec)?;
  let confirm_req = PacificaSignRequest::new(
    OperationType::SubaccountConfirm,
    timestamp,
    expiry_window,
    confirm_bytes,
  )
  .with_hardware_wallet(sub_signer.uses_hardware_wallet_prefix());
  let sub_sig = sub_signer.sign_ed25519(&confirm_req)?;
  sub_sig.to_bytes()?;

  Ok(
    CreateSubaccountRequest::new(main_account, subaccount, main_sig, sub_sig, timestamp)
      .with_expiry_window(expiry_window),
  )
}
