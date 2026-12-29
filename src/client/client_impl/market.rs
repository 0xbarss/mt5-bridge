use crate::error::{Mt5Error, Result};
use crate::types::*;
use std::ffi::CString;
#[cfg(test)]
use time::{Duration, OffsetDateTime, Weekday};
use tracing::warn;

use super::client::Mt5Client;

/// Maximum bars per single-frame response — keeps each response under Wine's
/// ~64KB named pipe buffer (~1000 bars @ 60 B/bar). Must match the EA's
/// `BAR_LIST_CAPACITY` in `mql5/Include/Mt5Bridge/MarketData_Rates.mqh`.
pub(crate) const BAR_LIST_CAPACITY: usize = 1000;

#[cfg(test)]
fn range_overlaps_weekday(start: i64, end: i64) -> bool {
    let start = match OffsetDateTime::from_unix_timestamp(start) {
        Ok(value) => value,
        Err(_) => return false,
    };
    let end = match OffsetDateTime::from_unix_timestamp(end) {
        Ok(value) => value,
        Err(_) => return false,
    };
    let mut day = start.date();
    let last_day = end.date();
    while day <= last_day {
        if !matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday) {
            return true;
        }
        day = match day.checked_add(Duration::days(1)) {
            Some(next) => next,
            None => break,
        };
    }
    false
}

impl Mt5Client {
    /// Query the latest price tick for a symbol.
    pub fn symbol_tick(&self, symbol: &str) -> Result<Tick> {
        self.direct.symbol_tick(symbol)
    }

    /// Fetch historical rates (OHLCV bars) within a UTC timestamp range `[from, to]`.
    pub fn copy_rates(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        from: i64,
        to: i64,
    ) -> Result<Vec<Rate>> {
        if from > to {
            return Err(Mt5Error::InvalidTimeRange {
                start: from,
                end: to,
            });
        }

        let _ = CString::new(symbol)?;
        let tf_const = timeframe.to_mt5_const();
        let tf_secs = timeframe.seconds().max(1);

        // Maximum limit to prevent unbounded memory allocation in a single unchunked call
        const MAX_SINGLE_FETCH_BARS: i64 = 1_000_000;
        let diff_bars = (to - from) / tf_secs;
        if diff_bars > MAX_SINGLE_FETCH_BARS {
            return Err(Mt5Error::Other(format!(
                "Requested range ({diff_bars} bars) exceeds maximum single fetch limit of {MAX_SINGLE_FETCH_BARS} bars. Please use copy_rates_chunked() for large historical datasets."
            )));
        }

        let estimated_bars = ((to - from) / tf_secs + 100).max(100) as usize;

        let mut all_rates = Vec::new();
        // Process [start, mid] before [mid, end] via LIFO stack so bars stay chronological.
        let mut stack = vec![(from, to)];
        while let Some((start, end)) = stack.pop() {
            match self
                .direct
                .fetch_rates_raw(symbol, tf_const, start, end, estimated_bars)
            {
                Ok(chunk) => {
                    if let Some(last_time) = all_rates.last().map(|r: &Rate| r.time) {
                        all_rates.extend(chunk.into_iter().filter(|r| r.time > last_time));
                    } else {
                        all_rates.extend(chunk);
                    }
                }
                Err(-2) if end.saturating_sub(start) >= 2 => {
                    let mid = start + (end - start) / 2;
                    stack.push((mid, end));
                    stack.push((start, mid));
                }
                Err(status) => {
                    return Err(Mt5Error::CopyRatesFailed {
                        symbol: symbol.to_string(),
                        status,
                    })
                }
            }
        }
        Ok(all_rates)
    }

    /// Fetch historical rates (OHLCV plus `spread` and `real_volume`) within `[from, to]`.
    ///
    /// Matches the official MetaTrader 5 `copy_rates_range` name. Timestamps are
    /// converted to UTC by default (`InpConvertToUTC = true` on the EA).
    pub fn copy_rates_range(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        from: i64,
        to: i64,
    ) -> Result<Vec<Rate>> {
        self.copy_rates(symbol, timeframe, from, to)
    }

