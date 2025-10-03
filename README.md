# AsterDex Futures Trading API Client

A Rust client for AsterDex Futures, providing both REST API and WebSocket functionality for trading operations, real-time market data, and order management.

## Quick Start Example

```rust
use asterdex_api::RestClient;
use rust_decimal::Decimal;
use std::str::FromStr;

#[tokio::main]
async fn main() -> anyhow::Result<()> {

    tracing_subscriber::fmt::init();
    
    let client = RestClient::new_asterdex(
        "your_signer_address".to_string(),
        "your_private_key".to_string(),
    )?;
    
    // WebSockets
    let price = client.get_realtime_market_price("ETHUSDT").await?;
    println!("Current ETH price: {}", price);
    
    // Market buy order
    let quantity = Decimal::from_str("0.01")?;
    client.place_market_order("ETHUSDT", "BUY", quantity, "my_order_1").await?;
    println!("Market order placed successfully!");
    
    // Check open orders
    let orders = client.get_open_orders("ETHUSDT").await?;
    println!("Open orders: {}", orders.len());
    
    Ok(())
}

## API Methods

### Order Management

- `place_limit_order()` - Place a limit order
- `place_market_order()` - Place a market order
- `place_stop_market_order()` - Place a stop-loss order
- `place_take_profit_market_order()` - Place a take-profit order

### Order Queries

- `get_open_orders()` - Get all open orders for a symbol
- `get_order_status()` - Get status of a specific order
- `cancel_all_orders()` - Cancel all open orders for a symbol
- `cancel_order_by_client_id()` - Cancel a specific order by client ID

### Market Data

- `get_current_market_price()` - Get current market price (HTTP)
- `get_realtime_market_price()` - Get real-time price using WebSocket (Recommended)

### Real-time Data (WebSocket)

- `WebSocketClient::new()` - Create WebSocket client
- `subscribe_ticker_stream()` - Subscribe to real-time price updates
- `subscribe_depth_stream()` - Subscribe to order book updates
- `get_realtime_price()` - Get real-time price using WebSocket

### Configuration

- **WebSocket is the default** for real-time price data
- **HTTP fallback** available for simple use cases
- **Lower latency** with WebSocket connections

## Example Strategy

There's a simple `DualLimitStrategy` in `src/strategy.rs` that places buy/sell orders around the market price, then sets stop-loss and take-profit when one fills.

**⚠️ Warning**: This is just an example - don't use it for real trading!
