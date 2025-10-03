use anyhow::Result;
use ethers::signers::{LocalWallet, Signer};
use ethers::core::abi::{encode, Token};
use ethers::types::Address;
use ethers::utils::keccak256;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::{debug, error, info};
use tokio_tungstenite::{connect_async, tungstenite::Message};
use futures_util::{SinkExt, StreamExt};
use std::sync::mpsc;

use crate::config::*;

pub struct RestClient {
    pub base_url: Arc<String>,
    pub signer: Arc<String>,
    pub private_key: Arc<String>,
    pub order_endpoint: Arc<String>,
    pub content_type: Arc<String>,
    pub user_agent: Arc<String>,
    pub recv_window_ms: u64,
    pub http_timeout_secs: u64,
    pub api_timeout_secs: u64,
    pub open_orders_endpoint: Arc<String>,
    pub order_status_endpoint: Arc<String>,
    pub ticker_price_endpoint: Arc<String>,
    wallet: LocalWallet,
    http: reqwest::Client,
}

// ABI encode parameters exactly 
fn abi_encode_params(json_str: &str, signer: &str, nonce: u64) -> Result<Vec<u8>> {
    let signer_addr = Address::from_str(signer)?;
    let tokens = vec![
        Token::String(json_str.to_string()),
        Token::Address(signer_addr),
        Token::Address(signer_addr),
        Token::Uint(nonce.into()),
    ];
    let encoded = encode(&tokens);
    Ok(encoded)
}

impl RestClient {
    pub fn new(
        base_url: Arc<String>, 
        signer: Arc<String>, 
        private_key: Arc<String>, 
        order_endpoint: Arc<String>, 
        content_type: Arc<String>, 
        user_agent: Arc<String>,
        recv_window_ms: u64,
        http_timeout_secs: u64,
        api_timeout_secs: u64,
        open_orders_endpoint: Arc<String>,
        order_status_endpoint: Arc<String>,
        ticker_price_endpoint: Arc<String>,
    ) -> Result<Self> {
        let wallet: LocalWallet = private_key.as_str().parse()?;
        
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(http_timeout_secs))
            .build()?;
            
