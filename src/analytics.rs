//! Portfolio analytics: exposure, P&L, drawdown, win rate.
//!
//! Pure, side-effect-free computations over position snapshots, deal
//! history (including balance operations such as deposits, withdrawals,
//! commissions, swaps, and fees), and account information. All monetary
//! values are in the account's deposit currency.
//!
//! Daily P&L uses both realized and unrealized P&L, consistent with the
//! risk-engine semantics decision for total equity loss (not realized
//! only).

use crate::position_book::PositionBook;
use crate::types::{AccountInfo, Deal, Position};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Seconds per UTC day, used to bucket deals by calendar day.
const SECONDS_PER_DAY: i64 = 86_400;

/// Net exposure for a single symbol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SymbolExposure {
    /// Instrument symbol.
    pub symbol: String,
    /// Total buy volume (open buy positions).
    pub buy_volume: f64,
    /// Total sell volume (open sell positions).
    pub sell_volume: f64,
    /// Net volume = buy_volume - sell_volume. Positive = net long.
    pub net_volume: f64,
}

/// Daily P&L breakdown for a single calendar day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyPnL {
    /// Day key as days since Unix epoch (UTC).
    pub day: i64,
    /// Realized P&L from deals executed this day.
    pub realized: f64,
    /// Unrealized (floating) P&L attributed to this day.
    pub unrealized: f64,
    /// Total P&L = realized + unrealized.
    pub total: f64,
}

/// Drawdown statistics from an equity curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Drawdown {
    /// Peak equity observed.
    pub peak_equity: f64,
    /// Lowest equity observed after the peak (trough).
    pub trough_equity: f64,
    /// Maximum drawdown in deposit currency (peak - trough).
    pub max_drawdown: f64,
    /// Maximum drawdown as a fraction of peak equity (0.0–1.0).
    pub max_drawdown_pct: f64,
}

/// Win rate statistics from deals with determinate P&L.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WinRate {
    /// Total number of deals with non-zero net P&L.
    pub total_trades: u64,
    /// Number of deals with net P&L > 0.
    pub winning_trades: u64,
    /// Number of deals with net P&L < 0.
    pub losing_trades: u64,
    /// Win rate as a fraction (0.0–1.0).
    pub win_rate: f64,
}

/// Combined portfolio analytics report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortfolioAnalyticsReport {
    /// Exposure grouped by symbol.
    pub exposure_by_symbol: Vec<SymbolExposure>,
    /// Daily P&L grouped by day, oldest first.
    pub daily_pnl: Vec<DailyPnL>,
    /// Drawdown statistics.
    pub drawdown: Drawdown,
    /// Total realized P&L from deal history.
    pub realized_pnl: f64,
    /// Total unrealized (floating) P&L from open positions and account.
    pub unrealized_pnl: f64,
    /// Total P&L = realized + unrealized.
    pub total_pnl: f64,
    /// Win rate statistics.
    pub win_rate: WinRate,
}

/// Portfolio analytics engine.
///
/// Computes exposure, daily P&L, drawdown, realized/unrealized split, and
/// win rate from position snapshots, deal history, and account information.
pub struct PortfolioAnalytics {
    positions: Vec<Position>,
    deals: Vec<Deal>,
    account: AccountInfo,
}

impl PortfolioAnalytics {
    /// Create a new analytics engine from open positions, deal history, and
    /// account information.
    ///
    /// `positions` should be the current open positions (with `profit`
    /// reflecting unrealized floating P&L). `deals` should include all
    /// completed deals including balance operations (deposits, withdrawals,
    /// commissions, swaps, fees). `account` provides balance, equity, and
    /// currency.
    pub fn new(positions: Vec<Position>, deals: Vec<Deal>, account: AccountInfo) -> Self {
        Self {
            positions,
            deals,
            account,
        }
    }

