//! Shared configuration constants

// API Config
pub const RECV_WINDOW_MS: u64 = 50000;
pub const HTTP_TIMEOUT_SECS: u64 = 30;
pub const API_TIMEOUT_SECS: u64 = 60;

// Endpoints
pub const DEFAULT_BASE_URL: &str = "https://fapi.asterdex.com/fapi/v3";
pub const ORDER_ENDPOINT: &str = "/order";
pub const OPEN_ORDERS_ENDPOINT: &str = "/openOrders";
pub const ORDER_STATUS_ENDPOINT: &str = "/order";
pub const TICKER_PRICE_ENDPOINT: &str = "/ticker/price";

// WebSocket Config
pub const DEFAULT_WS_BASE_URL: &str = "wss://fstream.asterdex.com";
pub const DEPTH_STREAM: &str = "depth20@100ms";
pub const TICKER_STREAM: &str = "ticker";

// Headers
pub const CONTENT_TYPE: &str = "application/x-www-form-urlencoded";
pub const USER_AGENT: &str = "RustApp/1.0";

// Order Types
pub const POSITION_SIDE_BOTH: &str = "BOTH";
pub const ORDER_TYPE_LIMIT: &str = "LIMIT";
pub const ORDER_TYPE_MARKET: &str = "MARKET";
pub const ORDER_TYPE_STOP_MARKET: &str = "STOP_MARKET";
pub const ORDER_TYPE_TAKE_PROFIT_MARKET: &str = "TAKE_PROFIT_MARKET";
pub const TIME_IN_FORCE_GTC: &str = "GTC";

// Boolean consts 
pub const BOOLEAN_TRUE: &str = "True";
pub const BOOLEAN_FALSE: &str = "False";

// Default Strategy Params
pub const DEFAULT_PRICE_OFFSET_PCT: f64 = 0.2;
pub const DEFAULT_STOP_LOSS_PCT: f64 = 0.4;
pub const DEFAULT_TAKE_PROFIT_PCT: f64 = 0.4;
pub const DEFAULT_POSITION_SIZE: f64 = 0.01;
pub const DEFAULT_SYMBOL: &str = "ETHUSDT";
