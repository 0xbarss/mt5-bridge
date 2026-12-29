# Time & Timezones

`mt5-bridge` normalizes timestamps to UTC by default, but broker server time conventions vary — understanding the contract is essential for correct historical data and event correlation.

## Default: UTC Conversion

By default (`InpConvertToUTC = true` on the EA), the EA normalizes rates and tick timestamps to **UTC Unix timestamps** using the current broker server offset:

```
utc_timestamp = TimeTradeServer() - TimeGMT()
```

- `time` fields are UTC seconds.
- `time_msc` fields are UTC milliseconds.
- Applies to bars, ticks (batch queries, streams, and one-shot `symbol_tick()` snapshots), deals, and calendar events.

### `InpConvertToUTC` On vs Off

| | `InpConvertToUTC = true` (default) | `InpConvertToUTC = false` |
|---|---|---|
| **Timestamps** | UTC Unix seconds / milliseconds | Raw broker trade server time |
| **DST handling** | Automatic — consistent across DST shifts | None — offsets shift with broker DST |
| **Historical alignment** | Consistent across DST transitions | May shift by ±1 hour at DST boundaries |
| **Best for** | Backtesting, multi-broker portfolios, UTC-based systems | Matching broker UI exactly, raw server time needed |
| **Read via** | `terminal_info().convert_to_utc == true` | `terminal_info().convert_to_utc == false` |

## Daylight Saving Time (DST)

Forex brokers frequently shift offsets between **UTC+2 (winter)** and **UTC+3 (summer)**. If exact historical candle alignment across DST transitions is critical:

- Keep `InpConvertToUTC = true` for consistent UTC timestamps across DST changes.
- Set `InpConvertToUTC = false` to receive **raw broker trade server timestamps** (no UTC conversion).

## Reading the Active Convention

Use `client.terminal_info()` to determine how timestamps are interpreted:

| Field | Type | Meaning |
| :--- | :--- | :--- |
| `server_time_convention` | `str` | Active convention: `"fixed"`, `"new_york_dst"`, `"europe_dst"` |
| `server_utc_offset_seconds` | `int` | Active server-to-UTC offset in seconds (`0` when UTC conversion disabled) |
| `convert_to_utc` | `bool` | Whether history timestamps are converted to UTC (`InpConvertToUTC` on the EA) |

`client.ping()` returns **raw broker server time** (`TimeTradeServer()`), not UTC-converted.

## Calendar Timeframes (`MN1`, `W1`)

Monthly (`MN1`) and weekly (`W1`) bars have variable durations:

- `copy_rates_chunked_detailed` returns completeness metadata and missing range tracking to ensure data integrity during backtesting.
- `stream_bars` automatically expands lookback windows for calendar intervals (6 weeks for `W1`, 6 months for `MN1`) to guarantee completed candle delivery.

## Related Documents

- [Architecture](architecture.md) — IPC architecture overview
- [Configuration Reference](../reference/configuration.md) — `InpConvertToUTC` EA input
- [Protocol Specification](../reference/protocol.md) — wire timestamp formats
