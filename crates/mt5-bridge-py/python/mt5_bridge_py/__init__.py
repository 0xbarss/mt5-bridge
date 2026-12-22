"""Python bindings for mt5-bridge."""

import sys as _sys

from . import _mt5_bridge_py as _ext
from ._mt5_bridge_py import *  # noqa: F403
from ._mt5_bridge_py import __version__, constants

_sys.modules[f"{__name__}.constants"] = constants
if hasattr(_ext, "testing"):
    testing = _ext.testing
    _sys.modules[f"{__name__}.testing"] = testing

TimeframeArg = str | int | Timeframe
OrderTypeArg = str | int | OrderType
FillingModeArg = str | int | FillingMode
OrderTypeTimeArg = str | int | OrderTypeTime
TradeActionArg = str | int | TradeAction

from . import compat as compat
_sys.modules[f"{__name__}.compat"] = compat
