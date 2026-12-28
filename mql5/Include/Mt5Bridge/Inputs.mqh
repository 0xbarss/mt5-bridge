//+------------------------------------------------------------------+
//| Inputs.mqh                                                       |
//| MT5 Bridge — shared EA and Service settings.                     |
//|                                                                  |
//| Experts expose these as inputs. Services have no input UI, so    |
//| they load non-secret settings from mt5_bridge_service.ini; the   |
//| pipe secret is handed over from the EA on a protected pipe.      |
//+------------------------------------------------------------------+

#ifdef MT5BRIDGE_SERVICE
#define MT5_INPUT
#else
#define MT5_INPUT input
#endif

MT5_INPUT int    InpMagicNumber          = 20240101;    // Magic number for bridge orders
MT5_INPUT string InpPipeName             = "mt5bridge"; // Custom Named Pipe Name
MT5_INPUT string InpPipeSecret           = "";          // Shared secret for client authentication (required by default)
MT5_INPUT bool   InpRequireSecret        = true;        // Require non-empty InpPipeSecret on initialization (set false to opt out)
MT5_INPUT bool   InpEnforceMagicNumber   = true;        // Reject close/modify/send for magic not matching InpMagicNumber
MT5_INPUT string InpPipeSDDL             = "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)"; // SDDL security descriptor restricting access to owner, local system & admins
MT5_INPUT bool   InpConvertToUTC         = true;        // Convert history timestamps to UTC (set false for raw broker time)
MT5_INPUT ENUM_SERVER_TIME_CONVENTION InpServerTimeConvention = SERVER_TIME_NEW_YORK_DST; // Broker server clock convention when converting to UTC
MT5_INPUT int    InpServerUtcOffsetHours = 2;           // Fixed server UTC offset (-14..14), used with SERVER_TIME_FIXED
MT5_INPUT int    InpTimerIntervalMs      = 1;           // Timer polling interval in milliseconds (default 1ms on tuned VPS)
MT5_INPUT int    InpMaxRequestsPerTimer  = 64;          // Max pipe requests serviced per timer tick (prevents UI starvation)
MT5_INPUT uint   InpMaxTimerBudgetUs     = 5000;        // Max execution budget per timer tick in microseconds (5000us = 5ms)
MT5_INPUT bool   InpAutoSelectSymbols    = true;        // Automatically select queried/traded symbols into Market Watch
MT5_INPUT long   InpConfigGeneration     = 0;           // Monotonic config version; a higher value takes over an older running instance
MT5_INPUT int    InpTakeoverTimeoutMs    = 5000;        // Max wait for the existing instance to release the pipe (ms)
MT5_INPUT bool   InpCloseStaleCharts     = false;       // Close every other chart after taking over (headless: one chart only)
MT5_INPUT bool   InpEnableKillSwitch     = false;       // Emergency kill switch: immediately block all outgoing orders
MT5_INPUT bool   InpKillSwitchAutoTrip   = false;       // Auto-trip kill switch on risk breach (daily loss / drawdown)
MT5_INPUT double InpKillSwitchMaxDailyLoss = 0.0;       // Max daily loss (deposit currency) before auto-trip (0 = disabled)
MT5_INPUT double InpKillSwitchMaxDrawdownFraction = 0.0; // Max drawdown fraction of day-start equity before auto-trip (0..1; 0.05 = 5%%, 0 = disabled)
MT5_INPUT bool   InpRequireStopLoss      = true;        // Reject orders without a stop loss (set false to opt out)
MT5_INPUT bool   InpRequireLiveAck       = true;        // Require explicit acknowledgement when running on a live (real) account
MT5_INPUT bool   InpLiveAckAcknowledged  = false;       // Set true to acknowledge live account trading
MT5_INPUT double InpMaxVolumePerOrder    = 10.0;        // Max volume allowed for a single order (0 = unlimited)
MT5_INPUT uint   InpMaxDeviation         = 100;         // Max allowed slippage deviation in points (0 = unlimited)
MT5_INPUT bool   InpLatencyTrace         = false;       // Enable QPC latency trace ring (flushed on deinit)
MT5_INPUT bool   InpUseTimeBeginPeriod   = false;       // Request 1ms Windows timer resolution via timeBeginPeriod(1)
MT5_INPUT uint   InpHotPollUs            = 0;           // Optional hot-poll window (us) after serving a request (0 = disabled)
MT5_INPUT bool   InpServicePipeInEvents  = true;        // Service pipe requests from OnTick, OnBookEvent, and OnTradeTransaction
MT5_INPUT uint   InpWriteStallUs         = 1000000;     // Max stalled write duration (us) before resetting a dead reader (1000000 = 1s)

#undef MT5_INPUT