    /// Fetch up to `count` historical rates (OHLCV plus `spread` and `real_volume`)
    /// ending at or before `date_from` (UTC seconds), in chronological order.
    ///
    /// Matches the official MetaTrader 5 `copy_rates_from` semantics.
    ///
    /// Responses larger than Wine's ~64KB named pipe buffer are automatically
    /// bisected into smaller count chunks (status -2 from the EA), so the complete
    /// history is returned without pipe stalls.
    pub fn copy_rates_from(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        date_from: i64,
        count: usize,
    ) -> Result<Vec<Rate>> {
        let _ = CString::new(symbol)?;
        if count == 0 {
            return Ok(Vec::new());
        }

        const MAX_SINGLE_FETCH_BARS: usize = 1_000_000;
        if count > MAX_SINGLE_FETCH_BARS {
            return Err(Mt5Error::Other(format!(
                "Requested count ({count} bars) exceeds maximum single fetch limit of {MAX_SINGLE_FETCH_BARS} bars."
            )));
        }

        let tf_const = timeframe.to_mt5_const();

        let mut all_rates = Vec::with_capacity(count);
        let mut remaining = count;
        let mut current_from = date_from;
        let mut page_size = BAR_LIST_CAPACITY;

        while remaining > 0 {
            let fetch_count = remaining.min(page_size);
            let count_i32 = i32::try_from(fetch_count).unwrap_or(i32::MAX);
            match self
                .direct
                .fetch_rates_from_raw(symbol, tf_const, current_from, count_i32)
            {
                Ok(chunk) => {
                    if chunk.is_empty() {
                        break; // no more bars available
                    }
                    let chunk_len = chunk.len();
                    remaining = remaining.saturating_sub(chunk_len);
                    all_rates.extend(chunk);
                    // Advance past the last bar's time for the next chunk.
                    current_from = all_rates.last().map(|r| r.time + 1).unwrap_or(current_from);
                }
                Err(-2) => {
                    // Response too large; halve the page size and retry the same window.
                    // Do not subtract unfetched bars from remaining — they were never fetched.
                    let half = fetch_count / 2;
                    if half == 0 {
                        return Err(Mt5Error::CopyRatesFailed {
                            symbol: symbol.to_string(),
                            status: -2,
                        });
                    }
                    // Retain the reduced page size for the retry.
                    page_size = half;
                }
                Err(status) => {
                    return Err(Mt5Error::CopyRatesFailed {
                        symbol: symbol.to_string(),
                        status,
                    })
                }
            }
        }

        // Deduplicate by timestamp (boundary bars may repeat across chunks).
        all_rates.sort_by_key(|r| r.time);
        all_rates.dedup_by_key(|r| r.time);
        Ok(all_rates)
    }