        Ok(Self {
            base_url,
            signer,
            private_key,
            order_endpoint,
            content_type,
            user_agent,
            recv_window_ms,
            http_timeout_secs,
            api_timeout_secs,
            open_orders_endpoint,
            order_status_endpoint,
            ticker_price_endpoint,
            wallet,
            http,
        })
    }

    /// A RestClient with default AsterDex configuration
    pub fn new_asterdex(
        signer: String,
        private_key: String,
    ) -> Result<Self> {
        Self::new(
            Arc::new(DEFAULT_BASE_URL.to_string()),
            Arc::new(signer),
            Arc::new(private_key),
            Arc::new(ORDER_ENDPOINT.to_string()),
            Arc::new(CONTENT_TYPE.to_string()),
            Arc::new(USER_AGENT.to_string()),
            RECV_WINDOW_MS,
            HTTP_TIMEOUT_SECS,
            API_TIMEOUT_SECS,
            Arc::new(OPEN_ORDERS_ENDPOINT.to_string()),
            Arc::new(ORDER_STATUS_ENDPOINT.to_string()),
            Arc::new(TICKER_PRICE_ENDPOINT.to_string()),
        )
    }

    fn nonce() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_micros() as u64
    }

    fn timestamp() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }


    fn trim_param(&self, params: &HashMap<String, Value>, nonce: u64) -> String {

        let mut sorted_params: BTreeMap<String, String> = BTreeMap::new();
        
        for (key, value) in params {
            match value {
                Value::String(s) => {
                    sorted_params.insert(key.clone(), s.clone());
                }
                Value::Number(n) => {
                    if let Some(i) = n.as_i64() {
                        sorted_params.insert(key.clone(), i.to_string());
                    } else if let Some(f) = n.as_f64() {
                        sorted_params.insert(key.clone(), f.to_string());
                    }
                }
                Value::Bool(b) => {
                    sorted_params.insert(key.clone(), if *b { "True".to_string() } else { "False".to_string() });
                }
                _ => {
                }
            }
        }
        
        let json_str = serde_json::to_string(&sorted_params).unwrap_or_default();
        let json_str = json_str.replace(' ', "").replace('\'', "\"");
        
        let encoded_data = abi_encode_params(&json_str, self.signer.as_str(), nonce).unwrap_or_default();
        
        let hash = keccak256(&encoded_data);
        
        hex::encode(hash)
    }

    async fn sign(&self, mut params: HashMap<String, Value>, nonce: u64) -> Result<HashMap<String, String>> {
        params.retain(|_, v| !v.is_null());
        
        params.insert("recvWindow".into(), json!(self.recv_window_ms));
        let timestamp = Self::timestamp();
        params.insert("timestamp".into(), json!(timestamp));
        
        let msg = self.trim_param(&params, nonce);
        
        let message_bytes = hex::decode(&msg)?;
        
        let signature = self.wallet.sign_message(&message_bytes).await?;
        
        params.insert("nonce".into(), json!(nonce));
        params.insert("user".into(), json!(self.signer.as_str()));
        params.insert("signer".into(), json!(self.signer.as_str()));
        
        let signature_hex = format!("0x{}", hex::encode(signature.to_vec()));
        params.insert("signature".into(), json!(signature_hex.clone()));
        
        let mut result: HashMap<String, String> = HashMap::new();
        for (key, value) in &params {
            if let Some(str_val) = value.as_str() {
                result.insert(key.clone(), str_val.to_string());
            } else if let Some(num_val) = value.as_number() {
                if let Some(int_val) = num_val.as_u64() {
                    result.insert(key.clone(), int_val.to_string());
                } else if let Some(float_val) = num_val.as_f64() {
                    result.insert(key.clone(), float_val.to_string());
                }
            } else if let Some(bool_val) = value.as_bool() {
                result.insert(key.clone(), if bool_val { "True".to_string() } else { "False".to_string() });
            }
        }
        
        Ok(result)
    }


    pub async fn place_limit_order(&self, symbol: &str, side: &str, quantity: Decimal, price: Decimal, client_order_id: &str) -> Result<()> {
        let nonce = Self::nonce();
        let mut params = HashMap::new();
        params.insert("symbol".into(), json!(symbol));
        params.insert("side".into(), json!(side));
        params.insert("positionSide".into(), json!(POSITION_SIDE_BOTH));
        params.insert("type".into(), json!(ORDER_TYPE_LIMIT));
        params.insert("timeInForce".into(), json!(TIME_IN_FORCE_GTC));
        params.insert("quantity".into(), json!(quantity.to_string()));
        params.insert("price".into(), json!(price.to_string()));
        params.insert("newClientOrderId".into(), json!(client_order_id));

        let signed = self.sign(params, nonce).await?;
        let url = format!("{}{}", self.base_url.as_str(), self.order_endpoint.as_str());
        let resp = self.http.post(&url).form(&signed).send().await?;
        let text = resp.text().await?;
        info!("Limit order API response: {}", text);
        
        if text.contains("orderId") || text.contains("success") {
            info!("Limit order placed successfully");
        } else {
            error!("Limit order placement failed: {}", text);
            return Err(anyhow::anyhow!("Order placement failed: {}", text));
        }
        
        Ok(())
    }

    pub async fn place_market_order(
        &self,
        symbol: &str,
        side: &str,
        quantity: Decimal,
        _client_order_id: &str,
        reduce_only: bool,
    ) -> Result<()> {
        info!("Starting market order placement for {} {} {}", side, quantity, symbol);
        
        let nonce = Self::nonce();
        let mut params = HashMap::new();
        params.insert("symbol".into(), json!(symbol));
        params.insert("side".into(), json!(side));
        params.insert("positionSide".into(), json!(POSITION_SIDE_BOTH));
        params.insert("type".into(), json!(ORDER_TYPE_MARKET));
        params.insert("quantity".into(), json!(quantity));
        params.insert("reduceOnly".into(), json!(if reduce_only { BOOLEAN_TRUE } else { BOOLEAN_FALSE }));

        debug!("Signing order parameters...");
        let signed = self.sign(params, nonce).await?;
        let url = format!("{}{}", self.base_url.as_str(), self.order_endpoint.as_str());
        
        debug!("Sending order to API: {}", url);
        
        let mut form_parts = Vec::new();
        for (key, value) in &signed {
            form_parts.push(format!("{}={}", key, value));
        }
        let form_body = form_parts.join("&");
        
        debug!("Form body length: {} chars", form_body.len());
        
        let timeout_duration = std::time::Duration::from_secs(self.api_timeout_secs);
        let resp = tokio::time::timeout(timeout_duration, async {
            self.http
                .post(&url)
                .header("Content-Type", self.content_type.as_str())
                .header("User-Agent", self.user_agent.as_str())
                .body(form_body)
                .send()
                .await
        }).await??;
        
        let status = resp.status();
        info!("Received response, status: {}", status);
        let response_text = resp.text().await?;
        debug!("Response body: {}", response_text);
        
        if !status.is_success() {
            return Err(anyhow::anyhow!("API request failed with status {}: {}", status, response_text));
        }
        
        if let Ok(response_json) = serde_json::from_str::<serde_json::Value>(&response_text) {
            if let Some(avg_price) = response_json.get("avgPrice").and_then(|p| p.as_str()) {
                if avg_price != "0.0000000" && !avg_price.is_empty() {
                    info!("Market order executed at price: {}", avg_price);
                }
            }
        }
        
        info!("Market order placed successfully");
        Ok(())
    }

    pub async fn place_stop_market_order(
        &self,
        symbol: &str,
        side: &str,
        quantity: Decimal,
        stop_price: Decimal,
        _client_order_id: &str,
        reduce_only: bool,
    ) -> Result<()> {
        let nonce = Self::nonce();
        let mut params = HashMap::new();
        params.insert("symbol".into(), json!(symbol));
        params.insert("side".into(), json!(side));
        params.insert("positionSide".into(), json!(POSITION_SIDE_BOTH));
        params.insert("type".into(), json!(ORDER_TYPE_STOP_MARKET));
        params.insert("quantity".into(), json!(quantity));
        params.insert("stopPrice".into(), json!(stop_price));
        params.insert("reduceOnly".into(), json!(if reduce_only { BOOLEAN_TRUE } else { BOOLEAN_FALSE }));

        let signed = self.sign(params, nonce).await?;
        let url = format!("{}{}", self.base_url.as_str(), self.order_endpoint.as_str());
        
        
        let mut form_parts = Vec::new();
        for (key, value) in &signed {
            form_parts.push(format!("{}={}", key, value));
        }
        let form_body = form_parts.join("&");
        
        let resp = self.http
            .post(&url)
            .header("Content-Type", self.content_type.as_str())
            .header("User-Agent", self.user_agent.as_str())
            .body(form_body)
            .send()
            .await?;
        let _text = resp.text().await?;
        info!("Stop loss order placed successfully");
        Ok(())
    }

    pub async fn place_take_profit_market_order(
        &self,
        symbol: &str,
        side: &str,
        quantity: Decimal,
        stop_price: Decimal,
        _client_order_id: &str,
        reduce_only: bool,
    ) -> Result<()> {
        let nonce = Self::nonce();
        let mut params = HashMap::new();
        params.insert("symbol".into(), json!(symbol));
        params.insert("side".into(), json!(side));
        params.insert("positionSide".into(), json!(POSITION_SIDE_BOTH));
        params.insert("type".into(), json!(ORDER_TYPE_TAKE_PROFIT_MARKET));
        params.insert("quantity".into(), json!(quantity));
        params.insert("stopPrice".into(), json!(stop_price));
        params.insert("reduceOnly".into(), json!(if reduce_only { BOOLEAN_TRUE } else { BOOLEAN_FALSE }));

        let signed = self.sign(params, nonce).await?;
        let url = format!("{}{}", self.base_url.as_str(), self.order_endpoint.as_str());
        
        
        let mut form_parts = Vec::new();
        for (key, value) in &signed {
            form_parts.push(format!("{}={}", key, value));
        }
        let form_body = form_parts.join("&");
        
        let resp = self.http
            .post(&url)
            .header("Content-Type", self.content_type.as_str())
            .header("User-Agent", self.user_agent.as_str())
            .body(form_body)
            .send()
            .await?;
        let _text = resp.text().await?;
        info!("Take profit order placed successfully");
        Ok(())
    }

    pub async fn get_open_orders(&self, symbol: &str) -> Result<Vec<serde_json::Value>> {
        let nonce = Self::nonce();
        let mut params = HashMap::new();
        params.insert("symbol".into(), json!(symbol));

        let signed = self.sign(params, nonce).await?;
        let url = format!("{}{}", self.base_url.as_str(), self.open_orders_endpoint.as_str());
        
        let timeout_duration = std::time::Duration::from_secs(self.api_timeout_secs);
        let resp = tokio::time::timeout(timeout_duration, async {
            self.http
                .get(&url)
                .header("Content-Type", self.content_type.as_str())
                .header("User-Agent", self.user_agent.as_str())
                .query(&signed)
                .send()
                .await
        }).await??;
        
        let text = resp.text().await?;
        let orders: Vec<serde_json::Value> = serde_json::from_str(&text)?;
        Ok(orders)
    }

    pub async fn get_order_status(&self, symbol: &str, order_id: u64) -> Result<serde_json::Value> {
        let nonce = Self::nonce();
        let mut params = HashMap::new();
        params.insert("symbol".into(), json!(symbol));
        params.insert("orderId".into(), json!(order_id));

        let signed = self.sign(params, nonce).await?;
        let url = format!("{}{}", self.base_url.as_str(), self.order_status_endpoint.as_str());
        
        let resp = self.http
            .get(&url)
            .header("Content-Type", self.content_type.as_str())
            .header("User-Agent", self.user_agent.as_str())
            .query(&signed)
            .send()
            .await?;
        
        let text = resp.text().await?;
        let order: serde_json::Value = serde_json::from_str(&text)?;
        Ok(order)
    }

    pub async fn cancel_all_orders(&self, symbol: &str) -> Result<()> {
        let nonce = Self::nonce();
        let mut params = HashMap::new();
        params.insert("symbol".into(), json!(symbol));

        let signed = self.sign(params, nonce).await?;
        let url = format!("{}{}", self.base_url.as_str(), self.open_orders_endpoint.as_str());
        
        let resp = self.http
            .delete(&url)
            .header("Content-Type", self.content_type.as_str())
            .header("User-Agent", self.user_agent.as_str())
            .query(&signed)
            .send()
            .await?;
        
        let text = resp.text().await?;
        info!("Cancel response: {}", text);
        info!("All open orders cancelled for {}", symbol);
        Ok(())
    }

    pub async fn cancel_order_by_client_id(&self, symbol: &str, client_order_id: &str) -> Result<()> {
        let nonce = Self::nonce();
        let mut params = HashMap::new();
        params.insert("symbol".into(), json!(symbol));
        params.insert("origClientOrderId".into(), json!(client_order_id));

        let signed = self.sign(params, nonce).await?;
        let url = format!("{}{}", self.base_url.as_str(), self.order_endpoint.as_str());
        
        let resp = self.http
            .delete(&url)
            .header("Content-Type", self.content_type.as_str())
            .header("User-Agent", self.user_agent.as_str())
            .query(&signed)
            .send()
            .await?;
        
        let text = resp.text().await?;
        info!("Cancel by client ID response: {}", text);
        Ok(())
    }

    pub async fn get_current_market_price(&self, symbol: &str) -> Result<rust_decimal::Decimal> {
        use std::str::FromStr;
        
        let url = format!("{}{}?symbol={}", self.base_url.as_str(), self.ticker_price_endpoint.as_str(), symbol);
        
        let resp = self.http
            .get(&url)
            .header("Content-Type", self.content_type.as_str())
            .header("User-Agent", self.user_agent.as_str())
            .send()
            .await?;
        
        let text = resp.text().await?;
        info!("Price API response: {}", text);
        
        if let Ok(price_data) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(price_str) = price_data.get("price").and_then(|p| p.as_str()) {
                return Ok(rust_decimal::Decimal::from_str(price_str)?);
            }
        }
        
        Err(anyhow::anyhow!("Failed to parse price from API response"))
    }
    
    pub async fn get_realtime_market_price(&self, symbol: &str) -> Result<rust_decimal::Decimal> {
        let ws_client = WebSocketClient::new(symbol);
        ws_client.get_realtime_price().await
    }

}

