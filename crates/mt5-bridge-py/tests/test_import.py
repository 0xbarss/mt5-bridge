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
        "Mt5Error",
        "ExecutionUnknown",
        "RiskRejected",
        "PreflightRejected",
        "Transmission",
        "Rejected",
        "RetcodeClass",
        "classify_retcode",
        "mt5_retcode_description",
    ):
        assert hasattr(mb, name), f"missing export: {name}"


def test_terminal_config_defaults():
    cfg = mb.TerminalConfig("demo")
    assert cfg.id == "demo"
    assert cfg.pipe_name == "mt5bridge"


def test_error_hierarchy_and_defaults():
    assert issubclass(mb.Mt5Error, RuntimeError)
    for sub in (
        mb.ExecutionUnknown,
        mb.RiskRejected,
        mb.PreflightRejected,
        mb.Transmission,
        mb.Rejected,
    ):
        assert issubclass(sub, mb.Mt5Error)
        err = sub("boom")
        assert isinstance(err, mb.Mt5Error)
        assert isinstance(err, RuntimeError)
        assert err.retcode is None


def test_retcode_classification_and_description():
    assert mb.classify_retcode(10008) == mb.RetcodeClass.Accepted
    assert mb.classify_retcode(10009) == mb.RetcodeClass.Filled
    assert mb.classify_retcode(10010) == mb.RetcodeClass.PartiallyFilled
    assert mb.classify_retcode(10019) == mb.RetcodeClass.DefinitivelyNotExecuted
    assert mb.classify_retcode(10012) == mb.RetcodeClass.Ambiguous
    assert mb.classify_retcode(0) == mb.RetcodeClass.Ambiguous

    desc = mb.mt5_retcode_description(10019)
    assert "TRADE_RETCODE_NO_MONEY" in desc
    assert mb.mt5_retcode_description(99999) == "Unknown MT5 retcode"
