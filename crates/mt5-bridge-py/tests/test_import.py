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


def test_platform_classifiers_match_published_wheels():
    import tomllib
    from pathlib import Path

    pyproject = Path(__file__).resolve().parents[1] / "pyproject.toml"
    classifiers = tomllib.loads(pyproject.read_text(encoding="utf-8"))["project"]["classifiers"]

    assert "Operating System :: Microsoft :: Windows" in classifiers
    assert "Operating System :: POSIX :: Linux" not in classifiers


def test_documentation_url_points_to_python_api_reference():
    import tomllib
    from pathlib import Path

    pyproject = Path(__file__).resolve().parents[1] / "pyproject.toml"
    urls = tomllib.loads(pyproject.read_text(encoding="utf-8"))["project"]["urls"]

    assert (
        urls["Documentation"]
        == "https://github.com/0xbarss/mt5-bridge/blob/main/docs/python-api.md"
    )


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
        "PyTerminalInfo",
        "PySymbolInfo",
        "PyTick",
        "PyBar",
        "PyEvent",
        "PyEventStream",
        "PyBridgeStats",
        "PyTradeResult",
        "PyPosition",
        "PyWorkingOrder",
        "PyHistoryOrder",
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
        "OrderManager",
        "SafetyPolicy",
        "UnknownBlockScope",
        "LifecycleState",
        "SessionConfig",
        "SessionStateStream",
        "AsyncSessionStateStream",
        "DisconnectSubscription",
        "AsyncDisconnectSubscription",
        "ConflatedTickSubscription",
        "BookDeal",
        "BookLevel",
        "BookSnapshot",
        "BookStream",
        "BookPosition",
        "PositionBook",
        "ReconnectingClient",
        "OrderState",
        "TrackedOrder",
        "ReconciliationReport",
        "wire_id",
        "parse_wire_id",
        "comment_matches_client_order_id",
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


def test_wire_id_helpers():
    cid = "strat-alpha-001"
    token = mb.wire_id(cid)
    assert len(token) == 13
    comment = f"cid:{token}"
    assert mb.parse_wire_id(comment) == token
    assert mb.comment_matches_client_order_id(comment, cid)
    assert not mb.comment_matches_client_order_id("manual trade", cid)
    assert mb.parse_wire_id("cid:not-valid") is None


def test_order_manager_and_safety_policy():
    policy = mb.SafetyPolicy(
        min_absent_observations=5,
        min_absent_secs=60,
        require_deal_history=True,
        unknown_block_scope=mb.UnknownBlockScope.Symbol,
        require_stop_loss=False,
    )
    assert policy.min_absent_observations == 5
    assert policy.unknown_block_scope == mb.UnknownBlockScope.Symbol
    assert not policy.require_stop_loss

    om = mb.OrderManager(42, policy)
    assert om.strategy_magic == 42
    assert om.lifecycle() == mb.LifecycleState.Starting
    om.set_lifecycle(mb.LifecycleState.Ready)
    assert om.lifecycle() == mb.LifecycleState.Ready

    cid1 = mb.OrderManager.generate_client_order_id()
    cid2 = mb.OrderManager.generate_client_order_id()
    assert cid1 != cid2
    assert om.get_order(cid1) is None
    assert om.export_orders() == []
    assert om.prune_settled_orders(3600) == 0

    try:
        mb.OrderManager(0)
        raise AssertionError("expected Mt5Error for zero magic")
    except mb.Mt5Error:
        pass


def test_type_stubs_cover_exports():
    import ast
    from pathlib import Path

    pkg_dir = Path(getattr(mb, "__file__", "")).parent if getattr(mb, "__file__", None) else None
    if not pkg_dir or not (pkg_dir / "__init__.pyi").exists():
        pkg_dir = Path(__file__).resolve().parents[1] / "python" / "mt5_bridge_py"

    assert (pkg_dir / "py.typed").is_file(), "missing py.typed marker"

    def declared_names(pyi_path: Path) -> set[str]:
        tree = ast.parse(pyi_path.read_text(encoding="utf-8"))
        names: set[str] = set()
        for node in tree.body:
            if isinstance(node, (ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)):
                names.add(node.name)
            elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
                names.add(node.target.id)
            elif isinstance(node, ast.ImportFrom):
                for alias in node.names:
                    names.add(alias.asname or alias.name)
        return names

    init_names = declared_names(pkg_dir / "__init__.pyi")
    const_names = declared_names(pkg_dir / "constants.pyi")
    testing_names = declared_names(pkg_dir / "testing.pyi")

    assert "connect_fake" in testing_names
    assert "connect_fake_async" in testing_names
    assert "connect_fake_reconnecting" in testing_names

    missing_root = [
        name
        for name in dir(mb)
        if not name.startswith("_") and name not in init_names
    ]
    assert not missing_root, f"missing from __init__.pyi: {missing_root}"

    missing_const = [
        name
        for name in dir(mb.constants)
        if not name.startswith("_") and name not in const_names
    ]
    assert not missing_const, f"missing from constants.pyi: {missing_const}"

