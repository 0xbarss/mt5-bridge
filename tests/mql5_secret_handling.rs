#![allow(clippy::disallowed_methods)]
//! Pipe-secret handoff, loading, and redaction contract checks.
//!
//! MetaEditor is not available in CI, so these tests parse the MQL5 and Rust
//! sources and enforce the secret-handoff invariants that runtime behavior
//! depends on. `mql5/Tests/test_secret_handling.mq5` holds deterministic secret
//! strength and legacy-variable tests for a local MetaEditor run.

use std::fs;

fn read(rel: &str) -> String {
    let manifest_dir = env!("CARGO_MANIFEST_DIR");
    fs::read_to_string(format!("{manifest_dir}/{rel}"))
        .unwrap_or_else(|e| panic!("cannot read {rel}: {e}"))
        .replace("\r\n", "\n")
}

#[test]
fn mql5_secret_helpers_validate_and_clean_legacy_variables() {
    let secret = read("mql5/Include/Mt5Bridge/Secret.mqh");

    assert!(secret.contains("#define SECRET_MIN_RECOMMENDED_CHARS 32"));
    assert!(secret.contains("#define LEGACY_SECRET_GLOBAL_PREFIX \"MT5_BRIDGE_PIPE_SECRET_\""));
    assert!(secret.contains("#define SECRET_HANDOFF_MAX_BYTES"));
    assert!(secret.contains("bool SecretIsEmpty("));
    assert!(secret.contains("bool SecretIsWeak("));
    assert!(secret.contains("string SecretStrengthWarning("));
    assert!(secret.contains("void SecretLogStrengthWarning("));
    assert!(secret.contains("bool SecretIsLegacyGlobalName("));
    assert!(secret.contains("int CleanupLegacySecretGlobals("));
    assert!(secret.contains("GlobalVariableDel(name)"));
    assert!(
        secret.contains("string SecretHandoffPipeName(const string pipe_name)"),
        "secret helpers must derive the protected handoff pipe name"
    );
    assert!(
        secret.contains(r#"return "\\\\.\\pipe\\" + pipe_name + "_secret";"#),
        "handoff pipe must live in the terminal pipe namespace with the _secret suffix"
    );
    assert!(
        secret.contains("Print(component, \": WARNING — \", warning)"),
        "warnings must print only the generated message"
    );
    assert!(
        !secret.contains("Print(secret"),
        "secret helper must never print the secret value"
    );
}

#[test]
fn ea_serves_secret_on_protected_pipe_without_global_variable_names() {
    let ea = read("mql5/Experts/mt5_bridge.mq5");

    assert!(
        ea.contains("#include \"../Include/Mt5Bridge/Secret.mqh\""),
        "EA must include the secret helpers"
    );
    assert!(
        ea.contains("#include \"../Include/Mt5Bridge/SecretHandoff.mqh\""),
        "EA must include the protected handoff server"
    );
    assert!(
        !ea.contains("GlobalVariableSet(\"MT5_BRIDGE_PIPE_SECRET_\""),
        "EA must not pass the pipe secret via a global variable name"
    );
    assert!(
        !ea.contains("GlobalVariableSet(\"MT5_BRIDGE_PIPE_SECRET_\" + InpPipeSecret"),
        "EA must not encode InpPipeSecret in global variables"
    );
    assert!(
        ea.contains("CleanupLegacySecretGlobalsWithLog("),
        "EA startup must remove legacy pipe-secret global variables"
    );
    assert!(
        ea.contains("SecretLogStrengthWarning("),
        "EA startup must warn on weak or empty secrets"
    );
    assert!(
        ea.contains(
            "StringLen(InpPipeSecret) > 0 && !SecretHandoffStartServer(InpPipeName, InpPipeSDDL)"
        ),
        "EA must only create the owner-protected handoff pipe when a secret exists"
    );
    assert!(
        ea.contains("SecretHandoffPollServer(InpPipeSecret)"),
        "EA timer must serve handoff requests while running"
    );
    assert!(
        !ea.contains("Print(InpPipeSecret") && !ea.contains("Print(\"MT5Bridge: secret"),
        "EA must never log the secret value"
    );
}

#[test]
fn service_fetches_secret_from_protected_pipe_and_cleans_legacy_variables() {
    let service = read("mql5/Services/mt5_bridge_service.mq5");

    assert!(
        service.contains("#include \"../Include/Mt5Bridge/Secret.mqh\""),
        "service must include the secret helpers"
    );
    assert!(
        service.contains("#include \"../Include/Mt5Bridge/SecretHandoff.mqh\""),
        "service must include the protected handoff client"
    );
    assert!(
        service.contains("if (key == \"InpPipeSecret\") {\n        err = key + \" is supplied by the bridge EA over the protected handoff pipe and must not be stored in \" + SERVICE_CONFIG_FILE;\n        return false;\n    }"),
        "service config must reject InpPipeSecret so it is not stored on disk"
    );
    assert!(
        !service.contains("InpPipeSecret = val;"),
        "service must not accept InpPipeSecret from the config file"
    );
    assert!(
        !service.contains("GlobalVariablesTotal("),
        "service must not scan terminal global variables for the secret"
    );
    assert!(
        !service.contains("GlobalVariableName("),
        "service must not extract a secret from global variable names"
    );
    assert!(
        !service.contains("GlobalVariableSet(\"MT5_BRIDGE_PIPE_SECRET_\""),
        "service must not create legacy secret global variables"
    );
    assert!(
        service.contains("SecretHandoffFetch(InpPipeName, fetched)"),
        "service must fetch the secret from the EA handoff pipe"
    );
    assert!(
        service.contains("InpPipeSecret = fetched;"),
        "service must keep the handed-over secret in memory"
    );
    assert!(
        service.contains("CleanupLegacySecretGlobalsWithLog("),
        "service startup must remove legacy pipe-secret global variables"
    );
    assert!(
        service.contains("SecretLogStrengthWarning("),
        "service startup must warn on weak or empty secrets"
    );
    assert!(
        service.contains("!InpRequireSecret || StringLen(InpPipeSecret) > 0"),
        "service must wait for the handoff before accepting clients when a secret is required"
    );
    assert!(
        !service.contains("Print(InpPipeSecret") && !service.contains("Print(fetched"),
        "service must never log the secret value"
    );
}

#[test]
fn secret_handoff_module_uses_owner_protected_pipe_and_never_writes_disk() {
    let handoff = read("mql5/Include/Mt5Bridge/SecretHandoff.mqh");
    let protocol = read("mql5/Include/Mt5Bridge/Protocol.mqh");
    let auth = read("mql5/Include/Mt5Bridge/Auth.mqh");

    assert!(
        protocol.contains("long  CreateFileW("),
        "handoff client needs the Win32 CreateFileW import"
    );
    assert!(
        handoff.contains("CreateNamedPipeW("),
        "EA must create the handoff pipe with CreateNamedPipeW"
    );
    assert!(
        handoff.contains("CreateFileW("),
        "service must open the handoff pipe with CreateFileW"
    );
    assert!(
        handoff.contains("ConvertStringSecurityDescriptorToSecurityDescriptorW("),
        "handoff pipe must apply the configured SDDL"
    );
    assert!(
        handoff.contains("PIPE_REJECT_REMOTE_CLIENTS"),
        "handoff pipe must reject remote clients"
    );
    assert!(
        handoff.contains("FILE_FLAG_FIRST_PIPE_INSTANCE"),
        "handoff pipe must not allow a second squatter instance"
    );
    assert!(
        handoff.contains("SafeUnpackStr(frame, off, (uint)ArraySize(frame), secret)"),
        "handoff client must decode the length-prefixed secret frame"
    );
    assert!(
        handoff.contains("CP_UTF8"),
        "handoff encoding must preserve the secret bytes as UTF-8"
    );
    assert!(
        !handoff.contains("FileOpen")
            && !handoff.contains("FileWrite")
            && !handoff.contains("GlobalVariable"),
        "handoff must not persist the secret to disk or terminal globals"
    );
    assert!(
        !handoff.contains("Print(secret") && !handoff.contains("Print(\"MT5Bridge: secret"),
        "handoff must never log the secret value"
    );
    assert!(
        handoff.contains("exceeds the protected handoff limit"),
        "oversized secrets must fail with a non-revealing diagnostic"
    );
    assert!(
        auth.contains("if (InpRequireSecret && StringLen(InpPipeSecret) == 0)"),
        "handshake must fail closed while the required secret is unavailable"
    );
    assert!(
        auth.contains("shared pipe secret is not available yet"),
        "unavailable-secret auth failure must be logged without the value"
    );
}

#[test]
fn rust_client_resolves_env_and_protected_secret_file() {
    let secret = read("src/client/secret.rs");
    let direct = read("src/client/client_impl/direct.rs");
    let manager = read("src/client/manager.rs");

    assert!(secret.contains("MT5_PIPE_SECRET"));
    assert!(secret.contains("MT5_PIPE_SECRET_FILE"));
    assert!(secret.contains("resolve_pipe_secret("));
    assert!(secret.contains("secret_warning("));
    assert!(secret.contains("MIN_PIPE_SECRET_CHARS"));
    assert!(
        direct.contains("resolve_pipe_secret("),
        "handshake must use the shared secret resolver"
    );
    assert!(
        !direct.contains("std::env::var(\"MT5_PIPE_SECRET\")"),
        "handshake must not bypass the shared resolver"
    );
    assert!(
        direct.contains("auth_token"),
        "handshake must send the resolved token"
    );
    assert!(
        manager.contains(".field(\"password\", &\"<redacted>\")"),
        "TerminalConfig Debug output must redact the stored pipe secret"
    );
}

#[test]
fn secret_handling_regression_script_covers_rotation_and_redaction() {
    let tests = read("mql5/Tests/test_secret_handling.mq5");

    for test_name in [
        "TestSecretStrength",
        "TestSecretWarningDoesNotEchoValue",
        "TestLegacyGlobalNamesAndRotation",
        "TestSecretHandoffPipeName",
        "TestSecretHandoffRoundTripAndRotation",
    ] {
        assert!(
            tests.contains(test_name),
            "MQL5 secret handling test script must cover {test_name}"
        );
    }
    assert!(
        tests.contains("01234567890123456789012345678901234567890123"),
        "test script must cover a 44-character secret"
    );
    assert!(
        tests.contains("SecretIsLegacyGlobalName("),
        "test script must cover legacy variable cleanup matching"
    );
    assert!(
        tests.contains("CleanupLegacySecretGlobals()"),
        "test script must exercise legacy variable cleanup"
    );
    assert!(
        tests.contains("HandoffRoundTrip("),
        "test script must exercise the protected handoff round trip"
    );
    assert!(
        tests.contains("SecretHandoffEncode(secret44, encoded) && ArraySize(encoded) == 4 + 44"),
        "test script must verify the full 44-character secret payload"
    );
    assert!(
        !tests.contains("Print(secret") && !tests.contains("Print(weak"),
        "test script must not echo secret values"
    );
}

#[test]
fn documentation_describes_protected_secret_storage_and_rotation() {
    let config = read("docs/reference/configuration.md");
    let install = read("docs/getting-started/install-ea.md");
    let lifecycle = read("docs/concepts/secret-lifecycle.md");
    let security = read("docs/concepts/security-model.md");
    let migration = read("docs/migration/upgrading.md");

    for (name, doc) in [
        ("configuration.md", &config),
        ("install-ea.md", &install),
        ("secret-lifecycle.md", &lifecycle),
        ("upgrading.md", &migration),
    ] {
        assert!(
            !doc.contains("GlobalVariableSet(\"MT5_BRIDGE_PIPE_SECRET_"),
            "{name} must not instruct operators to pass the secret via a global variable"
        );
        assert!(
            !doc.to_lowercase().contains("never touches disk"),
            "{name} must describe on-disk secret storage accurately"
        );
        assert!(
            !doc.contains("InpPipeSecret=<"),
            "{name} must not instruct operators to store the secret in a service INI file"
        );
    }

    assert!(config.contains("MT5_PIPE_SECRET_FILE"));
    assert!(config.contains("icacls"));
    assert!(config.contains("chmod 600"));
    assert!(config.contains("_secret"));
    assert!(config.contains("No service config file is required for initialization"));
    assert!(install.contains("mt5_bridge_service.ini"));
    assert!(install.contains("No service config file is needed for initialization"));
    assert!(install.contains("_secret"));
    assert!(lifecycle.contains("63"));
    assert!(lifecycle.contains("gvariables.dat"));
    assert!(lifecycle.contains("Rotate"));
    assert!(lifecycle.contains("_secret"));
    assert!(lifecycle.contains("Loading sources and precedence"));
    assert!(security.contains("handoff pipe"));
    assert!(migration.contains("gvariables.dat"));
    assert!(migration.contains("_secret"));
}
