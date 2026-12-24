use crate::constants::PRICE_TOLERANCE;
use crate::error::{Mt5Error, Result};
use crate::ffi::Mt5SymInfo;
use crate::protocol::PayloadReader;
use serde::{Deserialize, Serialize};
use std::mem::size_of;
use std::ptr::read_unaligned;

/// Full specification and trading parameters for a symbol.
///
/// Field names follow the official MetaTrader 5 `symbol_info()` nomenclature.
/// Booleans are represented as `bool`; integer and floating-point fields use
/// their natural Rust widths.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SymbolInfo {
    /// Whether the symbol is a custom synthetic instrument.
    pub custom: bool,
    /// Price chart mode (`ENUM_SYMBOL_CHART_MODE`).
    pub chart_mode: i32,
    /// Whether the symbol is selected in Market Watch.
    pub select: bool,
    /// Whether the symbol is visible in Market Watch.
    pub visible: bool,
    /// Number of deals in the current trading session.
    pub session_deals: i64,
    /// Number of buy orders in the current session.
    pub session_buy_orders: i64,
    /// Number of sell orders in the current session.
    pub session_sell_orders: i64,
    /// Tick volume for the current day.
    pub volume: i64,
    /// Maximum tick volume for the current day.
    pub volumehigh: i64,
    /// Minimum tick volume for the current day.
    pub volumelow: i64,
    /// Timestamp of the last quote for the symbol.
    pub time: i64,
    /// Number of decimal places in the price.
    pub digits: i32,
    /// Current spread in points.
    pub spread: i32,
    /// Whether the symbol uses floating spread.
    pub spread_float: bool,
    /// Maximum depth of the market book.
    pub ticks_bookdepth: i32,
    /// Profit and margin calculation mode (`ENUM_SYMBOL_CALC_MODE`).
    pub trade_calc_mode: i32,
    /// Symbol trading mode (`ENUM_SYMBOL_TRADE_MODE`).
    pub trade_mode: i32,
    /// Symbol trading start time.
    pub start_time: i64,
    /// Symbol expiration time.
    pub expiration_time: i64,
    /// Minimum stop distance in points.
    pub trade_stops_level: i32,
    /// Freeze distance in points for open positions and pending orders.
    pub trade_freeze_level: i32,
    /// Order execution mode (`ENUM_SYMBOL_TRADE_EXECUTION`).
    pub trade_exemode: i32,
    /// Swap calculation mode (`ENUM_SYMBOL_SWAP_MODE`).
    pub swap_mode: i32,
    /// Weekday used for triple swap rollover.
    pub swap_rollover3days: i32,
    /// Whether hedged margin uses the larger leg.
    pub margin_hedged_use_leg: bool,
    /// Supported pending-order expiration modes bitmask.
    pub expiration_mode: i32,
    /// Supported order filling modes bitmask.
    pub filling_mode: i32,
    /// Supported order modes bitmask.
    pub order_mode: i32,
    /// Good-till-cancelled order mode (`ENUM_SYMBOL_ORDER_GTC_MODE`).
    pub order_gtc_mode: i32,
    /// Option type mode (`ENUM_SYMBOL_OPTION_MODE`).
    pub option_mode: i32,
    /// Option right (`ENUM_SYMBOL_OPTION_RIGHT`).
    pub option_right: i32,
    /// Current bid price.
    pub bid: f64,
    /// Highest bid price for the current day.
    pub bidhigh: f64,
    /// Lowest bid price for the current day.
    pub bidlow: f64,
    /// Current ask price.
    pub ask: f64,
    /// Highest ask price for the current day.
    pub askhigh: f64,
    /// Lowest ask price for the current day.
    pub asklow: f64,
    /// Last deal price.
    pub last: f64,
    /// Highest last deal price for the current day.
    pub lasthigh: f64,
    /// Lowest last deal price for the current day.
    pub lastlow: f64,
    /// Real volume for the current day.
    pub volume_real: f64,
    /// Maximum real volume for the current day.
    pub volumehigh_real: f64,
    /// Minimum real volume for the current day.
    pub volumelow_real: f64,
    /// Option strike price.
    pub option_strike: f64,
    /// Smallest price increment (point).
    pub point: f64,
    /// Monetary value of one tick per 1.0 lot.
    pub trade_tick_value: f64,
    /// Tick value used for profit calculation.
    pub trade_tick_value_profit: f64,
    /// Tick value used for loss calculation.
    pub trade_tick_value_loss: f64,
    /// Minimum price change for a trade tick.
    pub trade_tick_size: f64,
    /// Contract size per 1.0 lot.
    pub trade_contract_size: f64,
    /// Accrued interest per lot.
    pub trade_accrued_interest: f64,
    /// Face value per lot.
    pub trade_face_value: f64,
    /// Liquidity rate per lot.
    pub trade_liquidity_rate: f64,
    /// Minimum allowed trade volume.
    pub volume_min: f64,
    /// Maximum allowed trade volume.
    pub volume_max: f64,
    /// Trade volume increment.
    pub volume_step: f64,
    /// Maximum total volume of open positions and pending orders.
    pub volume_limit: f64,
    /// Swap charge for long positions.
    pub swap_long: f64,
    /// Swap charge for short positions.
    pub swap_short: f64,
    /// Initial margin requirement.
    pub margin_initial: f64,
    /// Maintenance margin requirement.
    pub margin_maintenance: f64,
    /// Tick volume in the current session.
    pub session_volume: f64,
    /// Turnover in the current session.
    pub session_turnover: f64,
    /// Open interest in the current session.
    pub session_interest: f64,
    /// Buy order volume in the current session.
    pub session_buy_orders_volume: f64,
    /// Sell order volume in the current session.
    pub session_sell_orders_volume: f64,
    /// Session open price.
    pub session_open: f64,
    /// Session close price.
    pub session_close: f64,
    /// Session settlement price average.
    pub session_aw: f64,
    /// Session settlement price.
    pub session_price_settlement: f64,
    /// Minimum session price limit.
    pub session_price_limit_min: f64,
    /// Maximum session price limit.
    pub session_price_limit_max: f64,
    /// Hedged margin requirement.
    pub margin_hedged: f64,
    /// Price change for the current day.
    pub price_change: f64,
    /// Price volatility.
    pub price_volatility: f64,
    /// Theoretical option price.
    pub price_theoretical: f64,
    /// Option Greek delta.
    pub price_greeks_delta: f64,
    /// Option Greek theta.
    pub price_greeks_theta: f64,
    /// Option Greek gamma.
    pub price_greeks_gamma: f64,
    /// Option Greek vega.
    pub price_greeks_vega: f64,
    /// Option Greek rho.
    pub price_greeks_rho: f64,
    /// Option Greek omega.
    pub price_greeks_omega: f64,
    /// Option price sensitivity.
    pub price_sensitivity: f64,
    /// Basis of the underlying asset.
    pub basis: f64,
    /// Symbol category.
    pub category: String,
    /// Base currency of the symbol.
    pub currency_base: String,
    /// Profit currency of the symbol.
    pub currency_profit: String,
    /// Margin currency of the symbol.
    pub currency_margin: String,
    /// Bank servicing the symbol.
    pub bank: String,
    /// Symbol description.
    pub description: String,
    /// Exchange where the symbol is traded.
    pub exchange: String,
    /// Synthetic symbol formula.
    pub formula: String,
    /// ISIN identifier.
    pub isin: String,
    /// Symbol name (for example `"EURUSD"`).
    pub name: String,
    /// Broker information page path.
    pub page: String,
    /// Symbol tree path.
    pub path: String,
}

