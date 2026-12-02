package dev.writeraid.app

import android.app.Activity
import android.view.WindowManager
import java.io.File
import org.json.JSONObject

/**
 * The privacy shield: `FLAG_SECURE` keeps the app out of screenshots, screen recordings, the
 * recent-apps preview and on-screen assistants.
 *
 * It follows `privacy_shield` in the settings file the Rust side writes. Without that file it is
 * on in release builds and off in debug builds; an unreadable file turns it on. The setting is
 * read each time the app comes to the foreground or leaves it, so a change made in Settings
 * applies the next time the app returns to the foreground.
 */
internal object PrivacyShield {
  private const val KEY = "privacy_shield"

  /** Sets or clears `FLAG_SECURE` on the activity's window, as the settings say. */
  fun apply(activity: Activity) {
    if (wanted(activity)) {
      activity.window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
    } else {
      activity.window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
    }
  }

  /** The saved setting, or this build's default when nothing is saved yet. */
  private fun wanted(activity: Activity): Boolean {
    val file = settingsFile(activity)
    if (!file.isFile) {
      return !BuildConfig.DEBUG
    }
    return runCatching { JSONObject(file.readText()).optBoolean(KEY, true) }.getOrDefault(true)
  }

  /**
   * The settings file below the app's data folder, as `Paths::settings` in Rust has it; a
   * Rust test (`paths.rs`) fails when the two differ.
   */
  private val SETTINGS = listOf("v2", "local", "settings.json")

  /**
   * `<data dir>/[dev/]v2/local/settings.json`: Tauri's `app_data_dir()` is the app's data
   * folder (`/data/user/0/dev.writeraid.app`), and debug builds keep everything under `dev/`.
   */
  private fun settingsFile(activity: Activity): File {
    val root = if (BuildConfig.DEBUG) File(activity.dataDir, "dev") else activity.dataDir
    return SETTINGS.fold(root) { folder, part -> File(folder, part) }
  }
}
