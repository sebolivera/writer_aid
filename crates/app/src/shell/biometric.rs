//! The `biometric.*` calls: the session's slot file meets the Keystore plugin (ADR 0023).

use serde_json::Value;
use tauri::AppHandle;
use wa_api::{
    ApiError, BiometricOutcome, Biometrics, Call as _, DisableBiometrics, EnableBiometrics,
    GetBiometrics, Request, UnlockBiometrics,
};

use super::keystore;
use crate::biometric;
use crate::session::{SessionManager, reply, secret};

/// Whether `name` is one of the calls answered here.
pub(super) fn handles(name: &str) -> bool {
    [
        GetBiometrics::NAME,
        EnableBiometrics::NAME,
        DisableBiometrics::NAME,
        UnlockBiometrics::NAME,
    ]
    .contains(&name)
}

/// Answers one `biometric.*` call; the passphrase of `biometric.enable` is wiped first.
pub(super) fn answer(
    app: &AppHandle,
    manager: &SessionManager,
    request: Request,
) -> Result<Value, ApiError> {
    match request.name.as_str() {
        EnableBiometrics::NAME => secret(request, |call: EnableBiometrics| {
            biometric::enable(manager, call, |key| keystore::wrap(app, key))
        }),
        GetBiometrics::NAME => reply(&request, |GetBiometrics| {
            let available = keystore::available(app);
            Ok(Biometrics {
                available,
                enabled: available && biometric::enabled(&manager.paths),
            })
        }),
        DisableBiometrics::NAME => reply(&request, |DisableBiometrics| {
            biometric::remove(&manager.paths)?;
            keystore::forget(app);
            Ok(())
        }),
        _ => reply(&request, |UnlockBiometrics| {
            let outcome = biometric::unlock(manager, |wrapped| keystore::unwrap(app, wrapped))?;
            if outcome == BiometricOutcome::Retired {
                keystore::forget(app);
            }
            Ok(outcome)
        }),
    }
}