    /// Fetch up to `count` historical rates (OHLCV plus `spread` and `real_volume`)
    /// starting at bar index `start_pos` (`0` = current bar, counting backwards),
    /// returned in chronological order.
    ///
    /// Matches the official MetaTrader 5 `copy_rates_from_pos` semantics.
    ///
    /// Responses larger than Wine's ~64KB named pipe buffer are automatically
    /// bisected into smaller count chunks (status -2 from the EA), so the complete
    /// history is returned without pipe stalls.
    pub fn copy_rates_from_pos(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        start_pos: usize,
        count: usize,
    ) -> Result<Vec<Rate>> {
        let _ = CString::new(symbol)?;
        if count == 0 {
            return Ok(Vec::new());
        }

        let start_pos_i32 = i32::try_from(start_pos).map_err(|_| {
            Mt5Error::Other(format!(
                "Requested start_pos ({start_pos}) exceeds maximum supported bar index ({}).",
                i32::MAX
            ))
        })?;

        const MAX_SINGLE_FETCH_BARS: usize = 1_000_000;
        if count > MAX_SINGLE_FETCH_BARS {
            return Err(Mt5Error::Other(format!(
                "Requested count ({count} bars) exceeds maximum single fetch limit of {MAX_SINGLE_FETCH_BARS} bars."
            )));
        }

        let tf_const = timeframe.to_mt5_const();

        let mut all_rates = Vec::with_capacity(count);
        let mut remaining = count;
        let mut current_pos = start_pos_i32;
        let mut page_size = BAR_LIST_CAPACITY;

        while remaining > 0 {
            let fetch_count = remaining.min(page_size);
            let count_i32 = i32::try_from(fetch_count).unwrap_or(i32::MAX);
            match self
                .direct
                .fetch_rates_from_pos_raw(symbol, tf_const, current_pos, count_i32)
            {
                Ok(chunk) => {
                    if chunk.is_empty() {
                        break; // no more bars available
                    }
                    let chunk_len = chunk.len();
                    remaining = remaining.saturating_sub(chunk_len);
                    all_rates.extend(chunk);
                    // Advance position by the number of bars received.
                    current_pos = current_pos.saturating_add(chunk_len as i32);
                }
                Err(-2) => {
                    // Response too large; halve the page size and retry the same window.
                    // Do not subtract unfetched bars from remaining — they were never fetched.
                    let half = fetch_count / 2;
                    if half == 0 {
                        return Err(Mt5Error::CopyRatesFailed {
                            symbol: symbol.to_string(),
                            status: -2,
                        });
                    }
                    // Retain the reduced page size for the retry.
                    page_size = half;
                }
                Err(status) => {
                    return Err(Mt5Error::CopyRatesFailed {
                        symbol: symbol.to_string(),
                        status,
                    })
                }
            }
        }

        // Deduplicate by timestamp (boundary bars may repeat across chunks).
        all_rates.sort_by_key(|r| r.time);
        all_rates.dedup_by_key(|r| r.time);
        Ok(all_rates)
    }

    /// Fetch up to `count` historical ticks starting from `date_from` (UTC seconds),
    /// filtered by `flags` (`CopyTicksFlags::All`, `Info`, or `Trade`), in chronological order.
    ///
    /// Matches the official MetaTrader 5 `copy_ticks_from` semantics.
    pub fn copy_ticks_from(
        &self,
        symbol: &str,
        date_from: i64,
        count: usize,
        flags: CopyTicksFlags,
    ) -> Result<Vec<Tick>> {
        let _ = CString::new(symbol)?;
        if count == 0 {
            return Ok(Vec::new());
        }

        const MAX_SINGLE_FETCH_TICKS: usize = 1_000_000;
        if count > MAX_SINGLE_FETCH_TICKS {
            return Err(Mt5Error::Other(format!(
                "Requested count ({count} ticks) exceeds maximum single fetch limit of {MAX_SINGLE_FETCH_TICKS} ticks."
            )));
        }

        page_ticks(date_from, count, |from, want| {
            self.direct
                .fetch_ticks_from_raw(symbol, from, want as i32, flags.to_mt5_const())
        })
        .map_err(|status| Mt5Error::CopyTicksFailed {
            symbol: symbol.to_string(),
            status,
        })
    }

