"""Scenario registry for the official vs bridge benchmark harness."""

from __future__ import annotations

from .s01_cold_start import S1ColdStart
from .s02_account_info_loop import S2AccountInfoLoop
from .s03_quote_fetch_loop import S3QuoteFetchLoop
from .s04_symbol_spec import S4SymbolSpec
from .s05_positions import S5Positions
from .s06_history_bars import S6HistoryBars
from .s07_history_range import S7HistoryRange
from .s08_tick_history import S8TickHistory
from .s09_thread_scaling import S9ThreadScaling
from .s10_order_roundtrip import S10OrderRoundtrip
from .s11_preflight import S11Preflight

SCENARIOS = {
    "s01": S1ColdStart,
    "s02": S2AccountInfoLoop,
    "s03": S3QuoteFetchLoop,
    "s04": S4SymbolSpec,
    "s05": S5Positions,
    "s06": S6HistoryBars,
    "s07": S7HistoryRange,
    "s08": S8TickHistory,
    "s09": S9ThreadScaling,
    "s10": S10OrderRoundtrip,
    "s11": S11Preflight,
}

__all__ = [
    "SCENARIOS",
    "S1ColdStart",
    "S2AccountInfoLoop",
    "S3QuoteFetchLoop",
    "S4SymbolSpec",
    "S5Positions",
    "S6HistoryBars",
    "S7HistoryRange",
    "S8TickHistory",
    "S9ThreadScaling",
    "S10OrderRoundtrip",
    "S11Preflight",
]
