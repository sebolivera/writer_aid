package dev.writeraid.app

import android.app.Activity
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.security.keystore.KeyPermanentlyInvalidatedException
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.concurrent.atomic.AtomicBoolean
import javax.crypto.Cipher

@InvokeArg
class WrapArgs {
  var secret: String = ""
}

@InvokeArg
class UnwrapArgs {
  var wrapped: String = ""
}

/**
 * Fingerprint unlock for Rust (`shell/keystore.rs`), never for the WebView: no capability grants
 * these commands. `wrap` and `unwrap` show BiometricPrompt bound to [UnlockKey] through a
 * CryptoObject, so the key works only for that one authenticated operation.
 *
 * Rejections carry a code only: `cancelled`, `unavailable` or `invalidated`. Nothing here logs.
 */
@TauriPlugin
class KeystorePlugin(private val activity: Activity) : Plugin(activity) {
  /** `{available}`: a strong biometric is enrolled. */
  @Command
  fun status(invoke: Invoke) {
    invoke.resolve(JSObject().put("available", UnlockKey.available(activity)))
  }

  /** `{secret}` (hex) in, `{wrapped}` (hex: IV then ciphertext) out, after a fingerprint. */
  @Command
  fun wrap(invoke: Invoke) {
    val secret = Hex.decode(invoke.parseArgs(WrapArgs::class.java).secret)
    val cipher = try {
      UnlockKey.encryptor(activity)
    } catch (_: Exception) {
      secret.fill(0)
      return invoke.reject("no key", "unavailable")
    }
    ask(invoke, cipher, "Turn on fingerprint unlock") { ready ->
      val body = ready.doFinal(secret)
      secret.fill(0)
      JSObject().put("wrapped", Hex.encode(ready.iv + body))
    }
  }

  /** `{wrapped}` in, `{secret}` (hex) out, after a fingerprint. */
  @Command
  fun unwrap(invoke: Invoke) {
    val wrapped = Hex.decode(invoke.parseArgs(UnwrapArgs::class.java).wrapped)
    if (wrapped.size <= UnlockKey.IV_LEN) {
      return invoke.reject("short", "unavailable")
    }
    val cipher = try {
      UnlockKey.decryptor(wrapped.copyOfRange(0, UnlockKey.IV_LEN))
    } catch (_: KeyPermanentlyInvalidatedException) {
      UnlockKey.delete()
      return invoke.reject("invalidated", "invalidated")
    } catch (_: Exception) {
      return invoke.reject("no key", "unavailable")
    }
    ask(invoke, cipher, "Unlock Writer Aid") { ready ->
      val secret = ready.doFinal(wrapped, UnlockKey.IV_LEN, wrapped.size - UnlockKey.IV_LEN)
      val answer = JSObject().put("secret", Hex.encode(secret))
      secret.fill(0)
      answer
    }
  }

  /** Deletes the key (fingerprint unlock turned off, or its slot retired). */
  @Command
  fun forget(invoke: Invoke) {
    UnlockKey.delete()
    invoke.resolve()
  }

  /** Shows the prompt; `finish` runs with the unlocked cipher. Answers `invoke` exactly once. */
  private fun ask(invoke: Invoke, cipher: Cipher, title: String, finish: (Cipher) -> JSObject) {
    val answered = AtomicBoolean(false)
    val reject = { code: String -> if (answered.compareAndSet(false, true)) invoke.reject(code, code) }
    val executor = activity.mainExecutor
    val prompt = BiometricPrompt.Builder(activity)
      .setTitle(title)
      .setNegativeButton("Use passphrase", executor) { _, _ -> reject("cancelled") }
      .apply {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
          setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
        }
      }
      .build()
    val callback = object : BiometricPrompt.AuthenticationCallback() {
      override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
        val ready = result.cryptoObject?.cipher ?: return reject("unavailable")
        val answer = try {
          finish(ready)
        } catch (_: Exception) {
          return reject("unavailable")
        }
        if (answered.compareAndSet(false, true)) invoke.resolve(answer)
      }

      override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
        val closed = errorCode == BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED ||
          errorCode == BiometricPrompt.BIOMETRIC_ERROR_CANCELED
        reject(if (closed) "cancelled" else "unavailable")
      }
    }
    try {
      prompt.authenticate(BiometricPrompt.CryptoObject(cipher), CancellationSignal(), executor, callback)
    } catch (_: Exception) {
      reject("unavailable")
    }
  }
}
