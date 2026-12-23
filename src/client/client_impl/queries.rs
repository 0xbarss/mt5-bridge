use crate::error::{Mt5Error, Result};
use crate::types::*;
use crate::CalendarEvent;

use super::client::Mt5Client;

impl Mt5Client {
    /// Query all active open positions in MetaTrader 5.
    pub fn positions(&self) -> Result<Vec<Position>> {
        self.positions_filtered(None, None)
    }

    /// Query open positions filtered by magic number and/or symbol.
    pub fn positions_filtered(
        &self,
        magic: Option<u64>,
        symbol: Option<&str>,
    ) -> Result<Vec<Position>> {
        self.direct.positions_filtered(magic, symbol)
    }

    /// Query all active working pending orders in MetaTrader 5.
    pub fn pending_orders(&self) -> Result<Vec<WorkingOrder>> {
        self.pending_orders_filtered(None, None)
    }

    /// Query active working pending orders filtered by magic number and/or symbol.
    pub fn pending_orders_filtered(
        &self,
        magic: Option<u64>,
        symbol: Option<&str>,
    ) -> Result<Vec<WorkingOrder>> {
        self.direct.pending_orders_filtered(magic, symbol)
    }

    /// Maximum number of deals fetched per page by deal history queries.
    pub const DEALS_CAPACITY: usize = 4096;

    /// Query all completed trade deals (MT5 trade history) within `from <= time <= to`, in UTC seconds.
    pub fn deals(&self, from: i64, to: i64) -> Result<Vec<Deal>> {
        self.deals_filtered(from, to, None, None)
    }

    /// Query completed trade deals (MT5 trade history) with `from <= time <= to`, in UTC seconds,
    /// optionally filtered by magic number and/or symbol.
    ///
    /// Deal history is the authoritative record of what actually executed. It lets
    /// reconciliation reconstruct fill-by-fill volume, average price and deal tickets
    /// independently of whether a synchronous [`TradeResult`] ever reached the caller, and it
    /// still shows fills whose position has since been closed.
    ///
    /// Responses larger than Wine's ~64KB named pipe buffer are automatically bisected into
    /// smaller time windows (status -2 from the EA), so the complete matching history is
    /// returned without pipe stalls.
    pub fn deals_filtered(
        &self,
        from: i64,
        to: i64,
        magic: Option<u64>,
        symbol: Option<&str>,
    ) -> Result<Vec<Deal>> {
        self.history_deals_filtered(from, to, magic, symbol, None, None)
    }

