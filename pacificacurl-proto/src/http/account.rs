//! Transport-blind Pacifica account, unified margin, Builder Program, agent key, API config key,
//! subaccount, Lake vault, and 2FA REST operations.

use pacificacurl_types::{
  ApiResponse, Cursor, DeciCredits, Empty, SolanaPubkey, ThinVec, TimestampMs, Utf8Bytes,
  rest::{
    account::{
      AccountFundingHistoryItem, AccountInfo, AccountLoanInfo, AccountSettings, ApiKeyInfo,
      ApproveBuilderCodeRequest, BalanceHistoryItem, BindAgentWalletRequest, BuilderApproval,
      CreateApiKeyRequest, CreateSubaccountRequest, EquityHistoryPoint, Position,
      RevokeApiKeyRequest, RevokeBuilderCodeRequest, SpotWithdrawRequest, SubaccountInfo,
      SubaccountSpotTransferRequest, SubaccountTransferRequest, TwoFactorStatusResponse,
      UpdateAccountSettingsRequest, UpdateAutoLendingRequest, UpdateIsolatedMarginRequest,
      UpdateLeverageRequest, UpdateMarginModeRequest, UpdateSpotSettingsRequest, WithdrawRequest,
    },
    trading::SignedEnvelope,
    vault::{
      ClaimLakeManagerRequest, ClaimLakeReferralCodeRequest, CreateLakeRequest,
      LakeBlacklistRequest, LakeDepositRequest, LakeInfo, LakeListResponse, LakeMaxLeverageRequest,
      LakeWhitelistRequest, LakeWithdrawRequest, UpdateLakeDepositCapRequest,
    },
  },
};
use tidecurl_utils::{EncodedBody, HttpMethod, JsonCodec, QueryBuilder, utf8_from_string};
use vitrina::View;

use crate::{
  error::{DecodeError, EncodeError},
  http::{
    market::encode_bodyless_get,
    operation::{
      AuthRequirement, EncodedRequest, HttpOperation, decode_pacifica_envelope,
      decode_pacifica_response, decode_pacifica_void,
    },
    trading::encode_signed_post,
  },
};

/// Fetches account balance, equity, margin, and active counts (`GET /account?account=...[&full=true]`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetAccountInfo {
  /// Target account Solana public key.
  account: SolanaPubkey,
  /// When `true`, includes `print_order_equity` and `total_account_equity`.
  #[view(option, default(value = None))]
  full: Option<bool>,
}

impl HttpOperation for GetAccountInfo {
  type Response = AccountInfo;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    if let Some(full) = self.full {
      query.push_str("full", if full { "true" } else { "false" });
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/account")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Fetches account privacy, auto-lending, margin, and spot settings (`GET /account/settings`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetAccountSettings {
  /// Target account Solana public key.
  account: SolanaPubkey,
}

impl HttpOperation for GetAccountSettings {
  type Response = AccountSettings;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/account/settings")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Fetches open perpetual positions (`GET /positions?account=...`), preserving `last_order_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetPositions {
  /// Target account Solana public key.
  account: SolanaPubkey,
}

impl HttpOperation for GetPositions {
  type Response = ApiResponse<ThinVec<Position>>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/positions")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_envelope(status, body, codec)
  }
}

/// Fetches account funding payment history (`GET /funding/history`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetAccountFundingHistory {
  /// Target account Solana public key.
  account: SolanaPubkey,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetAccountFundingHistory {
  type Response = ApiResponse<ThinVec<AccountFundingHistoryItem>>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    if let Some(ref cur) = self.cursor {
      query.push_str("cursor", cur.as_str());
    }
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/funding/history")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_envelope(status, body, codec)
  }
}

/// Fetches account equity / PnL history (`GET /portfolio`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(attrs(inline)), with(attrs(inline)), get(const, attrs(inline)))]
pub struct GetEquityHistory {
  /// Target account Solana public key.
  account: SolanaPubkey,
  /// Required time range label (`"1d"`, `"7d"`, `"14d"`, `"30d"`, `"all"`).
  #[view(new(into), get(const = false))]
  time_range: Utf8Bytes,
  /// Optional lower timestamp bound in Unix milliseconds.
  #[view(option, default(value = None))]
  start_time: Option<TimestampMs>,
  /// Optional upper timestamp bound in Unix milliseconds.
  #[view(option, default(value = None))]
  end_time: Option<TimestampMs>,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
}