    /// Build from a [`PositionBook`] and the latest account info. Open
    /// positions are taken from the book. No deal history is available in
    /// this constructor; use [`with_deals`](Self::with_deals) to add it.
    ///
    /// Note: [`BookPosition`](crate::position_book::BookPosition) does not
    /// carry current market prices, so unrealized P&L for open positions is
    /// taken from `account.profit` (broker-reported floating P&L).
    pub fn from_position_book(book: &PositionBook, account: &AccountInfo) -> Self {
        let positions: Vec<Position> = book
            .open_positions()
            .iter()
            .map(|bp| Position {
                ticket: bp.position_ticket,
                time: bp.entry_time,
                position_type: bp.direction,
                magic: bp.magic,
                volume: bp.volume,
                price_open: bp.entry_price,
                stop_loss: bp.stop_loss,
                take_profit: bp.take_profit,
                price_current: bp.exit_price.unwrap_or(bp.entry_price),
                profit: 0.0,
                swap: 0.0,
                symbol: bp.symbol.clone(),
                comment: String::new(),
                identifier: 0,
                reason: 0,
                time_msc: 0,
                time_update: bp.last_updated,
                time_update_msc: 0,
            })
            .collect();
        Self {
            positions,
            deals: Vec::new(),
            account: account.clone(),
        }
    }

    /// Add deal history to an existing analytics instance.
    pub fn with_deals(mut self, deals: Vec<Deal>) -> Self {
        self.deals = deals;
        self
    }

    /// Net exposure by symbol (buy vs sell volume of open positions).
    pub fn exposure_by_symbol(&self) -> Vec<SymbolExposure> {
        let mut map: BTreeMap<String, SymbolExposure> = BTreeMap::new();
        for pos in &self.positions {
            let entry = map.entry(pos.symbol.clone()).or_insert(SymbolExposure {
                symbol: pos.symbol.clone(),
                buy_volume: 0.0,
                sell_volume: 0.0,
                net_volume: 0.0,
            });
            if pos.position_type.is_buy() {
                entry.buy_volume += pos.volume;
            } else {
                entry.sell_volume += pos.volume;
            }
            entry.net_volume = entry.buy_volume - entry.sell_volume;
        }
        map.into_values().collect()
    }

    /// Net P&L contribution of a single deal
    /// (profit - commission + swap - fee).
    fn deal_net_pnl(deal: &Deal) -> f64 {
        deal.profit - deal.commission + deal.swap - deal.fee
    }

    /// Total realized P&L from all deals (including balance operations).
    pub fn realized_pnl(&self) -> f64 {
        self.deals.iter().map(Self::deal_net_pnl).sum()
    }

    /// Total unrealized (floating) P&L from open positions plus the
    /// broker-reported floating P&L on the account.
    pub fn unrealized_pnl(&self) -> f64 {
        self.positions.iter().map(|p| p.profit).sum::<f64>() + self.account.profit
    }

    /// Total P&L = realized + unrealized.
    pub fn total_pnl(&self) -> f64 {
        self.realized_pnl() + self.unrealized_pnl()
    }

    /// Daily P&L grouped by calendar day (days since Unix epoch, UTC).
    ///
    /// Deal net P&L is attributed to the day of the deal's execution time.
    /// Current unrealized P&L is attributed to the most recent day with
    /// deals, or day 0 when there are no deals.
    pub fn daily_pnl(&self) -> Vec<DailyPnL> {
        let mut daily: BTreeMap<i64, DailyPnL> = BTreeMap::new();
        for deal in &self.deals {
            let day = deal.time / SECONDS_PER_DAY;
            let entry = daily.entry(day).or_insert(DailyPnL {
                day,
                realized: 0.0,
                unrealized: 0.0,
                total: 0.0,
            });
            entry.realized += Self::deal_net_pnl(deal);
            entry.total = entry.realized + entry.unrealized;
        }

        let unrealized = self.unrealized_pnl();
        if unrealized != 0.0 {
            let latest_day = self
                .deals
                .iter()
                .map(|d| d.time / SECONDS_PER_DAY)
                .fold(0i64, |acc, day| acc.max(day));
            let entry = daily.entry(latest_day).or_insert(DailyPnL {
                day: latest_day,
                realized: 0.0,
                unrealized: 0.0,
                total: 0.0,
            });
            entry.unrealized += unrealized;
            entry.total = entry.realized + entry.unrealized;
        }

        daily.into_values().collect()
    }

