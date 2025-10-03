use crate::api::RestClient;
use crate::types::{StrategyState, StrategyConfig, OrderInfo, OrderType};
use anyhow::Result;
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::info;

pub struct DualLimitStrategy {
    pub config: StrategyConfig,
    pub state: StrategyState,
    pub client: RestClient,
    symbol: Arc<String>,
    pub active_orders: HashMap<String, OrderInfo>,
}

impl DualLimitStrategy {
    pub fn new(config: StrategyConfig, client: RestClient, symbol: Arc<String>) -> Self {
        Self {
            config,
            state: StrategyState::WaitingForEntry,
            client,
            symbol,
            active_orders: HashMap::new(),
        }
    }



    pub async fn execute_dual_limit_strategy(&mut self) -> Result<()> {
        info!("Executing dual limit strategy for {}", self.symbol.as_str());
        
        let market_price = if self.config.use_realtime_price {
            self.client.get_realtime_market_price(self.symbol.as_str()).await?
        } else {
            self.client.get_current_market_price(self.symbol.as_str()).await?
        };
        info!("Current market price: {}", market_price);
        
        self.place_new_dual_orders_around_price(market_price).await?;
        
        self.state = StrategyState::WaitingForEntry;
        
        Ok(())
    }

    pub async fn handle_order_execution(&mut self, executed_order_id: &str) -> Result<()> {
        info!("Handling order execution: {}", executed_order_id);
        
        let (executed_price, executed_side) = {
            let executed_order = self.active_orders.get(executed_order_id)
                .ok_or_else(|| anyhow::anyhow!("Order not found: {}", executed_order_id))?;
            
            (executed_order.price, executed_order.side.clone())
        };
        
        info!("Order executed: {} at price {}", executed_side, executed_price);
        
        self.cancel_all_orders().await?;
        
        if executed_side == "BUY" {
            self.place_long_position_orders(executed_price).await?;
        } else {
            self.place_short_position_orders(executed_price).await?;
        }
        
        info!("Stop-loss and take-profit orders placed successfully");
        Ok(())
    }

    pub async fn place_new_dual_orders_around_price(&mut self, center_price: Decimal) -> Result<()> {
        let new_buy_price = center_price * (rust_decimal::Decimal::ONE - rust_decimal::Decimal::from_f64(self.config.price_offset_pct / 100.0).unwrap_or(rust_decimal::Decimal::ZERO));
        let new_sell_price = center_price * (rust_decimal::Decimal::ONE + rust_decimal::Decimal::from_f64(self.config.price_offset_pct / 100.0).unwrap_or(rust_decimal::Decimal::ZERO));
        
        let tick_size = Decimal::from_str("0.10")?;
        let new_buy_price = (new_buy_price / tick_size).round() * tick_size;
        let new_sell_price = (new_sell_price / tick_size).round() * tick_size;
        
        info!("New buy price: {}", new_buy_price);
        info!("New sell price: {}", new_sell_price);
        
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        
        let new_buy_order_id = format!("buy_{}", timestamp);
        self.client.place_limit_order(
            self.symbol.as_str(),
            "BUY",
            self.config.position_size,
            new_buy_price,
            &new_buy_order_id,
        ).await?;
        
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        
        let new_sell_order_id = format!("sell_{}", timestamp + 1);
        self.client.place_limit_order(
            self.symbol.as_str(),
            "SELL",
            self.config.position_size,
            new_sell_price,
            &new_sell_order_id,
        ).await?;
        
        self.active_orders.clear();
        self.active_orders.insert(new_buy_order_id.clone(), OrderInfo {
            client_order_id: new_buy_order_id.clone(),
            side: "BUY".to_string(),
            price: new_buy_price,
            quantity: self.config.position_size,
            order_type: OrderType::Limit,
        });
        
        self.active_orders.insert(new_sell_order_id.clone(), OrderInfo {
            client_order_id: new_sell_order_id.clone(),
            side: "SELL".to_string(),
            price: new_sell_price,
            quantity: self.config.position_size,
            order_type: OrderType::Limit,
        });
        
        Ok(())
    }