impl SymbolInfo {
    /// Decode a `CMD_SYMBOLS_GET` response payload: repeated
    /// `[u32 payload_len][wide symbol payload]` entries.
    pub(crate) fn decode_symbols_page(payload: &[u8]) -> Result<Vec<Self>> {
        let mut symbols = Vec::new();
        let mut off = 0usize;
        while off < payload.len() {
            if off + 4 > payload.len() {
                return Err(Mt5Error::SymbolsGetFailed(-1));
            }
            let mut len_bytes = [0u8; 4];
            len_bytes.copy_from_slice(&payload[off..off + 4]);
            let entry_len = u32::from_le_bytes(len_bytes) as usize;
            off += 4;
            let end = off
                .checked_add(entry_len)
                .filter(|end| *end <= payload.len())
                .ok_or(Mt5Error::SymbolsGetFailed(-1))?;
            let info = Self::from_wire_payload(&payload[off..end])
                .map_err(|_| Mt5Error::SymbolsGetFailed(-1))?;
            symbols.push(info);
            off = end;
        }
        Ok(symbols)
    }

    /// Decode a packed `CMD_SYM_INFO` / `CMD_SYMBOLS_GET` symbol payload.
    pub(crate) fn from_wire_payload(payload: &[u8]) -> Result<Self> {
        if payload.len() < size_of::<Mt5SymInfo>() {
            return Err(Mt5Error::Other(format!(
                "symbol payload truncated: expected at least {} bytes, got {}",
                size_of::<Mt5SymInfo>(),
                payload.len()
            )));
        }
        let raw = unsafe { read_unaligned(payload.as_ptr() as *const Mt5SymInfo) };
        let mut reader = PayloadReader::new(&payload[size_of::<Mt5SymInfo>()..]);
        let info = Self {
            custom: raw.custom != 0,
            chart_mode: raw.chart_mode,
            select: raw.select != 0,
            visible: raw.visible != 0,
            session_deals: raw.session_deals,
            session_buy_orders: raw.session_buy_orders,
            session_sell_orders: raw.session_sell_orders,
            volume: raw.volume,
            volumehigh: raw.volumehigh,
            volumelow: raw.volumelow,
            time: raw.time,
            digits: raw.digits,
            spread: raw.spread,
            spread_float: raw.spread_float != 0,
            ticks_bookdepth: raw.ticks_bookdepth,
            trade_calc_mode: raw.trade_calc_mode,
            trade_mode: raw.trade_mode,
            start_time: raw.start_time,
            expiration_time: raw.expiration_time,
            trade_stops_level: raw.trade_stops_level,
            trade_freeze_level: raw.trade_freeze_level,
            trade_exemode: raw.trade_exemode,
            swap_mode: raw.swap_mode,
            swap_rollover3days: raw.swap_rollover3days,
            margin_hedged_use_leg: raw.margin_hedged_use_leg != 0,
            expiration_mode: raw.expiration_mode,
            filling_mode: raw.filling_mode,
            order_mode: raw.order_mode,
            order_gtc_mode: raw.order_gtc_mode,
            option_mode: raw.option_mode,
            option_right: raw.option_right,
            bid: raw.bid,
            bidhigh: raw.bidhigh,
            bidlow: raw.bidlow,
            ask: raw.ask,
            askhigh: raw.askhigh,
            asklow: raw.asklow,
            last: raw.last,
            lasthigh: raw.lasthigh,
            lastlow: raw.lastlow,
            volume_real: raw.volume_real,
            volumehigh_real: raw.volumehigh_real,
            volumelow_real: raw.volumelow_real,
            option_strike: raw.option_strike,
            point: raw.point,
            trade_tick_value: raw.trade_tick_value,
            trade_tick_value_profit: raw.trade_tick_value_profit,
            trade_tick_value_loss: raw.trade_tick_value_loss,
            trade_tick_size: raw.trade_tick_size,
            trade_contract_size: raw.trade_contract_size,
            trade_accrued_interest: raw.trade_accrued_interest,
            trade_face_value: raw.trade_face_value,
            trade_liquidity_rate: raw.trade_liquidity_rate,
            volume_min: raw.volume_min,
            volume_max: raw.volume_max,
            volume_step: raw.volume_step,
            volume_limit: raw.volume_limit,
            swap_long: raw.swap_long,
            swap_short: raw.swap_short,
            margin_initial: raw.margin_initial,
            margin_maintenance: raw.margin_maintenance,
            session_volume: raw.session_volume,
            session_turnover: raw.session_turnover,
            session_interest: raw.session_interest,
            session_buy_orders_volume: raw.session_buy_orders_volume,
            session_sell_orders_volume: raw.session_sell_orders_volume,
            session_open: raw.session_open,
            session_close: raw.session_close,
            session_aw: raw.session_aw,
            session_price_settlement: raw.session_price_settlement,
            session_price_limit_min: raw.session_price_limit_min,
            session_price_limit_max: raw.session_price_limit_max,
            margin_hedged: raw.margin_hedged,
            price_change: raw.price_change,
            price_volatility: raw.price_volatility,
            price_theoretical: raw.price_theoretical,
            price_greeks_delta: raw.price_greeks_delta,
            price_greeks_theta: raw.price_greeks_theta,
            price_greeks_gamma: raw.price_greeks_gamma,
            price_greeks_vega: raw.price_greeks_vega,
            price_greeks_rho: raw.price_greeks_rho,
            price_greeks_omega: raw.price_greeks_omega,
            price_sensitivity: raw.price_sensitivity,
            basis: raw.basis,
            category: reader.read_str()?,
            currency_base: reader.read_str()?,
            currency_profit: reader.read_str()?,
            currency_margin: reader.read_str()?,
            bank: reader.read_str()?,
            description: reader.read_str()?,
            exchange: reader.read_str()?,
            formula: reader.read_str()?,
            isin: reader.read_str()?,
            name: reader.read_str()?,
            page: reader.read_str()?,
            path: reader.read_str()?,
        };
        if reader.remaining() != 0 {
            return Err(Mt5Error::Other(format!(
                "symbol payload has {} trailing bytes",
                reader.remaining()
            )));
        }
        Ok(info)
    }