/// WebSocket client 
pub struct WebSocketClient {
    ws_url: String,
    symbol: String,
}

impl WebSocketClient {
    /// Create a new WebSocket client
    pub fn new(symbol: &str) -> Self {
        Self {
            ws_url: DEFAULT_WS_BASE_URL.to_string(),
            symbol: symbol.to_string(),
        }
    }

    /// Create a new WebSocket client with custom URL
    pub fn new_with_url(ws_url: &str, symbol: &str) -> Self {
        Self {
            ws_url: ws_url.to_string(),
            symbol: symbol.to_string(),
        }
    }

    pub async fn subscribe_ticker_stream(&self) -> Result<mpsc::Receiver<Decimal>> {
        let (tx, rx) = mpsc::channel();
        let symbol = self.symbol.clone();
        let ws_url = self.ws_url.clone();
        
        tokio::spawn(async move {
            if let Err(e) = Self::handle_ticker_stream(ws_url, symbol, tx).await {
                error!("WebSocket ticker stream error: {}", e);
            }
        });
        
        Ok(rx)
    }

    pub async fn subscribe_depth_stream(&self) -> Result<mpsc::Receiver<serde_json::Value>> {
        let (tx, rx) = mpsc::channel();
        let symbol = self.symbol.clone();
        let ws_url = self.ws_url.clone();
        
        tokio::spawn(async move {
            if let Err(e) = Self::handle_depth_stream(ws_url, symbol, tx).await {
                error!("WebSocket depth stream error: {}", e);
            }
        });
        
        Ok(rx)
    }

