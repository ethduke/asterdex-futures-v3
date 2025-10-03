use asterdex_futures::{AsterConfig, bot::TradingBot};
use anyhow::Result;
use tracing::{info, error, warn};

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt::init();
    
    info!("Starting AsterDex Futures Trading Bot");
    
    // Load config
    let config = match AsterConfig::from_env() {
        config => {
            info!("Configuration loaded successfully");
            config
        }
    };
    
    info!("  Symbol: {}", config.symbol);
    info!("  Stop Loss: {}%", config.stop_loss_pct);
    info!("  Take Profit: {}%", config.take_profit_pct);
    info!("  Position Size: {}", config.position_size);
    info!("  API Base URL: {}", config.api_base_url);
    info!("  WebSocket URL: {}", config.ws_base_url);
    
    info!("Initializing trading bot...");
    let mut bot = TradingBot::new(config)?;
    
    info!("Trading bot initialized successfully");
    info!("Starting bot execution...");
    
    if let Err(e) = bot.run().await {
        error!("Bot encountered an error: {}", e);
        warn!("Bot execution terminated due to error");
        return Err(e);
    }
    
    info!("Trading bot finished successfully");
    Ok(())
}
