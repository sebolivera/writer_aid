package dev.writeraid.app

import android.content.Context
import android.content.pm.PackageManager
import android.hardware.biometrics.BiometricManager
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.security.keystore.StrongBoxUnavailableException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The Android Keystore key behind fingerprint unlock (ADR 0023).
 *
 * An AES-256-GCM key that never leaves the Keystore (StrongBox when the phone has one). Every
 * use needs a fresh strong biometric, and enrolling a new fingerprint invalidates it for good.
 * It wraps the 32-byte device secret that Rust's `wa_vault::device_slot` makes; Rust keeps the
 * result in `v2/local/biometric.json`.
 */
internal object UnlockKey {
  private const val STORE = "AndroidKeyStore"
  private const val ALIAS = "writer-aid-unlock"
  private const val TRANSFORM = "AES/GCM/NoPadding"
  /** GCM IV length, put in front of the wrapped secret. */
  const val IV_LEN = 12

  /** Whether a strong biometric is enrolled and usable. */
  fun available(context: Context): Boolean {
    val manager = context.getSystemService(BiometricManager::class.java) ?: return false
    val answer = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      manager.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG)
    } else {
      @Suppress("DEPRECATION")
      manager.canAuthenticate()
    }
    return answer == BiometricManager.BIOMETRIC_SUCCESS
  }

  /** A new key (the old one is deleted) and a cipher ready to wrap, once a finger unlocks it. */
  fun encryptor(context: Context): Cipher {
    delete()
    val cipher = Cipher.getInstance(TRANSFORM)
    cipher.init(Cipher.ENCRYPT_MODE, generate(context))
    return cipher
  }

  /** A cipher ready to unwrap with the IV `iv`; throws `KeyPermanentlyInvalidatedException`. */
  fun decryptor(iv: ByteArray): Cipher {
    val key = keyStore().getKey(ALIAS, null) as? SecretKey
      ?: throw IllegalStateException("no unlock key")
    val cipher = Cipher.getInstance(TRANSFORM)
    cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, iv))
    return cipher
  }

  /** Deletes the key; nothing it wrapped can be unwrapped again. */
  fun delete() {
    runCatching { keyStore().deleteEntry(ALIAS) }
  }

  private fun keyStore(): KeyStore = KeyStore.getInstance(STORE).apply { load(null) }

  private fun generate(context: Context): SecretKey {
    val strongBox = context.packageManager.hasSystemFeature(PackageManager.FEATURE_STRONGBOX_KEYSTORE)
    if (strongBox) {
      try {
        return generate(true)
      } catch (_: StrongBoxUnavailableException) {
        // Falls back to the TEE below.
      }
    }
    return generate(false)
  }

  private fun generate(strongBox: Boolean): SecretKey {
    val spec = KeyGenParameterSpec.Builder(
      ALIAS,
      KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
    )
      .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
      .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
      .setKeySize(256)
      .setUserAuthenticationRequired(true)
      .setInvalidatedByBiometricEnrollment(true)
      .setIsStrongBoxBacked(strongBox)
      .apply {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
          setUserAuthenticationParameters(0, KeyProperties.AUTH_BIOMETRIC_STRONG)
        }
      }
      .build()
    val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, STORE)
    generator.init(spec)
    return generator.generateKey()
  }
}

/** Lowercase hex, as Rust's `biometric/hex.rs` writes it. */
internal object Hex {
  fun encode(bytes: ByteArray): String = bytes.joinToString("") { "%02x".format(it) }

  fun decode(text: String): ByteArray {
    require(text.length % 2 == 0) { "odd hex" }
    return ByteArray(text.length / 2) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() }
  }
}