    async fn place_long_position_orders(&mut self, entry_price: Decimal) -> Result<()> {
        info!("Placing long position orders for entry price: {}", entry_price);
        
        let stop_loss_price = entry_price * (Decimal::ONE - Decimal::from_f64(self.config.stop_loss_pct / 100.0).unwrap_or(Decimal::ZERO));
        let take_profit_price = entry_price * (Decimal::ONE + Decimal::from_f64(self.config.take_profit_pct / 100.0).unwrap_or(Decimal::ZERO));
        
        let tick_size = Decimal::from_str("0.10")?;
        let stop_loss_price = (stop_loss_price / tick_size).round() * tick_size;
        let take_profit_price = (take_profit_price / tick_size).round() * tick_size;
        
        info!("Long position - Stop loss: {}, Take profit: {}", stop_loss_price, take_profit_price);
        
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        
        let stop_loss_id = format!("sl_long_{}", timestamp);
        let take_profit_id = format!("tp_long_{}", timestamp);
        
        self.client.place_stop_market_order(
            self.symbol.as_str(),
            "SELL",
            self.config.position_size,
            stop_loss_price,
            &stop_loss_id,
            true,
        ).await?;
        
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        
        self.client.place_take_profit_market_order(
            self.symbol.as_str(),
            "SELL",
            self.config.position_size,
            take_profit_price,
            &take_profit_id,
            true,
        ).await?;
        
        self.state = StrategyState::LongPosition {
            entry_price,
            stop_loss_id: stop_loss_id.clone(),
            take_profit_id: take_profit_id.clone(),
        };
        
        self.active_orders.clear();
        self.active_orders.insert(stop_loss_id.clone(), OrderInfo {
            client_order_id: stop_loss_id.clone(),
            side: "SELL".to_string(),
            price: stop_loss_price,
            quantity: self.config.position_size,
            order_type: OrderType::StopLoss,
        });
        
        self.active_orders.insert(take_profit_id.clone(), OrderInfo {
            client_order_id: take_profit_id.clone(),
            side: "SELL".to_string(),
            price: take_profit_price,
            quantity: self.config.position_size,
            order_type: OrderType::TakeProfit,
        });
        
        Ok(())
    }
    
    async fn place_short_position_orders(&mut self, entry_price: Decimal) -> Result<()> {
        info!("Placing short position orders for entry price: {}", entry_price);
        
        let stop_loss_price = entry_price * (Decimal::ONE + Decimal::from_f64(self.config.stop_loss_pct / 100.0).unwrap_or(Decimal::ZERO));
        let take_profit_price = entry_price * (Decimal::ONE - Decimal::from_f64(self.config.take_profit_pct / 100.0).unwrap_or(Decimal::ZERO));
        
        let tick_size = Decimal::from_str("0.10")?;
        let stop_loss_price = (stop_loss_price / tick_size).round() * tick_size;
        let take_profit_price = (take_profit_price / tick_size).round() * tick_size;
        
        info!("Short position - Stop loss: {}, Take profit: {}", stop_loss_price, take_profit_price);
        
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        
        let stop_loss_id = format!("sl_short_{}", timestamp);
        let take_profit_id = format!("tp_short_{}", timestamp);
        
        self.client.place_stop_market_order(
            self.symbol.as_str(),
            "BUY",
            self.config.position_size,
            stop_loss_price,
            &stop_loss_id,
            true, // reduce_only = true
        ).await?;
        
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        
        self.client.place_take_profit_market_order(
            self.symbol.as_str(),
            "BUY",
            self.config.position_size,
            take_profit_price,
            &take_profit_id,
            true,
        ).await?;
        
        self.state = StrategyState::ShortPosition {
            entry_price,
            stop_loss_id: stop_loss_id.clone(),
            take_profit_id: take_profit_id.clone(),
        };
        
        self.active_orders.clear();
        self.active_orders.insert(stop_loss_id.clone(), OrderInfo {
            client_order_id: stop_loss_id.clone(),
            side: "BUY".to_string(),
            price: stop_loss_price,
            quantity: self.config.position_size,
            order_type: OrderType::StopLoss,
        });
        
        self.active_orders.insert(take_profit_id.clone(), OrderInfo {
            client_order_id: take_profit_id.clone(),
            side: "BUY".to_string(),
            price: take_profit_price,
            quantity: self.config.position_size,
            order_type: OrderType::TakeProfit,
        });
        
        Ok(())
    }

    async fn cancel_all_orders(&mut self) -> Result<()> {
        info!("Cancelling all open orders for {}", self.symbol.as_str());
        
        self.client.cancel_all_orders(self.symbol.as_str()).await?;
        
        self.active_orders.clear();
        
        info!("All orders cancelled successfully");
        Ok(())
    }
}