impl HttpOperation for GetEquityHistory {
  type Response = ThinVec<EquityHistoryPoint>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.time_range.is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "portfolio time_range must not be empty",
      )));
    }
    if let (Some(start), Some(end)) = (self.start_time, self.end_time)
      && start > end
    {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "portfolio start_time must be <= end_time",
      )));
    }
    if self.limit == Some(0) {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "portfolio limit must be greater than zero",
      )));
    }
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    query.push_str("time_range", self.time_range.as_str());
    if let Some(start) = self.start_time {
      query.push_i64("start_time", start.as_millis());
    }
    if let Some(end) = self.end_time {
      query.push_i64("end_time", end.as_millis());
    }
    if let Some(ref cur) = self.cursor {
      query.push_str("cursor", cur.as_str());
    }
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/portfolio")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Fetches account balance ledger history (`GET /account/balance/history`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(
  new(const, attrs(inline)),
  with(attrs(inline)),
  get(const, attrs(inline))
)]
pub struct GetBalanceHistory {
  /// Target account Solana public key.
  account: SolanaPubkey,
  /// Optional pagination cursor.
  #[view(option, default(value = None))]
  cursor: Option<Cursor>,
  /// Optional page size limit.
  #[view(option, default(value = None))]
  limit: Option<u32>,
  /// When `true`, includes trade events in addition to transfers and payouts.
  #[view(option, default(value = None))]
  include_trades: Option<bool>,
}

impl HttpOperation for GetBalanceHistory {
  type Response = ApiResponse<ThinVec<BalanceHistoryItem>>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    if let Some(ref cur) = self.cursor {
      query.push_str("cursor", cur.as_str());
    }
    if let Some(limit) = self.limit {
      query.push_u64("limit", u64::from(limit));
    }
    if let Some(include_trades) = self.include_trades {
      query.push_str(
        "include_trades",
        if include_trades { "true" } else { "false" },
      );
    }
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/account/balance/history")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_envelope(status, body, codec)
  }
}

/// Fetches account money-market borrow/supply loan state (`GET /account/loan`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetAccountLoanInfo {
  /// Target account Solana public key.
  account: SolanaPubkey,
}

impl HttpOperation for GetAccountLoanInfo {
  type Response = AccountLoanInfo;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/account/loan")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Lists approved Builder Program codes for `account` (`GET /account/builder_codes/approvals`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetBuilderApprovals {
  /// Target account Solana public key.
  account: SolanaPubkey,
}

impl HttpOperation for GetBuilderApprovals {
  type Response = ThinVec<BuilderApproval>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/account/builder_codes/approvals")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Lists subaccounts owned by `account` (`GET /account/subaccount/list`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct GetSubaccountList {
  /// Parent account Solana public key.
  account: SolanaPubkey,
}

