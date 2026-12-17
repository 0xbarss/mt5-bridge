use crate::ffi::Mt5Order;
use crate::types::order_enums::OrderType;
use serde::{Deserialize, Serialize};

/// Detailed information for an active working pending order in MetaTrader 5.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkingOrder {
    /// Order ticket.
    pub ticket: u64,
    /// Order setup time (UTC seconds unless the EA is configured for raw broker time).
    pub time_setup: i64,
    /// Order setup time in milliseconds.
    pub time_setup_msc: i64,
    /// Order completion time in seconds (`0` while the order is still working).
    pub time_done: i64,
    /// Order completion time in milliseconds (`0` while the order is still working).
    pub time_done_msc: i64,
    /// Pending-order expiration time in seconds (`0` for GTC orders).
    pub time_expiration: i64,
    pub order_type: OrderType,
    /// Order lifetime mode (`ENUM_ORDER_TYPE_TIME`).
    pub type_time: i32,
    /// Order filling mode (`ENUM_ORDER_TYPE_FILLING`).
    pub type_filling: i32,
    /// Broker order state (`ENUM_ORDER_STATE`).
    pub state: i32,
    pub magic: u64,
    /// Position identifier linked to the order.
    pub position_id: u64,
    /// Position identifier used to close the position by an opposite one.
    pub position_by_id: u64,
    /// Order placement reason (`ENUM_ORDER_REASON`).
    pub reason: i32,
    pub volume_initial: f64,
    pub volume_current: f64,
    pub price_open: f64,
    pub stop_loss: f64,
    pub take_profit: f64,
    pub price_current: f64,
    /// Trigger price for stop-limit orders.
    pub price_stoplimit: f64,
    pub symbol: String,
    pub comment: String,
    /// External system order identifier reported by the broker.
    pub external_id: String,
}

impl WorkingOrder {
    pub fn from_raw(raw: Mt5Order) -> Self {
        let fixed = |bytes: &[u8; 32]| {
            let len = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
            String::from_utf8_lossy(&bytes[..len]).trim().to_string()
        };
        let (sym_bytes, cmt_bytes, ext_bytes) = (raw.symbol, raw.comment, raw.external_id);

        let otype = match raw.order_type {
            2 => OrderType::BuyLimit,
            3 => OrderType::SellLimit,
            4 => OrderType::BuyStop,
            5 => OrderType::SellStop,
            1 => OrderType::Sell,
            _ => OrderType::Buy,
        };

        Self {
            ticket: raw.ticket,
            time_setup: raw.time_setup,
            time_setup_msc: raw.time_setup_msc,
            time_done: raw.time_done,
            time_done_msc: raw.time_done_msc,
            time_expiration: raw.time_expiration,
            order_type: otype,
            type_time: raw.type_time,
            type_filling: raw.type_filling,
            state: raw.state,
            magic: raw.magic,
            position_id: raw.position_id,
            position_by_id: raw.position_by_id,
            reason: raw.reason,
            volume_initial: raw.volume_initial,
            volume_current: raw.volume_current,
            price_open: raw.price_open,
            stop_loss: raw.sl,
            take_profit: raw.tp,
            price_current: raw.price_current,
            price_stoplimit: raw.price_stoplimit,
            symbol: fixed(&sym_bytes),
            comment: fixed(&cmt_bytes),
            external_id: fixed(&ext_bytes),
        }
    }

    pub fn matches_magic(&self, magic: u64) -> bool {
        self.magic == magic
    }
}