    /// Fetch historical ticks within `[date_from, date_to]` (UTC seconds),
    /// filtered by `flags` (`CopyTicksFlags::All`, `Info`, or `Trade`), in chronological order.
    ///
    /// Automatically chunks oversized ranges when a single response exceeds the
    /// protocol frame limit (`status == -2`), bisecting the time window and
    /// deduplicating boundary ticks.
    ///
    /// Matches the official MetaTrader 5 `copy_ticks_range` semantics.
    pub fn copy_ticks_range(
        &self,
        symbol: &str,
        date_from: i64,
        date_to: i64,
        flags: CopyTicksFlags,
    ) -> Result<Vec<Tick>> {
        if date_from > date_to {
            return Err(Mt5Error::InvalidTimeRange {
                start: date_from,
                end: date_to,
            });
        }
        let _ = CString::new(symbol)?;
        let flags_const = flags.to_mt5_const();

        let mut all_ticks = Vec::new();
        // Process [start, mid] before [mid, end] via LIFO stack so ticks stay chronological.
        let mut stack = vec![(date_from, date_to)];
        while let Some((start, end)) = stack.pop() {
            match self
                .direct
                .fetch_ticks_range_raw(symbol, start, end, flags_const)
            {
                Ok(chunk) => {
                    // Split windows share their boundary instant, which the left
                    // half already returned: skip it in the right half.
                    let boundary_msc = start.saturating_mul(1000);
                    all_ticks.extend(
                        chunk
                            .into_iter()
                            .filter(|t| start == date_from || t.time_msc > boundary_msc),
                    );
                }
                Err(-2) if end.saturating_sub(start) >= 2 => {
                    let mid = start + (end - start) / 2;
                    // The EA reads [start*1000, end*1000] in milliseconds, so the
                    // halves must share `mid`. Starting the right half at mid + 1
                    // would drop every tick between mid.001 and mid.999.
                    stack.push((mid, end));
                    stack.push((start, mid));
                }
                Err(status) => {
                    return Err(Mt5Error::CopyTicksFailed {
                        symbol: symbol.to_string(),
                        status,
                    });
                }
            }
        }
        all_ticks.sort_by_key(|t| t.time_msc);
        Ok(all_ticks)
    }

    /// Robust, chunked historical data downloader with completeness and missing range tracking.
    ///
    /// Each page is capped at `BAR_LIST_CAPACITY` bars so a single frame never exceeds the
    /// EA's response limit; oversized windows are bisected automatically. Returns a
    /// [`HistoryResult`] whose `missing_ranges` lists any windows that could not be fetched.
    pub fn copy_rates_chunked_detailed(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        start: i64,
        end: i64,
        chunk_bars: usize,
    ) -> Result<HistoryResult> {
        self.copy_rates_chunked_cancellable(symbol, timeframe, start, end, chunk_bars, None)
    }