impl HttpOperation for GetSubaccountList {
  type Response = ThinVec<SubaccountInfo>;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    let mut query = QueryBuilder::new();
    query.push_str("account", self.account.as_str());
    Ok(encode_bodyless_get(
      utf8_from_string(query.finish("/account/subaccount/list")),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Lists available Lake vaults (`GET /lake/list`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default, View)]
#[view(view = copy, new(const, attrs(inline)))]
pub struct GetLakeList;

impl HttpOperation for GetLakeList {
  type Response = LakeListResponse;

  fn encode<C: JsonCodec>(&self, _codec: &C) -> Result<EncodedRequest, EncodeError> {
    Ok(encode_bodyless_get(
      Utf8Bytes::from_static("/lake/list"),
      DeciCredits::ONE_CREDIT,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

macro_rules! signed_void_post_op {
  (
    $(#[$meta:meta])*
    $op:ident,
    path = $path:literal,
    payload = $payload:ty
  ) => {
    $(#[$meta])*
    #[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
    #[view(new(const, attrs(inline)), get(const, attrs(inline)))]
    pub struct $op {
      /// Signed Pacifica request envelope.
      envelope: SignedEnvelope<$payload>,
    }

    impl HttpOperation for $op {
      type Response = ();

      fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
        encode_signed_post($path, &self.envelope, DeciCredits::ONE_CREDIT, codec)
      }

      fn decode<C: JsonCodec>(
        &self,
        status: u16,
        body: &[u8],
        codec: &C,
      ) -> Result<Self::Response, DecodeError> {
        decode_pacifica_void(status, body, codec)
      }
    }
  };
}

signed_void_post_op!(
  /// Approves a Builder Program code and maximum fee rate (`POST /account/builder_codes/approve`).
  PostApproveBuilderCode,
  path = "/account/builder_codes/approve",
  payload = ApproveBuilderCodeRequest
);
signed_void_post_op!(
  /// Revokes an approved Builder Program code (`POST /account/builder_codes/revoke`).
  PostRevokeBuilderCode,
  path = "/account/builder_codes/revoke",
  payload = RevokeBuilderCodeRequest
);
signed_void_post_op!(
  /// Binds a delegated Ed25519 API Agent Wallet (`POST /agent/bind`).
  PostBindAgentWallet,
  path = "/agent/bind",
  payload = BindAgentWalletRequest
);
signed_void_post_op!(
  /// Revokes an API Config Key (`POST /account/api_keys/revoke`).
  PostRevokeApiKey,
  path = "/account/api_keys/revoke",
  payload = RevokeApiKeyRequest
);
signed_void_post_op!(
  /// Updates per-symbol maximum leverage (`POST /account/leverage`).
  PostUpdateLeverage,
  path = "/account/leverage",
  payload = UpdateLeverageRequest
);
signed_void_post_op!(
  /// Updates per-symbol cross/isolated margin mode (`POST /account/margin`).
  PostUpdateMarginMode,
  path = "/account/margin",
  payload = UpdateMarginModeRequest
);
signed_void_post_op!(
  /// Adds or removes isolated position margin (`POST /account/isolated_margin`).
  PostUpdateIsolatedMargin,
  path = "/account/isolated_margin",
  payload = UpdateIsolatedMarginRequest
);
signed_void_post_op!(
  /// Requests a signed off-chain USDC withdrawal (`POST /account/withdraw`).
  PostWithdraw,
  path = "/account/withdraw",
  payload = WithdrawRequest
);
signed_void_post_op!(
  /// Requests a signed spot asset withdrawal (`POST /account/spot/withdraw`).
  PostSpotWithdraw,
  path = "/account/spot/withdraw",
  payload = SpotWithdrawRequest
);
signed_void_post_op!(
  /// Updates spot asset unified-margin collateral eligibility (`POST /account/spot/settings`).
  PostUpdateSpotSettings,
  path = "/account/spot/settings",
  payload = UpdateSpotSettingsRequest
);
signed_void_post_op!(
  /// Toggles money-market auto-lending (`POST /account/auto_lending`).
  PostUpdateAutoLending,
  path = "/account/auto_lending",
  payload = UpdateAutoLendingRequest
);
signed_void_post_op!(
  /// Updates account privacy / auto-lending preferences (`POST /account/settings`).
  PostUpdateAccountSettings,
  path = "/account/settings",
  payload = UpdateAccountSettingsRequest
);
signed_void_post_op!(
  /// Transfers USDC between main account and subaccount (`POST /account/subaccount/transfer`).
  PostSubaccountTransfer,
  path = "/account/subaccount/transfer",
  payload = SubaccountTransferRequest
);
signed_void_post_op!(
  /// Transfers a spot asset between main account and subaccount (`POST /account/subaccount/spot_transfer`).
  PostSubaccountSpotTransfer,
  path = "/account/subaccount/spot_transfer",
  payload = SubaccountSpotTransferRequest
);
signed_void_post_op!(
  /// Claims a Lake vault referral code (`POST /lake/claim_referral_code`).
  PostClaimLakeReferralCode,
  path = "/lake/claim_referral_code",
  payload = ClaimLakeReferralCodeRequest
);
signed_void_post_op!(
  /// Deposits USDC into a Lake vault (`POST /lake/deposit`).
  PostLakeDeposit,
  path = "/lake/deposit",
  payload = LakeDepositRequest
);
signed_void_post_op!(
  /// Claims manager authority over a Lake vault (`POST /lake/claim_manager`).
  PostClaimLakeManager,
  path = "/lake/claim_manager",
  payload = ClaimLakeManagerRequest
);
signed_void_post_op!(
  /// Withdraws USDC from a Lake vault (`POST /lake/withdraw`).
  PostLakeWithdraw,
  path = "/lake/withdraw",
  payload = LakeWithdrawRequest
);
signed_void_post_op!(
  /// Updates a Lake vault's deposit cap (`POST /lake/update_deposit_cap`).
  PostUpdateLakeDepositCap,
  path = "/lake/update_deposit_cap",
  payload = UpdateLakeDepositCapRequest
);
signed_void_post_op!(
  /// Adds addresses to a Lake vault whitelist (`POST /lake/add_whitelist`).
  PostAddLakeWhitelist,
  path = "/lake/add_whitelist",
  payload = LakeWhitelistRequest
);
signed_void_post_op!(
  /// Removes addresses from a Lake vault whitelist (`POST /lake/remove_whitelist`).
  PostRemoveLakeWhitelist,
  path = "/lake/remove_whitelist",
  payload = LakeWhitelistRequest
);
signed_void_post_op!(
  /// Adds symbols or addresses to a Lake vault blacklist (`POST /lake/add_blacklist`).
  PostAddLakeBlacklist,
  path = "/lake/add_blacklist",
  payload = LakeBlacklistRequest
);
signed_void_post_op!(
  /// Removes symbols or addresses from a Lake vault blacklist (`POST /lake/remove_blacklist`).
  PostRemoveLakeBlacklist,
  path = "/lake/remove_blacklist",
  payload = LakeBlacklistRequest
);
signed_void_post_op!(
  /// Adds a per-symbol max leverage cap to a Lake vault (`POST /lake/add_max_leverage`).
  PostAddLakeMaxLeverage,
  path = "/lake/add_max_leverage",
  payload = LakeMaxLeverageRequest
);
signed_void_post_op!(
  /// Removes a per-symbol max leverage cap from a Lake vault (`POST /lake/remove_max_leverage`).
  PostRemoveLakeMaxLeverage,
  path = "/lake/remove_max_leverage",
  payload = LakeMaxLeverageRequest
);

/// Creates a new API Config Key (`POST /account/api_keys/create`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateApiKey {
  /// Signed create API key envelope.
  envelope: SignedEnvelope<CreateApiKeyRequest>,
}

impl HttpOperation for PostCreateApiKey {
  type Response = ApiKeyInfo;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_signed_post(
      "/account/api_keys/create",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Lists active API Config Keys (`POST /account/api_keys`, `type: "list_api_keys"`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostListApiKeys {
  /// Signed empty payload envelope.
  envelope: SignedEnvelope<Empty>,
}

impl HttpOperation for PostListApiKeys {
  type Response = ThinVec<ApiKeyInfo>;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_signed_post(
      "/account/api_keys",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Creates a new Lake vault (`POST /lake/create`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateLake {
  /// Signed Lake creation envelope.
  envelope: SignedEnvelope<CreateLakeRequest>,
}

impl HttpOperation for PostCreateLake {
  type Response = LakeInfo;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.envelope.data().name().is_empty() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "lake name must not be empty",
      )));
    }
    encode_signed_post(
      "/lake/create",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Queries two-factor authentication status (`POST /account/2fa/status`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostTwoFactorStatus {
  /// Signed empty payload envelope.
  envelope: SignedEnvelope<Empty>,
}

impl HttpOperation for PostTwoFactorStatus {
  type Response = TwoFactorStatusResponse;

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    encode_signed_post(
      "/account/2fa/status",
      &self.envelope,
      DeciCredits::ONE_CREDIT,
      codec,
    )
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_response(status, body, codec)
  }
}

/// Links a new subaccount with mutual Ed25519 signatures (`POST /account/subaccount/create`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, View)]
#[view(new(const, attrs(inline)), get(const, attrs(inline)))]
pub struct PostCreateSubaccount {
  /// Dual-signed subaccount creation payload.
  request: CreateSubaccountRequest,
}

impl HttpOperation for PostCreateSubaccount {
  type Response = ();

  fn encode<C: JsonCodec>(&self, codec: &C) -> Result<EncodedRequest, EncodeError> {
    if self.request.main_account() == self.request.subaccount() {
      return Err(EncodeError::InvalidParameter(Utf8Bytes::from_static(
        "subaccount must differ from main_account",
      )));
    }
    self.request.main_signature().to_bytes()?;
    self.request.subaccount_signature().to_bytes()?;
    let bytes = codec.encode_vec(&self.request)?;
    Ok(EncodedRequest::new(
      HttpMethod::Post,
      Utf8Bytes::from_static("/account/subaccount/create"),
      EncodedBody::Json(bytes),
      AuthRequirement::DualSignedSubaccount,
      DeciCredits::ONE_CREDIT,
      false,
    ))
  }

  fn decode<C: JsonCodec>(
    &self,
    status: u16,
    body: &[u8],
    codec: &C,
  ) -> Result<Self::Response, DecodeError> {
    decode_pacifica_void(status, body, codec)
  }
}