    /// Drawdown statistics from the equity curve built from deal history.
    ///
    /// The equity curve starts at `account.balance` and applies each deal's
    /// net P&L in chronological order. The final equity point is
    /// `account.equity` (which includes unrealized P&L).
    pub fn drawdown(&self) -> Drawdown {
        let mut deals_sorted: Vec<&Deal> = self.deals.iter().collect();
        deals_sorted.sort_by_key(|d| d.time);

        let mut equity = self.account.balance;
        let mut peak = equity;
        let mut max_dd = 0.0;

        for deal in &deals_sorted {
            equity += Self::deal_net_pnl(deal);
            if equity > peak {
                peak = equity;
            }
            let dd = peak - equity;
            if dd > max_dd {
                max_dd = dd;
            }
        }

        // Final equity point includes unrealized P&L.
        equity = self.account.equity;
        if equity > peak {
            peak = equity;
        }
        let dd = peak - equity;
        if dd > max_dd {
            max_dd = dd;
        }

        let max_dd_pct = if peak > 0.0 { max_dd / peak } else { 0.0 };
        Drawdown {
            peak_equity: peak,
            trough_equity: peak - max_dd,
            max_drawdown: max_dd,
            max_drawdown_pct: max_dd_pct,
        }
    }

    /// Win rate statistics from deals with determinate P&L.
    ///
    /// A trade is counted when a deal has non-zero net P&L. Winning trades
    /// have net P&L > 0; losing trades have net P&L < 0.
    pub fn win_rate(&self) -> WinRate {
        let mut total: u64 = 0;
        let mut winning: u64 = 0;
        let mut losing: u64 = 0;
        for deal in &self.deals {
            let pnl = Self::deal_net_pnl(deal);
            if pnl != 0.0 {
                total += 1;
                if pnl > 0.0 {
                    winning += 1;
                } else {
                    losing += 1;
                }
            }
        }
        let win_rate = if total > 0 {
            winning as f64 / total as f64
        } else {
            0.0
        };
        WinRate {
            total_trades: total,
            winning_trades: winning,
            losing_trades: losing,
            win_rate,
        }
    }

