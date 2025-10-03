pub mod types;
pub mod api;
pub mod strategy;
pub mod bot;
pub mod config;

use std::env;
use std::sync::Arc;
use crate::config::*;

#[derive(Debug, Clone)]
pub struct AsterConfig {
    pub signer: Arc<String>,
    pub private_key: Arc<String>,
    pub ws_base_url: Arc<String>,
    pub api_base_url: Arc<String>,
    pub symbol: Arc<String>,
    pub stop_loss_pct: f64,
    pub take_profit_pct: f64,
    pub position_size: f64,
    pub depth_stream: Arc<String>,
    pub ticker_stream: Arc<String>,
    pub order_endpoint: Arc<String>,
    pub content_type: Arc<String>,
    pub user_agent: Arc<String>,
    pub recv_window_ms: u64,
    pub http_timeout_secs: u64,
    pub api_timeout_secs: u64,
    pub open_orders_endpoint: Arc<String>,
    pub order_status_endpoint: Arc<String>,
    pub ticker_price_endpoint: Arc<String>,
}

impl AsterConfig {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv_override();
        
        // Load required credentials from .env
        let signer = env::var("SIGNER").expect("SIGNER environment variable is required");
        let private_key = env::var("PRIVATE_KEY").expect("PRIVATE_KEY environment variable is required");
        
        // Shared constants 
        let ws_base_url = DEFAULT_WS_BASE_URL;
        let api_base_url = DEFAULT_BASE_URL;
        let symbol = DEFAULT_SYMBOL;
        
        // Strategy params
        let stop_loss_pct = DEFAULT_STOP_LOSS_PCT;
        let take_profit_pct = DEFAULT_TAKE_PROFIT_PCT;
        let position_size = DEFAULT_POSITION_SIZE;
        
        // WebSocket stream params
        let depth_stream = DEPTH_STREAM;
        let ticker_stream = TICKER_STREAM;
        
        // Endpoints
        let order_endpoint = ORDER_ENDPOINT;
        let open_orders_endpoint = OPEN_ORDERS_ENDPOINT;
        let order_status_endpoint = ORDER_STATUS_ENDPOINT;
        let ticker_price_endpoint = TICKER_PRICE_ENDPOINT;
        
        // Headers
        let content_type = CONTENT_TYPE;
        let user_agent = USER_AGENT;
        
        // API config
        let recv_window_ms = RECV_WINDOW_MS;
        let http_timeout_secs = HTTP_TIMEOUT_SECS;
        let api_timeout_secs = API_TIMEOUT_SECS;
        
        Self {
            signer: Arc::new(signer),
            private_key: Arc::new(private_key),
            ws_base_url: Arc::new(ws_base_url.to_string()),
            api_base_url: Arc::new(api_base_url.to_string()),
            symbol: Arc::new(symbol.to_string()),
            stop_loss_pct,
            take_profit_pct,
            position_size,
            depth_stream: Arc::new(depth_stream.to_string()),
            ticker_stream: Arc::new(ticker_stream.to_string()),
            order_endpoint: Arc::new(order_endpoint.to_string()),
            content_type: Arc::new(content_type.to_string()),
            user_agent: Arc::new(user_agent.to_string()),
            recv_window_ms,
            http_timeout_secs,
            api_timeout_secs,
            open_orders_endpoint: Arc::new(open_orders_endpoint.to_string()),
            order_status_endpoint: Arc::new(order_status_endpoint.to_string()),
            ticker_price_endpoint: Arc::new(ticker_price_endpoint.to_string()),
        }
    }
}


