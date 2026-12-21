use serde::{Deserialize, Serialize};

/// Order type matching MetaTrader 5 `ENUM_ORDER_TYPE`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderType {
    Buy = 0,
    Sell = 1,
    BuyLimit = 2,
    SellLimit = 3,
    BuyStop = 4,
    SellStop = 5,
    BuyStopLimit = 6,
    SellStopLimit = 7,
}

impl OrderType {
    pub fn is_buy(self) -> bool {
        matches!(
            self,
            OrderType::Buy | OrderType::BuyLimit | OrderType::BuyStop | OrderType::BuyStopLimit
        )
    }

    pub fn is_sell(self) -> bool {
        matches!(
            self,
            OrderType::Sell | OrderType::SellLimit | OrderType::SellStop | OrderType::SellStopLimit
        )
    }

    /// Returns `true` for pending order types (limit, stop and stop-limit).
    pub fn is_pending(self) -> bool {
        !matches!(self, OrderType::Buy | OrderType::Sell)
    }

    /// Wire discriminant matching `ENUM_ORDER_TYPE`.
    pub fn wire_code(self) -> i32 {
        self as i32
    }

    /// Parse a wire discriminant, accepting all defined order types.
    pub fn from_wire_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(OrderType::Buy),
            1 => Some(OrderType::Sell),
            2 => Some(OrderType::BuyLimit),
            3 => Some(OrderType::SellLimit),
            4 => Some(OrderType::BuyStop),
            5 => Some(OrderType::SellStop),
            6 => Some(OrderType::BuyStopLimit),
            7 => Some(OrderType::SellStopLimit),
            _ => None,
        }
    }
}

/// Trade side matching MT5 `ENUM_ORDER_TYPE` market values: `Buy=0`, `Sell=1`.
///
/// Used by pre-trade calculation commands (`order_calc_margin`, `order_check`)
/// that accept only market order types, not pending types.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TradeSide {
    Buy = 0,
    Sell = 1,
}

impl TradeSide {
    /// Wire discriminant matching `ENUM_ORDER_TYPE`.
    pub fn wire_code(self) -> i32 {
        self as i32
    }

    /// Parse a wire discriminant, accepting only market order types (`0`/`1`).
    pub fn from_wire_code(code: i32) -> Option<Self> {
        match code {
            0 => Some(TradeSide::Buy),
            1 => Some(TradeSide::Sell),
            _ => None,
        }
    }

    /// Convert to the corresponding market [`OrderType`].
    pub fn to_order_type(self) -> OrderType {
        match self {
            TradeSide::Buy => OrderType::Buy,
            TradeSide::Sell => OrderType::Sell,
        }
    }

    /// Convert from an [`OrderType`], accepting only market order types.
    pub fn from_order_type(ot: OrderType) -> Option<Self> {
        match ot {
            OrderType::Buy => Some(TradeSide::Buy),
            OrderType::Sell => Some(TradeSide::Sell),
            _ => None,
        }
    }
}

/// Order filling policy (`ENUM_ORDER_TYPE_FILLING`).
///
/// On the wire `0` means "use the symbol/EA default", `1` = FOK, `2` = IOC,
/// `3` = RETURN. The MQL5 values (`0..=2`) are produced by [`Self::to_mt5`].
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FillingMode {
    Fok = 0,
    Ioc = 1,
    Return = 2,
}

impl FillingMode {
    pub fn to_mt5(self) -> i32 {
        match self {
            FillingMode::Fok => 0,
            FillingMode::Ioc => 1,
            FillingMode::Return => 2,
        }
    }

    pub fn from_mt5(value: i32) -> Option<Self> {
        match value {
            0 => Some(FillingMode::Fok),
            1 => Some(FillingMode::Ioc),
            2 => Some(FillingMode::Return),
            _ => None,
        }
    }

    /// Explicit wire code used in optional trailing request fields (0 = auto).
    pub fn wire_code(self) -> u8 {
        match self {
            FillingMode::Fok => 1,
            FillingMode::Ioc => 2,
            FillingMode::Return => 3,
        }
    }

    pub fn from_wire_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(FillingMode::Fok),
            2 => Some(FillingMode::Ioc),
            3 => Some(FillingMode::Return),
            _ => None,
        }
    }
}

/// Order lifetime policy (`ENUM_ORDER_TYPE_TIME`).
///
/// On the wire `0` means "auto" (GTC, or SPECIFIED when an expiration is set),
/// `1` = GTC, `2` = DAY, `3` = SPECIFIED, `4` = SPECIFIED_DAY.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OrderTypeTime {
    Gtc = 0,
    Day = 1,
    Specified = 2,
    SpecifiedDay = 3,
}

/// Trade request action matching MT5 `ENUM_TRADE_REQUEST_ACTIONS`.
///
/// On the wire `0` means `Deal` (default), `1` = `CloseBy`. The MQL5 EA maps
/// wire code `1` to `TRADE_ACTION_CLOSE_BY` (10).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TradeAction {
    Deal = 0,
    CloseBy = 1,
}

impl TradeAction {
    /// Explicit wire code used in optional trailing request fields (0 = Deal).
    pub fn wire_code(self) -> u8 {
        match self {
            TradeAction::Deal => 0,
            TradeAction::CloseBy => 1,
        }
    }

