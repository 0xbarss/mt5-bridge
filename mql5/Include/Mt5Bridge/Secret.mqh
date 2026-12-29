//+------------------------------------------------------------------+
//| Secret.mqh                                                       |
//| MT5 Bridge — pipe secret validation and legacy handoff cleanup.  |
//+------------------------------------------------------------------+
// The pipe secret is configured in the EA inputs and handed to the
// optional service over a protected named pipe. Legacy builds passed it
// through terminal global variable names; startup removes those variables.
#define SECRET_MIN_RECOMMENDED_CHARS 32
#define LEGACY_SECRET_GLOBAL_PREFIX "MT5_BRIDGE_PIPE_SECRET_"
#define SECRET_HANDOFF_MAX_BYTES 4096
#define SECRET_HANDOFF_GENERIC_READ 0x80000000
#define SECRET_HANDOFF_OPEN_EXISTING 3

bool SecretIsEmpty(const string secret) {
    return StringLen(secret) == 0;
}

bool SecretIsWeak(const string secret) {
    int len = StringLen(secret);
    return len > 0 && len < SECRET_MIN_RECOMMENDED_CHARS;
}

// Return a warning suitable for logs. Never include the secret value.
string SecretStrengthWarning(const string secret) {
    int len = StringLen(secret);
    if (len == 0) {
        return "InpPipeSecret is empty; authentication is disabled when InpRequireSecret=false";
    }
    if (len < SECRET_MIN_RECOMMENDED_CHARS) {
        return "InpPipeSecret is shorter than 32 characters; use at least 256 bits of entropy";
    }
    return "";
}

void SecretLogStrengthWarning(const string component, const string secret) {
    string warning = SecretStrengthWarning(secret);
    if (StringLen(warning) > 0) {
        Print(component, ": WARNING — ", warning);
    }
}


// Protected owner-only named pipe used by the EA to hand the secret to the service.
string SecretHandoffPipeName(const string pipe_name) {
    return "\\\\.\\pipe\\" + pipe_name + "_secret";
}

bool SecretIsLegacyGlobalName(const string name) {
    return StringFind(name, LEGACY_SECRET_GLOBAL_PREFIX, 0) == 0;
}

// Remove terminal-global variables left by older secret handoff builds.
int CleanupLegacySecretGlobals() {
    int removed = 0;
    for (int i = GlobalVariablesTotal() - 1; i >= 0; i--) {
        string name = GlobalVariableName(i);
        if (SecretIsLegacyGlobalName(name)) {
            if (GlobalVariableDel(name)) {
                removed++;
            }
        }
    }
    return removed;
}

void CleanupLegacySecretGlobalsWithLog(const string component) {
    int removed = CleanupLegacySecretGlobals();
    if (removed > 0) {
        Print(component, ": removed ", removed, " legacy pipe-secret global variable(s)");
    }
}
