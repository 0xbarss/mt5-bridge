"""Import-level smoke tests that do not require a live MetaTrader terminal.

The full suites (`test_all_features.py`, `test_async_only.py`) connect to a
running MT5 terminal and are therefore run manually. These tests only verify
that the compiled extension loads and exposes its public surface, so CI can
catch packaging/ABI breakage on every push.
"""

import mt5_bridge_py as mb


def test_version_is_exposed():
    assert isinstance(mb.__version__, str)
    assert mb.__version__.count(".") >= 1


def test_public_types_are_exported():
    for name in (
        "Client",
        "AsyncClient",
        "Mt5Manager",
        "TerminalConfig",
        "TerminalHandle",
        "AsyncTerminalHandle",
        "TerminalStatus",
        "PyAccountInfo",
        "PySymbolInfo",
        "PyTick",
        "PyBar",
        "PyEvent",
        "PyEventStream",
        "PyBridgeStats",
        "PyTradeResult",
        "PyPosition",
        "PyWorkingOrder",
        "PyDeal",
        "PyCalendarEvent",
        "PyPingResult",
    ):
        assert hasattr(mb, name), f"missing export: {name}"


def test_terminal_config_defaults():
    cfg = mb.TerminalConfig("demo")
    assert cfg.id == "demo"
    assert cfg.pipe_name == "mt5bridge"
