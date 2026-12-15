//! WebSocket request, subscription, push channel, and trading RPC wire models (`/ws`).
//!
//! Pacifica serves all public market data streams, private account streams, heartbeat pings,
//! and low-latency trading RPCs over a single multiplexed WebSocket endpoint
//! (`wss://ws.pacifica.fi/ws`, with optional `?compress=deflate` raw DEFLATE compression).

/// Inbound WebSocket push messages, subscription acknowledgements, pong frames, and trading RPC
/// responses with rate-limit telemetry (`rl`).
pub mod message;

/// Outbound WebSocket subscription, unsubscription, ping, and signed trading RPC request frames.
pub mod request;

pub use message::{
  RateLimitState, WsAccountInfo, WsAccountLeverage, WsAccountLiquidation, WsAccountMargin,
  WsAccountOrderStrategyUpdate, WsAccountOrderUpdate, WsAccountPosition, WsAccountTrade,
  WsAccountTransfer, WsAccountTwapOrder, WsAccountTwapOrderUpdate, WsActionData, WsActionResponse,
  WsBbo, WsEnvelope, WsMessage, WsSpotBalance, WsTrade,
};
pub use request::{
  WsAccountSubscription, WsBatchOrderItem, WsBatchOrderParams, WsBookSubscription,
  WsCancelAllOrdersParams, WsCancelOrderParams, WsCandleSubscription, WsCreateMarketOrderParams,
  WsCreateOrderParams, WsEditOrderParams, WsRequest, WsSubscribeSource, WsSymbolSubscription,
  WsTradingAction, WsTradingRequest,
};