    /// Robust, chunked historical data downloader with cancellation token support.
    ///
    /// Each page is capped at `BAR_LIST_CAPACITY` bars (`chunk_bars` is clamped to that
    /// limit), oversized windows are bisected before fetching, and each page is fetched
    /// exactly once. On cooperative cancellation the partial result is returned with
    /// [`HistoryState::Cancelled`].
    pub fn copy_rates_chunked_cancellable(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        start: i64,
        end: i64,
        chunk_bars: usize,
        cancel: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<HistoryResult> {
        if start > end {
            return Err(Mt5Error::InvalidTimeRange { start, end });
        }

        let _ = CString::new(symbol)?;
        let tf_const = timeframe.to_mt5_const();
        let tf_secs = timeframe.seconds().max(1);

        // The EA caps a single-frame response at BAR_LIST_CAPACITY bars and replies
        // with status -2 for larger ranges. Never request a window larger than that so
        // healthy ranges download completely with no false missing ranges. The effective
        // chunk is clamped here regardless of the caller-supplied chunk_bars.
        let chunk_size = chunk_bars.clamp(100, BAR_LIST_CAPACITY);

        let mut all_rates: Vec<Rate> = Vec::new();
        let mut missing_ranges: Vec<(i64, i64)> = Vec::new();

        // Work list of time windows (LIFO, mirroring copy_ticks_range/copy_rates). The
        // final sort/dedup makes processing order irrelevant to correctness, and lets
        // status -2 responses be bisected into smaller windows.
        let mut stack: Vec<(i64, i64)> = vec![(start, end)];

        while let Some((range_start, range_end)) = stack.pop() {
            if let Some(cancel_token) = cancel {
                if cancel_token.load(std::sync::atomic::Ordering::Relaxed) {
                    all_rates.sort_by_key(|r| r.time);
                    all_rates.dedup_by_key(|r| r.time);
                    return Ok(HistoryResult::new(
                        all_rates,
                        HistoryState::Cancelled,
                        missing_ranges,
                    ));
                }
            }

            // Bars potentially present in an inclusive [range_start, range_end] window.
            let window_bars = ((range_end - range_start) / tf_secs + 1).max(1) as usize;

            // Bisect oversized windows before fetching so the EA never sees a frame
            // larger than BAR_LIST_CAPACITY (avoids spurious status -2 round-trips).
            if window_bars > chunk_size && range_end.saturating_sub(range_start) >= 2 {
                let mid = range_start + (range_end - range_start) / 2;
                stack.push((mid + 1, range_end));
                stack.push((range_start, mid));
                continue;
            }

            let max_bars = window_bars;
            match self
                .direct
                .fetch_rates_raw(symbol, tf_const, range_start, range_end, max_bars)
            {
                Ok(rates) => {
                    // Fetch each page exactly once; keep bars inside the requested window.
                    let filtered: Vec<Rate> = rates
                        .into_iter()
                        .filter(|r| r.time >= range_start && r.time <= range_end)
                        .collect();
                    all_rates.extend(filtered);
                }
                Err(-2) => {
                    // Frame still too large (boundary bar) or a transient capacity limit;
                    // bisect and retry the halves rather than reporting a false missing range.
                    if range_end.saturating_sub(range_start) >= 2 {
                        let mid = range_start + (range_end - range_start) / 2;
                        stack.push((mid + 1, range_end));
                        stack.push((range_start, mid));
                    } else {
                        missing_ranges.push((range_start, range_end));
                    }
                }
                Err(_) => {
                    // Transient transport/read error: this window could not be fetched.
                    missing_ranges.push((range_start, range_end));
                }
            }
        }

        all_rates.sort_by_key(|r| r.time);
        all_rates.dedup_by_key(|r| r.time);

        let state = if missing_ranges.is_empty() {
            HistoryState::Complete
        } else {
            HistoryState::Partial
        };
        Ok(HistoryResult::new(all_rates, state, missing_ranges))
    }

    /// Robust, chunked historical data downloader.
    ///
    /// Requests historical bars in pages capped at `BAR_LIST_CAPACITY` bars each, bisecting
    /// oversized windows automatically so MetaTrader 5 has time to asynchronously fetch older
    /// history from the broker server. Logs when the download finishes with missing ranges.
    pub fn copy_rates_chunked(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        start: i64,
        end: i64,
        chunk_bars: usize,
    ) -> Result<Vec<Rate>> {
        let res = self.copy_rates_chunked_detailed(symbol, timeframe, start, end, chunk_bars)?;
        if !res.is_complete() {
            warn!(
                symbol = symbol,
                missing = res.missing_ranges.len(),
                "copy_rates_chunked finished with missing ranges"
            );
        }
        Ok(res.rates)
    }

    /// Convenience wrapper around `copy_rates` that returns clean `Bar` structures.
    pub fn copy_bars(
        &self,
        symbol: &str,
        timeframe: Timeframe,
        from: i64,
        to: i64,
    ) -> Result<Vec<Bar>> {
        let rates = self.copy_rates(symbol, timeframe, from, to)?;
        Ok(rates.into_iter().map(Bar::from).collect())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_methods)]
    use super::range_overlaps_weekday;
    use time::{Date, Duration, Month, PrimitiveDateTime, Time, Weekday};