    pub fn from_wire_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(TradeAction::Deal),
            1 => Some(TradeAction::CloseBy),
            _ => None,
        }
    }
}

impl OrderTypeTime {
    pub fn to_mt5(self) -> i32 {
        match self {
            OrderTypeTime::Gtc => 0,
            OrderTypeTime::Day => 1,
            OrderTypeTime::Specified => 2,
            OrderTypeTime::SpecifiedDay => 3,
        }
    }

    pub fn from_mt5(value: i32) -> Option<Self> {
        match value {
            0 => Some(OrderTypeTime::Gtc),
            1 => Some(OrderTypeTime::Day),
            2 => Some(OrderTypeTime::Specified),
            3 => Some(OrderTypeTime::SpecifiedDay),
            _ => None,
        }
    }

    pub fn wire_code(self) -> u8 {
        match self {
            OrderTypeTime::Gtc => 1,
            OrderTypeTime::Day => 2,
            OrderTypeTime::Specified => 3,
            OrderTypeTime::SpecifiedDay => 4,
        }
    }

    pub fn from_wire_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(OrderTypeTime::Gtc),
            2 => Some(OrderTypeTime::Day),
            3 => Some(OrderTypeTime::Specified),
            4 => Some(OrderTypeTime::SpecifiedDay),
            _ => None,
        }
    }
}

/// Complete lifecycle state of an order in the execution state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum OrderState {
    /// Initial state before network transmission.
    #[default]
    Created,
    /// Actively transmitting or awaiting confirmation.
    Submitting,
    /// Pending order accepted and working in the MT5 order book.
    Accepted,
    /// Order partially executed; working remainder remains.
    PartiallyFilled,
    /// Order completely executed.
    Filled,
    /// Order was cancelled or expired.
    Cancelled,
    /// Order was rejected by the bridge or broker.
    Rejected,
    /// Ambiguous outcome (e.g. timeout / disconnect after submission).
    /// Requires reconciliation against broker state before any retry!
    Unknown,
    /// Order confirmed and reconstructed via reconciliation.
    Reconciled,
    /// Reconciliation found the order on the broker, but one or more attributes
    /// (volume, direction, SL/TP, symbol, magic…) differ from the original request.
    Mismatched,
    /// A filled position associated with this order was only partially closed;
    /// part of the position remains open and is tracked by `position_remaining_volume`.
    PartiallyClosed,
    /// A filled position associated with this order was fully closed.
    Closed,
}

impl OrderState {
    /// Wire discriminant for durable serialization.
    pub fn to_byte(self) -> u8 {
        match self {
            OrderState::Created => 0,
            OrderState::Submitting => 1,
            OrderState::Accepted => 2,
            OrderState::PartiallyFilled => 3,
            OrderState::Filled => 4,
            OrderState::Cancelled => 5,
            OrderState::Rejected => 6,
            OrderState::Unknown => 7,
            OrderState::Reconciled => 8,
            OrderState::Mismatched => 9,
            OrderState::PartiallyClosed => 10,
            OrderState::Closed => 11,
        }
    }

    /// Parse a wire discriminant back into an [`OrderState`].
    pub fn from_byte(b: u8) -> std::io::Result<Self> {
        Ok(match b {
            0 => OrderState::Created,
            1 => OrderState::Submitting,
            2 => OrderState::Accepted,
            3 => OrderState::PartiallyFilled,
            4 => OrderState::Filled,
            5 => OrderState::Cancelled,
            6 => OrderState::Rejected,
            7 => OrderState::Unknown,
            8 => OrderState::Reconciled,
            9 => OrderState::Mismatched,
            10 => OrderState::PartiallyClosed,
            11 => OrderState::Closed,
            other => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("invalid OrderState discriminant {other}"),
                ))
            }
        })
    }
}

/// Trade execution status classification (high-level convenience classification).
///
/// **Authoritative Semantics:**
/// The authoritative field for MT5 execution outcome is always [`TradeResult::retcode`](crate::types::trade_result::TradeResult::retcode).
/// This enum provides an ergonomic classification of common MT5 outcomes:
/// - `Filled`: Market order executed immediately with a deal ticket (`TRADE_RETCODE_DONE` = 10009, `deal > 0`).
/// - `Placed`: Pending order accepted and currently working in the terminal (`TRADE_RETCODE_PLACED` = 10008,
///   or 10009 with `deal == 0` and `order > 0`).
/// - `PartiallyFilled`: Order partially executed (`TRADE_RETCODE_DONE_PARTIAL` = 10010).
/// - `Rejected`: Order rejected or failed (any error retcode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TradeStatus {
    /// Request completed in full (`TRADE_RETCODE_DONE` = 10009 with `deal > 0`).
    Filled,
    /// Pending order placed and working (`TRADE_RETCODE_PLACED` = 10008 or 10009 with `deal == 0`).
    Placed,
    /// Only part of the requested volume was filled (`TRADE_RETCODE_DONE_PARTIAL` = 10010).
    PartiallyFilled,
    /// Order was rejected or failed.
    Rejected,
}