    async fn handle_ticker_stream(
        ws_url: String,
        symbol: String,
        tx: mpsc::Sender<Decimal>,
    ) -> Result<()> {
        let stream_name = format!("{}@{}", symbol.to_lowercase(), TICKER_STREAM);
        let url = format!("{}/ws/{}", ws_url, stream_name);
        
        info!("Connecting to WebSocket ticker stream: {}", url);
        
        let (ws_stream, _) = connect_async(&url).await?;
        let (mut write, mut read) = ws_stream.split();
        
        // Send subscription message
        let subscribe_msg = json!({
            "method": "SUBSCRIBE",
            "params": [stream_name],
            "id": 1
        });
        
        write.send(Message::Text(subscribe_msg.to_string())).await?;
        
        while let Some(msg) = read.next().await {
            match msg? {
                Message::Text(text) => {
                    if let Ok(data) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Some(price_str) = data.get("c").and_then(|p| p.as_str()) {
                            if let Ok(price) = Decimal::from_str(price_str) {
                                if let Err(_) = tx.send(price) {
                                    break; // Receiver dropped
                                }
                            }
                        }
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
        
        Ok(())
    }

    async fn handle_depth_stream(
        ws_url: String,
        symbol: String,
        tx: mpsc::Sender<serde_json::Value>,
    ) -> Result<()> {
        let stream_name = format!("{}@{}", symbol.to_lowercase(), DEPTH_STREAM);
        let url = format!("{}/ws/{}", ws_url, stream_name);
        
        info!("Connecting to WebSocket depth stream: {}", url);
        
        let (ws_stream, _) = connect_async(&url).await?;
        let (mut write, mut read) = ws_stream.split();
        
        let subscribe_msg = json!({
            "method": "SUBSCRIBE",
            "params": [stream_name],
            "id": 1
        });
        
        write.send(Message::Text(subscribe_msg.to_string())).await?;
        
        while let Some(msg) = read.next().await {
            match msg? {
                Message::Text(text) => {
                    if let Ok(data) = serde_json::from_str::<serde_json::Value>(&text) {
                        if let Err(_) = tx.send(data) {
                            break; // Receiver dropped
                        }
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
        
        Ok(())
    }

    pub async fn get_realtime_price(&self) -> Result<Decimal> {
        let rx = self.subscribe_ticker_stream().await?;
        
        match rx.recv() {
            Ok(price) => Ok(price),
            Err(_) => Err(anyhow::anyhow!("Failed to receive price from WebSocket")),
        }
    }
}