    #[test]
    fn empty_weekday_ranges_are_treated_as_missing() {
        let monday = PrimitiveDateTime::new(
            Date::from_calendar_date(2026, Month::November, 2).unwrap(),
            Time::from_hms(9, 0, 0).unwrap(),
        )
        .assume_utc();
        let monday_later = monday.checked_add(Duration::hours(2)).unwrap();

        assert!(range_overlaps_weekday(
            monday.unix_timestamp(),
            monday_later.unix_timestamp()
        ));
        assert_eq!(monday.date().weekday(), Weekday::Monday);
    }

    #[test]
    fn weekend_only_ranges_are_allowed_to_be_empty() {
        let saturday = PrimitiveDateTime::new(
            Date::from_calendar_date(2026, Month::November, 7).unwrap(),
            Time::from_hms(9, 0, 0).unwrap(),
        )
        .assume_utc();
        let sunday = saturday.checked_add(Duration::hours(36)).unwrap();

        assert!(!range_overlaps_weekday(
            saturday.unix_timestamp(),
            sunday.unix_timestamp()
        ));
    }
}

/// Collects up to `count` ticks from `date_from` using requests small enough for
/// one response frame. `fetch(from_seconds, max)` returns ticks in time order.
fn page_ticks(
    date_from: i64,
    count: usize,
    mut fetch: impl FnMut(i64, usize) -> std::result::Result<Vec<Tick>, i32>,
) -> std::result::Result<Vec<Tick>, i32> {
    // The EA rejects a response above this many ticks (status -2).
    const PAGE_TICKS: usize = 1200;
    let mut ticks: Vec<Tick> = Vec::new();
    let mut from = date_from;
    // Ticks at or after `from` that an earlier page already returned.
    let mut overlap = 0;
    loop {
        let want = (count - ticks.len())
            .saturating_add(overlap)
            .min(PAGE_TICKS);
        let page = fetch(from, want)?;
        let received = page.len();
        ticks.extend(page.into_iter().skip(overlap));
        if received < want || ticks.len() >= count {
            break;
        }
        // Requests have one-second resolution: restart at the last tick's second.
        from = ticks.last().map_or(from, |t| t.time_msc.div_euclid(1000));
        let boundary_msc = from.saturating_mul(1000);
        overlap = ticks
            .iter()
            .rev()
            .take_while(|t| t.time_msc >= boundary_msc)
            .count();
        if overlap >= PAGE_TICKS {
            // One second holds more than a page: paging cannot advance.
            return Err(-2);
        }
    }
    ticks.truncate(count);
    Ok(ticks)
}

#[cfg(test)]
mod page_ticks_tests {
    use super::*;

    fn history(n: i64, step_ms: i64) -> Vec<Tick> {
        (0..n)
            .map(|i| {
                let raw = crate::ffi::Mt5Tick {
                    time: 1_000_000 + i * step_ms,
                    ..Default::default()
                };
                Tick::from_raw("EURUSD", raw)
            })
            .collect()
    }

    fn run(all: &[Tick], count: usize) -> std::result::Result<Vec<i64>, i32> {
        page_ticks(1000, count, |from, max| {
            assert!(max <= 1200);
            Ok(all
                .iter()
                .filter(|t| t.time_msc >= from * 1000)
                .take(max)
                .cloned()
                .collect())
        })
        .map(|v| v.iter().map(|t| t.time_msc).collect())
    }

    #[test]
    fn pages_without_gaps_or_duplicates() {
        let all = history(5000, 7);
        let expected: Vec<i64> = all.iter().map(|t| t.time_msc).collect();
        for count in [1, 1200, 1201, 3000, 5000, 9000] {
            match run(&all, count) {
                Ok(v) => assert_eq!(v.as_slice(), &expected[..count.min(5000)]),
                Err(e) => panic!("unexpected error: {e}"),
            }
        }
    }

    #[test]
    fn reports_a_second_denser_than_a_page() {
        assert_eq!(run(&history(3000, 0), 2000), Err(-2));
    }
}
