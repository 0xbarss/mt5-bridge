use crate::error::{Mt5Error, Result};
use crate::types::*;
use chrono::{Datelike, TimeZone, Utc};
use std::ffi::CString;
use std::thread;
use std::time::Duration;
use tracing::warn;

use super::client::Mt5Client;

fn range_overlaps_weekday(start: i64, end: i64) -> bool {
    let start = match Utc.timestamp_opt(start, 0).single() {
        Some(value) => value,
        None => return false,
    };
    let end = match Utc.timestamp_opt(end, 0).single() {
        Some(value) => value,
        None => return false,
    };
    let mut day = start.date_naive();
    let last_day = end.date_naive();
    while day <= last_day {
        if !matches!(day.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
            return true;
        }
        day = match day.succ_opt() {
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
        self.direct
            .fetch_rates_raw(symbol, tf_const, from, to, estimated_bars)
            .map_err(|status| Mt5Error::CopyRatesFailed {
                symbol: symbol.to_string(),
                status,
            })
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

        let count_i32 = i32::try_from(count).unwrap_or(i32::MAX);
        let tf_const = timeframe.to_mt5_const();
        self.direct
            .fetch_rates_from_raw(symbol, tf_const, date_from, count_i32)
            .map_err(|status| Mt5Error::CopyRatesFailed {
                symbol: symbol.to_string(),
                status,
            })
    }

    /// Fetch up to `count` historical rates (OHLCV plus `spread` and `real_volume`)
    /// starting at bar index `start_pos` (`0` = current bar, counting backwards),
    /// returned in chronological order.
    ///
    /// Matches the official MetaTrader 5 `copy_rates_from_pos` semantics.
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

        let count_i32 = i32::try_from(count).unwrap_or(i32::MAX);
        let tf_const = timeframe.to_mt5_const();
        self.direct
            .fetch_rates_from_pos_raw(symbol, tf_const, start_pos_i32, count_i32)
            .map_err(|status| Mt5Error::CopyRatesFailed {
                symbol: symbol.to_string(),
                status,
            })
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

        let count_i32 = i32::try_from(count).unwrap_or(i32::MAX);
        self.direct
            .fetch_ticks_from_raw(symbol, date_from, count_i32, flags.to_mt5_const())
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
                    if let Some(last_msc) = all_ticks.last().map(|t: &Tick| t.time_msc) {
                        all_ticks.extend(chunk.into_iter().filter(|t| t.time_msc > last_msc));
                    } else {
                        all_ticks.extend(chunk);
                    }
                }
                Err(-2) if end.saturating_sub(start) >= 2 => {
                    let mid = start + (end - start) / 2;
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
        Ok(all_ticks)
    }

    /// Robust, chunked historical data downloader with completeness and missing range tracking.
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

        const MT5_MAX_BARS_PER_FETCH: usize = 100_000;
        let chunk_size = chunk_bars.clamp(100, MT5_MAX_BARS_PER_FETCH);
        let chunk_duration = (chunk_size as i64).saturating_mul(tf_secs);

        let mut all_rates: Vec<Rate> = Vec::new();
        let mut missing_ranges: Vec<(i64, i64)> = Vec::new();
        let mut current_start = start;

        while current_start <= end {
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

            let current_end = current_start.saturating_add(chunk_duration).min(end);
            let max_bars = ((current_end - current_start) / tf_secs + 20) as usize;

            let mut attempts = 0;
            let max_attempts = 30; // up to 3 seconds wait
            let mut last_count = -1;
            let mut chunk_result: Vec<Rate> = Vec::new();
            let mut chunk_failed = false;

            while attempts < max_attempts {
                let fetched = self.direct.fetch_rates_raw(
                    symbol,
                    tf_const,
                    current_start,
                    current_end,
                    max_bars,
                );

                match fetched {
                    Ok(rates) if !rates.is_empty() => {
                        let filled = rates.len() as i32;
                        if filled > last_count {
                            last_count = filled;
                            chunk_result = rates;
                        } else {
                            // Rate count stabilized
                            break;
                        }
                    }
                    Ok(_) => {
                        last_count = 0;
                        chunk_result.clear();
                        if attempts >= 5 {
                            if range_overlaps_weekday(current_start, current_end) {
                                warn!(
                                    symbol = symbol,
                                    start = current_start,
                                    end = current_end,
                                    "CopyRates returned no bars during a weekday range; tracking as missing"
                                );
                                chunk_failed = true;
                            }
                            break;
                        }
                    }
                    Err(_) => {
                        // status < 0 (server still loading or error)
                        if attempts >= 10 {
                            warn!(
                                symbol = symbol,
                                start = current_start,
                                "CopyRates returned error multiple times; tracking as missing range"
                            );
                            chunk_failed = true;
                            break;
                        }
                    }
                }

                attempts += 1;
                thread::sleep(Duration::from_millis(100));
            }

            if chunk_failed {
                missing_ranges.push((current_start, current_end));
            }

            let filtered_chunk: Vec<Rate> = chunk_result
                .into_iter()
                .filter(|r| r.time >= current_start && r.time <= current_end)
                .collect();

            all_rates.extend(filtered_chunk);
            if current_end == i64::MAX {
                break;
            }
            current_start = current_end + 1;
        }

        // Sort and deduplicate by timestamp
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
    /// Requests historical bars in chunks (default 2,000 bars per chunk) with a retry loop
    /// to give MetaTrader 5 time to asynchronously fetch older history from the broker server.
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
    use chrono::{Datelike, TimeZone, Utc};

    #[test]
    fn empty_weekday_ranges_are_treated_as_missing() {
        let monday = Utc
            .with_ymd_and_hms(2026, 11, 2, 9, 0, 0)
            .single()
            .unwrap_or_else(|| panic!("valid timestamp"));
        let monday_later = monday + chrono::Duration::hours(2);

        assert!(range_overlaps_weekday(
            monday.timestamp(),
            monday_later.timestamp()
        ));
        assert_eq!(monday.weekday(), chrono::Weekday::Mon);
    }

    #[test]
    fn weekend_only_ranges_are_allowed_to_be_empty() {
        let saturday = Utc
            .with_ymd_and_hms(2026, 11, 7, 9, 0, 0)
            .single()
            .unwrap_or_else(|| panic!("valid timestamp"));
        let sunday = saturday + chrono::Duration::hours(36);

        assert!(!range_overlaps_weekday(
            saturday.timestamp(),
            sunday.timestamp()
        ));
    }
}