    /// Calculates the number of decimal places for a given lot step (e.g. 0.01 -> 2, 0.001 -> 3, 1.0 -> 0).
    pub fn calculate_lot_digits(lot_step: f64) -> u32 {
        if lot_step <= 0.0 || !lot_step.is_finite() {
            return 2;
        }
        let mut step = lot_step;
        let mut digits = 0;
        while digits < 8 {
            let diff = (step - step.round()).abs();
            if diff < 1e-4 {
                break;
            }
            step *= 10.0;
            digits += 1;
        }
        digits
    }

    /// Number of decimal digits for trade volumes on this symbol based on `volume_step`.
    pub fn lot_digits(&self) -> u32 {
        Self::calculate_lot_digits(self.volume_step)
    }

    /// Returns `true` if `volume_min` is an integer multiple of `volume_step` from zero.
    /// When `false`, the symbol uses a grid offset from `volume_min` (`volume_min + k * volume_step`).
    pub fn is_min_lot_zero_aligned(&self) -> bool {
        if self.volume_step <= 0.0 || self.volume_min <= 0.0 {
            return true;
        }
        let steps = self.volume_min / self.volume_step;
        (steps - steps.round()).abs() <= 1e-4
    }

    /// Normalizes and clamps a lot size according to `volume_step`, `volume_min`, and `volume_max`.
    ///
    /// Handles both zero-offset and `volume_min`-offset lot step grids, cleans up
    /// floating-point binary representation artifacts using [`Self::lot_digits`],
    /// and prevents risk inflation by returning 0.0 if the lot is strictly below `volume_min`
    /// (with tolerance for floating-point underflow).
    pub fn round_lot(&self, lot: f64) -> f64 {
        if !lot.is_finite() || lot <= 0.0 || self.volume_step <= 0.0 {
            return 0.0;
        }
        // Protect against risk inflation when lot is below volume_min.
        // Tolerates 1e-7 floating-point underflow (e.g. 0.009999999999999998 for 0.01 min).
        if self.volume_min > 0.0 && lot < self.volume_min - 1e-7 {
            return 0.0;
        }

        let rounded = if self.volume_min > 0.0 && !self.is_min_lot_zero_aligned() {
            let steps = ((lot - self.volume_min + PRICE_TOLERANCE) / self.volume_step).round();
            self.volume_min + steps.max(0.0) * self.volume_step
        } else {
            let steps = ((lot + PRICE_TOLERANCE) / self.volume_step).round();
            steps * self.volume_step
        };

        let clamped = if self.volume_max > 0.0 {
            rounded.max(self.volume_min).min(self.volume_max)
        } else {
            rounded.max(self.volume_min)
        };

        let digits = self.lot_digits();
        let factor = 10f64.powi(digits as i32);
        (clamped * factor).round() / factor
    }

