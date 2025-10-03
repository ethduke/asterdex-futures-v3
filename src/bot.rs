use crate::api::RestClient;
use crate::strategy::DualLimitStrategy;
use crate::types::StrategyConfig;
use crate::AsterConfig;
use crate::config::*;
use anyhow::Result;
use rust_decimal::Decimal;
use std::str::FromStr;
use tracing::{error, info};

pub struct TradingBot {
    strategy: DualLimitStrategy,
    config: AsterConfig,
    is_restarting: bool,
}

impl TradingBot {
    pub fn new(config: AsterConfig) -> Result<Self> {

        let rest_client = RestClient::new(
            config.api_base_url.clone(),
            config.signer.clone(),
            config.private_key.clone(),
            config.order_endpoint.clone(),
            config.content_type.clone(),
            config.user_agent.clone(),
            config.recv_window_ms,
            config.http_timeout_secs,
            config.api_timeout_secs,
            config.open_orders_endpoint.clone(),
            config.order_status_endpoint.clone(),
            config.ticker_price_endpoint.clone(),
        )?;

        let strategy_config = StrategyConfig {
            price_offset_pct: DEFAULT_PRICE_OFFSET_PCT,
            stop_loss_pct: config.stop_loss_pct,
            take_profit_pct: config.take_profit_pct,
            position_size: Decimal::from_str(&config.position_size.to_string()).unwrap_or(Decimal::ZERO),
            use_realtime_price: false,
        };


        let strategy = DualLimitStrategy::new(
            strategy_config,
            rest_client,
            config.symbol.clone(),
        );

        Ok(Self {
            strategy,
            config,
            is_restarting: false,
        })
    }

    pub async fn run(&mut self) -> Result<()> {
        info!("Starting trading bot for symbol: {}", self.config.symbol.as_str());
        

        self.strategy.active_orders.clear();
        info!("Cleared existing active orders");
        

        if let Err(e) = self.strategy.execute_dual_limit_strategy().await {
            error!("Initial strategy execution failed: {}", e);
            return Err(e);
        }
        
        info!("Initial dual limit orders placed successfully");
        info!("Bot is now running continuously - monitoring for order executions...");
        
        tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
        
        info!("Bot is now running and will monitor for order executions...");
        info!("Current active orders: {}", self.strategy.active_orders.len());
        info!("Strategy state: {:?}", self.strategy.state);
        

        loop {
            if let Err(e) = self.check_and_handle_order_executions().await {
                error!("Error checking order executions: {}", e);
            }
            
            tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;
        }
    }

    async fn check_and_handle_order_executions(&mut self) -> Result<()> {

        let open_orders = self.strategy.client.get_open_orders(self.config.symbol.as_str()).await?;
        
        info!("Checking {} active orders against {} open orders", 
              self.strategy.active_orders.len(), open_orders.len());
        

        let mut executed_orders = Vec::new();
        
        for (order_id, _order_info) in &self.strategy.active_orders {
            let mut order_found = false;
            for open_order in &open_orders {
                if let Some(client_order_id) = open_order.get("clientOrderId").and_then(|v| v.as_str()) {
                    if client_order_id == order_id {
                        order_found = true;
                        info!("Order {} still active", order_id);
                        break;
                    }
                }
            }
            
            if !order_found {
                info!("Order {} not found in open orders - likely executed", order_id);
                executed_orders.push(order_id.clone());
            }
        }
        
        for executed_order_id in executed_orders {
            info!("Processing executed order: {}", executed_order_id);
            if let Err(e) = self.handle_position_execution(&executed_order_id).await {
                error!("Error handling order execution: {}", e);
            }
        }
        
        Ok(())
    }

    async fn handle_position_execution(&mut self, executed_order_id: &str) -> Result<()> {
        info!("Handling position execution: {}", executed_order_id);
        
        if executed_order_id.starts_with("sl_") || executed_order_id.starts_with("tp_") {
            // stop-loss or take-profit execution - position is closed
            info!("Position closed by stop-loss or take-profit: {}", executed_order_id);

            // Prevent multiple simultaneous restarts
            if self.is_restarting {
                info!("Strategy restart already in progress, skipping");
                return Ok(());
            }
            
            self.is_restarting = true;
            
            // Cancel all orders and clear active orders
            self.strategy.client.cancel_all_orders(self.config.symbol.as_str()).await?;
            self.strategy.active_orders.clear();
            
            // Get current market price and place new dual orders
            let market_price = if self.strategy.config.use_realtime_price {
                self.strategy.client.get_realtime_market_price(self.config.symbol.as_str()).await?
            } else {
                self.strategy.client.get_current_market_price(self.config.symbol.as_str()).await?
            };
            self.strategy.place_new_dual_orders_around_price(market_price).await?;
            
            self.is_restarting = false;
            info!("Strategy restarted with new dual limit orders");
        } else {
            if let Err(e) = self.strategy.handle_order_execution(executed_order_id).await {
                error!("Error handling order execution: {}", e);
                return Err(e);
            }
        }
        
        Ok(())
    }
}