    /// Query completed trade deals (MT5 trade history), optionally filtered by magic number,
    /// symbol, deal ticket, and/or position identifier.
    ///
    /// When `ticket` or `position` is supplied, the EA searches the complete available deal
    /// history and ignores the `[from, to]` range, matching the official MT5 history query
    /// semantics. Otherwise only deals with `from <= time <= to` are returned.
    ///
    /// Responses larger than Wine's ~64KB named pipe buffer are automatically bisected into
    /// smaller time windows (status -2 from the EA), so the complete matching history is
    /// returned without pipe stalls.
    pub fn history_deals_filtered(
        &self,
        from: i64,
        to: i64,
        magic: Option<u64>,
        symbol: Option<&str>,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> Result<Vec<Deal>> {
        if from > to {
            return Err(Mt5Error::InvalidTimeRange {
                start: from,
                end: to,
            });
        }

        // When filtering by ticket or position, the EA ignores [from, to]; no bisection needed.
        if ticket.is_some() || position.is_some() {
            return self
                .direct
                .history_deals_filtered(from, to, magic, symbol, ticket, position)
                .map_err(|status| Mt5Error::DealsFailed(status));
        }

        let mut all_deals = Vec::new();
        // Process [start, mid] before [mid, end] via LIFO stack so deals stay chronological.
        let mut stack = vec![(from, to)];
        while let Some((start, end)) = stack.pop() {
            match self
                .direct
                .history_deals_filtered(start, end, magic, symbol, None, None)
            {
                Ok(chunk) => {
                    if let Some(last_time) = all_deals.last().map(|d: &Deal| d.time) {
                        all_deals.extend(chunk.into_iter().filter(|d| d.time > last_time));
                    } else {
                        all_deals.extend(chunk);
                    }
                }
                Err(-2) if end.saturating_sub(start) >= 2 => {
                    let mid = start + (end - start) / 2;
                    stack.push((mid, end));
                    stack.push((start, mid));
                }
                Err(status) => {
                    return Err(Mt5Error::DealsFailed(status));
                }
            }
        }
        Ok(all_deals)
    }

    /// Query the number of historical orders in `[from, to]` (UTC seconds).
    pub fn history_orders_total(&self, from: i64, to: i64) -> Result<u32> {
        if from > to {
            return Err(Mt5Error::InvalidTimeRange {
                start: from,
                end: to,
            });
        }
        self.direct.history_orders_total(from, to)
    }

    /// Maximum number of historical orders fetched by a single
    /// [`history_orders_filtered`](Self::history_orders_filtered) call.
    pub const HISTORY_ORDERS_CAPACITY: usize = 4096;

    /// Query historical orders (filled, canceled, expired, or rejected) in `[from, to]`
    /// (UTC seconds).
    pub fn history_orders(&self, from: i64, to: i64) -> Result<Vec<HistoryOrder>> {
        self.history_orders_filtered(from, to, None, None)
    }

    /// Query historical orders (filled, canceled, expired, or rejected), optionally filtered
    /// by order ticket and/or position identifier.
    ///
    /// When `ticket` or `position` is supplied, the EA searches the complete available order
    /// history and ignores the `[from, to]` range, matching the official MT5 history query
    /// semantics. Otherwise only orders with `from <= time_setup <= to` are returned.
    ///
    /// If the result would exceed [`HISTORY_ORDERS_CAPACITY`](Self::HISTORY_ORDERS_CAPACITY),
    /// an error is returned instead of a silently truncated list. Narrow the time window or
    /// filter and retry.
    pub fn history_orders_filtered(
        &self,
        from: i64,
        to: i64,
        ticket: Option<u64>,
        position: Option<u64>,
    ) -> Result<Vec<HistoryOrder>> {
        if from > to {
            return Err(Mt5Error::InvalidTimeRange {
                start: from,
                end: to,
            });
        }
        self.direct
            .history_orders_filtered(from, to, ticket, position)
    }

    /// Maximum number of symbols returned by a single [`symbols`](Self::symbols) call.
    pub const SYMBOLS_PAGE_SIZE: u32 = 1000;

    /// Maximum symbol name length in bytes (MT5 symbol names fit in a 32-byte fixed field).
    pub const SYMBOL_NAME_MAX_BYTES: usize = 32;

    /// Query the total number of symbols available in MT5 Market Watch.
    pub fn symbols_total(&self) -> Result<u32> {
        self.direct.symbols_total()
    }

    /// Query a page of symbols from MT5 Market Watch.
    ///
    /// Returns up to `page_size` [`SymbolInfo`] entries starting at `page * page_size`.
    /// Use [`symbols`](Self::symbols) to fetch all symbols in one call (paging internally).
    pub fn symbols_page(&self, page: u32, page_size: u32) -> Result<Vec<SymbolInfo>> {
        self.direct.symbols_page(page, page_size)
    }

    /// Query all symbols available in MT5 Market Watch.
    ///
    /// Pages through [`symbols_page`](Self::symbols_page) internally using [`SYMBOLS_PAGE_SIZE`](Self::SYMBOLS_PAGE_SIZE).
    /// On any page error, returns the symbols collected so far along with the error.
    pub fn symbols(&self) -> Result<Vec<SymbolInfo>> {
        let mut all = Vec::new();
        let mut page = 0u32;
        loop {
            let page_syms = self.symbols_page(page, Self::SYMBOLS_PAGE_SIZE)?;
            let page_len = page_syms.len();
            all.extend(page_syms);
            if page_len < Self::SYMBOLS_PAGE_SIZE as usize {
                break;
            }
            page += 1;
        }
        Ok(all)
    }

    /// Query symbols filtered by predicate `f`.
    pub fn symbols_filtered(&self, f: impl Fn(&SymbolInfo) -> bool) -> Result<Vec<SymbolInfo>> {
        let all = self.symbols()?;
        Ok(all.into_iter().filter(|s| f(s)).collect())
    }

    /// Select or deselect a symbol in MT5 Market Watch.
    ///
    /// When `enable` is true, the symbol is added to Market Watch (required before
    /// many MT5 operations such as `copy_bars` or `symbol_info`).
    pub fn symbol_select(&self, symbol: &str, enable: bool) -> Result<()> {
        self.direct.symbol_select(symbol, enable)
    }

    /// Query economic calendar events for the UTC half-open interval `[from, to)`.
    pub fn calendar_events(&self, from: u64, to: u64) -> Result<Vec<CalendarEvent>> {
        self.direct.calendar_events(from, to)
    }

    /// Query the countries that have economic calendar events.
    ///
    /// Returns country names (e.g. `"US"`, `"EU"`, `"JP"`) suitable for pairing
    /// with [`crate::NewsFilter::currencies`] gating.
    pub fn calendar_countries(&self) -> Result<Vec<String>> {
        self.direct.calendar_countries()
    }

    /// Query a one-shot DOM snapshot for a symbol.
    ///
    /// Wraps MT5 `MarketBookGet` via [`DirectClient::book_get`] (`CMD_BOOK_GET`).
    pub fn book_get(&self, symbol: &str) -> Result<OrderBookSnapshot> {
        self.direct.book_get(symbol)
    }
}