    /// Floors a lot size down to the nearest valid step according to `volume_step`, `volume_min`, and `volume_max`.
    ///
    /// Unlike [`Self::round_lot`], `floor_lot` will **never round up**, ensuring that strict risk limits
    /// (e.g. max dollar risk sizing) are never exceeded. Returns 0.0 if the floored volume is below `volume_min`.
    pub fn floor_lot(&self, lot: f64) -> f64 {
        if !lot.is_finite() || lot <= 0.0 || self.volume_step <= 0.0 {
            return 0.0;
        }
        if self.volume_min > 0.0 && lot < self.volume_min - 1e-7 {
            return 0.0;
        }

        let floored = if self.volume_min > 0.0 && !self.is_min_lot_zero_aligned() {
            let steps = ((lot - self.volume_min + PRICE_TOLERANCE) / self.volume_step).floor();
            self.volume_min + steps.max(0.0) * self.volume_step
        } else {
            let steps = ((lot + PRICE_TOLERANCE) / self.volume_step).floor();
            steps * self.volume_step
        };

        if self.volume_min > 0.0 && floored < self.volume_min - 1e-7 {
            return 0.0;
        }

        let clamped = if self.volume_max > 0.0 {
            floored.max(self.volume_min).min(self.volume_max)
        } else {
            floored.max(self.volume_min)
        };

        let digits = self.lot_digits();
        let factor = 10f64.powi(digits as i32);
        (clamped * factor).round() / factor
    }