    /// Compute the full analytics report.
    pub fn report(&self) -> PortfolioAnalyticsReport {
        PortfolioAnalyticsReport {
            exposure_by_symbol: self.exposure_by_symbol(),
            daily_pnl: self.daily_pnl(),
            drawdown: self.drawdown(),
            realized_pnl: self.realized_pnl(),
            unrealized_pnl: self.unrealized_pnl(),
            total_pnl: self.total_pnl(),
            win_rate: self.win_rate(),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::*;
    use crate::types::{DealEntry, OrderType};

    fn test_account() -> AccountInfo {
        AccountInfo {
            balance: 10_000.0,
            equity: 10_250.0,
            profit: 250.0,
            currency: "USD".into(),
            ..AccountInfo::default()
        }
    }

    fn test_position(
        ticket: u64,
        symbol: &str,
        direction: OrderType,
        volume: f64,
        profit: f64,
    ) -> Position {
        Position {
            ticket,
            time: 1_700_000_000,
            position_type: direction,
            magic: 12345,
            volume,
            price_open: 1.0800,
            stop_loss: 0.0,
            take_profit: 0.0,
            price_current: 1.0850,
            profit,
            swap: 0.0,
            symbol: symbol.to_string(),
            comment: String::new(),
            identifier: 0,
            reason: 0,
            time_msc: 0,
            time_update: 1_700_000_000,
            time_update_msc: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn test_deal(
        ticket: u64,
        time: i64,
        direction: OrderType,
        entry: i32,
        volume: f64,
        price: f64,
        profit: f64,
        commission: f64,
        swap: f64,
        fee: f64,
        symbol: &str,
    ) -> Deal {
        Deal {
            ticket,
            order: 100,
            position_id: 1000,
            time,
            time_msc: time * 1000,
            direction,
            entry: DealEntry::from_raw(entry),
            magic: 12345,
            volume,
            price,
            commission,
            swap,
            profit,
            fee,
            reason: 0,
            symbol: symbol.to_string(),
            comment: String::new(),
            external_id: String::new(),
        }
    }

    #[test]
    fn test_exposure_by_symbol_empty() {
        let analytics = PortfolioAnalytics::new(vec![], vec![], test_account());
        assert!(analytics.exposure_by_symbol().is_empty());
    }

    #[test]
    fn test_exposure_by_symbol_single_position() {
        let positions = vec![test_position(1, "EURUSD", OrderType::Buy, 1.0, 0.0)];
        let analytics = PortfolioAnalytics::new(positions, vec![], test_account());
        let exposures = analytics.exposure_by_symbol();
        assert_eq!(exposures.len(), 1);
        assert_eq!(exposures[0].symbol, "EURUSD");
        assert_eq!(exposures[0].buy_volume, 1.0);
        assert_eq!(exposures[0].sell_volume, 0.0);
        assert_eq!(exposures[0].net_volume, 1.0);
    }

    #[test]
    fn test_exposure_by_symbol_mixed() {
        let positions = vec![
            test_position(1, "EURUSD", OrderType::Buy, 1.0, 0.0),
            test_position(2, "EURUSD", OrderType::Sell, 0.5, 0.0),
            test_position(3, "GBPUSD", OrderType::Buy, 2.0, 0.0),
        ];
        let analytics = PortfolioAnalytics::new(positions, vec![], test_account());
        let exposures = analytics.exposure_by_symbol();
        assert_eq!(exposures.len(), 2);

        let eur = exposures.iter().find(|e| e.symbol == "EURUSD").unwrap();
        assert_eq!(eur.buy_volume, 1.0);
        assert_eq!(eur.sell_volume, 0.5);
        assert_eq!(eur.net_volume, 0.5);

        let gbp = exposures.iter().find(|e| e.symbol == "GBPUSD").unwrap();
        assert_eq!(gbp.buy_volume, 2.0);
        assert_eq!(gbp.sell_volume, 0.0);
        assert_eq!(gbp.net_volume, 2.0);
    }

    #[test]
    fn test_realized_pnl_from_deals() {
        let deals = vec![
            test_deal(
                1,
                1_700_000_000,
                OrderType::Buy,
                0,
                1.0,
                1.0800,
                50.0,
                5.0,
                2.0,
                1.0,
                "EURUSD",
            ),
            test_deal(
                2,
                1_700_000_100,
                OrderType::Sell,
                1,
                1.0,
                1.0850,
                -30.0,
                3.0,
                -1.0,
                0.5,
                "EURUSD",
            ),
        ];
        let analytics = PortfolioAnalytics::new(vec![], deals, test_account());
        // Deal 1: 50.0 - 5.0 + 2.0 - 1.0 = 46.0
        // Deal 2: -30.0 - 3.0 + (-1.0) - 0.5 = -34.5
        // Total: 11.5
        assert!((analytics.realized_pnl() - 11.5).abs() < 1e-9);
    }

    #[test]
    fn test_unrealized_pnl_from_positions_and_account() {
        let positions = vec![
            test_position(1, "EURUSD", OrderType::Buy, 1.0, 100.0),
            test_position(2, "GBPUSD", OrderType::Sell, 0.5, -50.0),
        ];
        let account = AccountInfo {
            profit: 250.0,
            ..test_account()
        };
        let analytics = PortfolioAnalytics::new(positions, vec![], account);
        // Position profit: 100.0 + (-50.0) = 50.0, plus account.profit 250.0 = 300.0
        assert!((analytics.unrealized_pnl() - 300.0).abs() < 1e-9);
    }

    #[test]
    fn test_total_pnl() {
        let deals = vec![test_deal(
            1,
            1_700_000_000,
            OrderType::Buy,
            0,
            1.0,
            1.0800,
            50.0,
            5.0,
            2.0,
            1.0,
            "EURUSD",
        )];
        let positions = vec![test_position(1, "EURUSD", OrderType::Buy, 1.0, 75.0)];
        let account = AccountInfo {
            profit: 250.0,
            ..test_account()
        };
        let analytics = PortfolioAnalytics::new(positions, deals, account);
        // Realized: 50.0 - 5.0 + 2.0 - 1.0 = 46.0
        // Unrealized: 75.0 + 250.0 = 325.0
        // Total: 371.0
        assert!((analytics.total_pnl() - 371.0).abs() < 1e-9);
    }

    #[test]
    fn test_daily_pnl_groups_by_day() {
        let day1 = 1_700_000_000 / SECONDS_PER_DAY;
        let day2 = day1 + 1;
        let deals = vec![
            test_deal(
                1,
                day1 * SECONDS_PER_DAY,
                OrderType::Buy,
                0,
                1.0,
                1.0800,
                50.0,
                0.0,
                0.0,
                0.0,
                "EURUSD",
            ),
            test_deal(
                2,
                day2 * SECONDS_PER_DAY,
                OrderType::Sell,
                1,
                1.0,
                1.0850,
                -30.0,
                0.0,
                0.0,
                0.0,
                "EURUSD",
            ),
        ];
        let analytics = PortfolioAnalytics::new(vec![], deals, test_account());
        let daily = analytics.daily_pnl();
        assert_eq!(daily.len(), 2);
        assert_eq!(daily[0].day, day1);
        assert!((daily[0].realized - 50.0).abs() < 1e-9);
        assert_eq!(daily[1].day, day2);
        assert!((daily[1].realized - (-30.0)).abs() < 1e-9);
    }

    #[test]
    fn test_daily_pnl_attributes_unrealized_to_latest_day() {
        let day1 = 1_700_000_000 / SECONDS_PER_DAY;
        let deals = vec![test_deal(
            1,
            day1 * SECONDS_PER_DAY,
            OrderType::Buy,
            0,
            1.0,
            1.0800,
            50.0,
            0.0,
            0.0,
            0.0,
            "EURUSD",
        )];
        let positions = vec![test_position(1, "EURUSD", OrderType::Buy, 1.0, 100.0)];
        let account = AccountInfo {
            profit: 150.0,
            ..test_account()
        };
        let analytics = PortfolioAnalytics::new(positions, deals, account);
        let daily = analytics.daily_pnl();
        assert_eq!(daily.len(), 1);
        assert_eq!(daily[0].day, day1);
        assert!((daily[0].realized - 50.0).abs() < 1e-9);
        assert!((daily[0].unrealized - 250.0).abs() < 1e-9); // 100 + 150
        assert!((daily[0].total - 300.0).abs() < 1e-9);
    }

    #[test]
    fn test_drawdown_no_deals() {
        let analytics = PortfolioAnalytics::new(vec![], vec![], test_account());
        let dd = analytics.drawdown();
        // Starts at balance 10000, ends at equity 10250, peak 10250
        assert!((dd.peak_equity - 10250.0).abs() < 1e-9);
        assert!((dd.max_drawdown - 0.0).abs() < 1e-9);
        assert!((dd.max_drawdown_pct - 0.0).abs() < 1e-9);
    }

    #[test]
    fn test_drawdown_with_decline() {
        let account = AccountInfo {
            balance: 10_000.0,
            equity: 9_000.0,
            profit: 0.0,
            ..test_account()
        };
        let deals = vec![
            test_deal(
                1,
                1_700_000_000,
                OrderType::Buy,
                0,
                1.0,
                1.0800,
                100.0,
                0.0,
                0.0,
                0.0,
                "EURUSD",
            ),
            test_deal(
                2,
                1_700_000_100,
                OrderType::Sell,
                1,
                1.0,
                1.0850,
                -2000.0,
                0.0,
                0.0,
                0.0,
                "EURUSD",
            ),
        ];
        let analytics = PortfolioAnalytics::new(vec![], deals, account);
        let dd = analytics.drawdown();
        // equity: 10000 -> 10100 (peak) -> 8100 -> final 9000 (account.equity)
        // peak = 10100, trough = 8100, max_dd = 2000
        assert!((dd.peak_equity - 10100.0).abs() < 1e-9);
        assert!((dd.trough_equity - 8100.0).abs() < 1e-9);
        assert!((dd.max_drawdown - 2000.0).abs() < 1e-9);
        assert!((dd.max_drawdown_pct - (2000.0 / 10100.0)).abs() < 1e-9);
    }

    #[test]
    fn test_win_rate() {
        let deals = vec![
            test_deal(
                1,
                1_700_000_000,
                OrderType::Buy,
                0,
                1.0,
                1.0800,
                50.0,
                0.0,
                0.0,
                0.0,
                "EURUSD",
            ), // +50 win
            test_deal(
                2,
                1_700_000_100,
                OrderType::Sell,
                1,
                1.0,
                1.0850,
                -30.0,
                0.0,
                0.0,
                0.0,
                "EURUSD",
            ), // -30 loss
            test_deal(
                3,
                1_700_000_200,
                OrderType::Buy,
                0,
                1.0,
                1.0800,
                0.0,
                0.0,
                0.0,
                0.0,
                "EURUSD",
            ), // 0 (not counted)
        ];
        let analytics = PortfolioAnalytics::new(vec![], deals, test_account());
        let wr = analytics.win_rate();
        assert_eq!(wr.total_trades, 2);
        assert_eq!(wr.winning_trades, 1);
        assert_eq!(wr.losing_trades, 1);
        assert!((wr.win_rate - 0.5).abs() < 1e-9);
    }

    #[test]
    fn test_win_rate_no_trades() {
        let analytics = PortfolioAnalytics::new(vec![], vec![], test_account());
        let wr = analytics.win_rate();
        assert_eq!(wr.total_trades, 0);
        assert_eq!(wr.winning_trades, 0);
        assert_eq!(wr.losing_trades, 0);
        assert!((wr.win_rate - 0.0).abs() < 1e-9);
    }

    #[test]
    fn test_full_report() {
        let positions = vec![test_position(1, "EURUSD", OrderType::Buy, 1.0, 100.0)];
        let deals = vec![test_deal(
            1,
            1_700_000_000,
            OrderType::Buy,
            0,
            1.0,
            1.0800,
            50.0,
            5.0,
            2.0,
            1.0,
            "EURUSD",
        )];
        let account = AccountInfo {
            profit: 250.0,
            ..test_account()
        };
        let analytics = PortfolioAnalytics::new(positions, deals, account);
        let report = analytics.report();

        assert_eq!(report.exposure_by_symbol.len(), 1);
        assert_eq!(report.exposure_by_symbol[0].symbol, "EURUSD");
        assert!((report.realized_pnl - 46.0).abs() < 1e-9);
        assert!((report.unrealized_pnl - 350.0).abs() < 1e-9); // 100 + 250
        assert!((report.total_pnl - 396.0).abs() < 1e-9); // 46 + 350
        assert_eq!(report.daily_pnl.len(), 1);
        assert_eq!(report.win_rate.total_trades, 1);
        assert_eq!(report.win_rate.winning_trades, 1);
        assert!((report.win_rate.win_rate - 1.0).abs() < 1e-9);
    }

    #[test]
    fn test_from_position_book() {
        use crate::position_book::BookDealEntry;
        use crate::types::TradeEvent;

        let mut book = PositionBook::new(None);
        let open_event = TradeEvent {
            deal: 501,
            order: 100,
            position: 1001,
            time: 1_700_000_000,
            trans_type: 1,
            order_type: OrderType::Buy,
            price: 1.0850,
            volume: 1.0,
            sl: 1.0800,
            tp: 1.0950,
            symbol: "EURUSD".to_string(),
            comment: "test".to_string(),
            deal_entry: BookDealEntry::In as i32,
            deal_type: OrderType::Buy as i32,
            deal_magic: 12345,
            deal_position_id: 1001,
            deal_reason: 0,
            request_id: 0,
            retcode: 0,
            event_seq: 1,
        };
        book.apply_trade_event(&open_event);

        let account = test_account();
        let analytics = PortfolioAnalytics::from_position_book(&book, &account);
        assert_eq!(analytics.positions.len(), 1);
        assert_eq!(analytics.positions[0].symbol, "EURUSD");
        assert!((analytics.positions[0].volume - 1.0).abs() < 1e-9);
        assert_eq!(analytics.deals.len(), 0);
    }

    #[test]
    fn test_with_deals() {
        let account = test_account();
        let analytics = PortfolioAnalytics::new(vec![], vec![], account.clone());
        assert!(analytics.deals.is_empty());

        let deals = vec![test_deal(
            1,
            1_700_000_000,
            OrderType::Buy,
            0,
            1.0,
            1.0800,
            50.0,
            0.0,
            0.0,
            0.0,
            "EURUSD",
        )];
        let analytics = analytics.with_deals(deals);
        assert_eq!(analytics.deals.len(), 1);
    }
}
