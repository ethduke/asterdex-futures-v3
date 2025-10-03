use rust_decimal::Decimal;


#[derive(Debug, Clone)]
pub struct OrderInfo {
    pub client_order_id: String,
    pub side: String,
    pub price: Decimal,
    pub quantity: Decimal,
    pub order_type: OrderType,
}

#[derive(Debug, Clone)]
pub enum OrderType {
    Limit,
    StopLoss,
    TakeProfit,
}

#[derive(Debug, Clone)]
pub enum StrategyState {
    WaitingForEntry,
    LongPosition { entry_price: Decimal, stop_loss_id: String, take_profit_id: String },
    ShortPosition { entry_price: Decimal, stop_loss_id: String, take_profit_id: String },
}

#[derive(Debug, Clone)]
pub struct StrategyConfig {
    pub price_offset_pct: f64,     
    pub stop_loss_pct: f64,         
    pub take_profit_pct: f64,      
    pub position_size: Decimal,
    pub use_realtime_price: bool,  
}