    /// Calculate the lot size for a given risk percentage and stop distance.
    ///
    /// `risk_percent` is the percentage of `balance` to risk (e.g. `1.0` = 1%).
    /// `stop_distance` is the price distance from entry to stop loss (in price units).
    /// `balance` is the account balance in the account currency.
    ///
    /// Returns the lot size rounded down to the nearest valid lot step
    /// ([`Self::floor_lot`]) and clamped to `[volume_min, volume_max]`, or `0.0`
    /// if the inputs are invalid or the result is below `volume_min`. Flooring
    /// (never rounding up) ensures the calculated lot never exceeds the intended
    /// dollar risk.
    ///
    /// Uses [`Self::point_value`] (which accounts for `trade_tick_size` vs `point`)
    /// to compute the monetary value of a 1-point move per 1.0 lot.
    pub fn calculate_lot_size(&self, risk_percent: f64, stop_distance: f64, balance: f64) -> f64 {
        if !risk_percent.is_finite() || risk_percent <= 0.0 {
            return 0.0;
        }
        if !stop_distance.is_finite() || stop_distance <= 0.0 {
            return 0.0;
        }
        if !balance.is_finite() || balance <= 0.0 {
            return 0.0;
        }
        if self.point <= 0.0 {
            return 0.0;
        }
        let risk_amount = balance * risk_percent / 100.0;
        let point_value_per_lot = self.point_value(1.0);
        if !point_value_per_lot.is_finite() || point_value_per_lot <= 0.0 {
            return 0.0;
        }
        let stop_distance_points = stop_distance / self.point;
        if !stop_distance_points.is_finite() || stop_distance_points <= 0.0 {
            return 0.0;
        }
        let lot_raw = risk_amount / (stop_distance_points * point_value_per_lot);
        if !lot_raw.is_finite() || lot_raw <= 0.0 {
            return 0.0;
        }
        self.floor_lot(lot_raw)
    }

    /// Ceils a lot size up to the nearest valid step according to `volume_step`, `volume_min`, and `volume_max`.
    pub fn ceil_lot(&self, lot: f64) -> f64 {
        if !lot.is_finite() || lot <= 0.0 || self.volume_step <= 0.0 {
            return 0.0;
        }

        let ceiled = if self.volume_min > 0.0 && !self.is_min_lot_zero_aligned() {
            let steps = ((lot - self.volume_min - PRICE_TOLERANCE) / self.volume_step).ceil();
            self.volume_min + steps.max(0.0) * self.volume_step
        } else {
            let steps = ((lot - PRICE_TOLERANCE) / self.volume_step).ceil();
            steps * self.volume_step
        };

        let clamped = if self.volume_max > 0.0 {
            ceiled.max(self.volume_min).min(self.volume_max)
        } else {
            ceiled.max(self.volume_min)
        };

        let digits = self.lot_digits();
        let factor = 10f64.powi(digits as i32);
        (clamped * factor).round() / factor
    }

    /// Checks if a lot size satisfies broker minimum, maximum, and volume step constraints.
    /// Supports both zero-based step multiples and `volume_min`-offset grids, with floating-point tolerance.
    pub fn is_valid_lot(&self, lot: f64) -> bool {
        if !lot.is_finite() || lot <= 0.0 {
            return false;
        }
        if self.volume_min > 0.0 && lot < self.volume_min - 1e-7 {
            return false;
        }
        if self.volume_max > 0.0 && lot > self.volume_max + 1e-7 {
            return false;
        }
        if self.volume_step > 0.0 {
            let steps_zero = lot / self.volume_step;
            let steps_min = if self.volume_min > 0.0 {
                (lot - self.volume_min) / self.volume_step
            } else {
                steps_zero
            };
            let ok_zero = (steps_zero - steps_zero.round()).abs() <= 1e-4;
            let ok_min = (steps_min - steps_min.round()).abs() <= 1e-4;
            if !ok_zero && !ok_min {
                return false;
            }
        }
        true
    }

    /// Monetary value of a 1-point price move for a given lot volume.
    /// Properly scales when `trade_tick_size` differs from `point` (e.g. for CFDs, indices, commodities).
    pub fn point_value(&self, volume: f64) -> f64 {
        if self.trade_tick_size > 0.0 {
            (self.point / self.trade_tick_size) * self.trade_tick_value * volume
        } else {
            self.trade_tick_value * volume
        }
    }

    /// Price move to account currency multiplier per unit volume (`trade_tick_value / trade_tick_size`).
    pub fn price_multiplier(&self) -> f64 {
        let denom = if self.trade_tick_size > 0.0 {
            self.trade_tick_size
        } else if self.point > 0.0 {
            self.point
        } else {
            0.0
        };
        if denom > 0.0 {
            self.trade_tick_value / denom
        } else {
            1.0
        }
    }

    /// Normalizes a price according to `trade_tick_size` and `digits`.
    pub fn round_price(&self, price: f64) -> f64 {
        let digits = self.digits.max(0);
        if self.trade_tick_size > 0.0 {
            let steps = (price / self.trade_tick_size).round();
            let rounded = steps * self.trade_tick_size;
            let factor = 10f64.powi(digits);
            (rounded * factor).round() / factor
        } else if digits > 0 {
            let factor = 10f64.powi(digits);
            (price * factor).round() / factor
        } else {
            price
        }
    }
}
