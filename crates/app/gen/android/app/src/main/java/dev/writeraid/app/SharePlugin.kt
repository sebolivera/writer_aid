package dev.writeraid.app

import android.app.Activity
import android.content.Intent
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/**
 * Text other apps share with Writer Aid, and the "New capture" launcher shortcut.
 *
 * [MainActivity] hands every intent to [receive]; the text waits here, in memory only, until
 * Rust takes it (`shell/share.rs`, through the `share` plugin's `take`). Rust files it in the
 * Inbox or, while the vault is locked, holds it in its own memory until the unlock. Nothing is
 * written to disk and nothing is logged.
 */
internal object SharedText {
  /** The action of the launcher shortcut (`res/xml/shortcuts.xml`). */
  const val NEW_CAPTURE = "dev.writeraid.app.NEW_CAPTURE"
  /** Longest text kept, in UTF-16 units; the rest is cut. */
  private const val MAX_LEN = 100_000
  /** Most texts kept until Rust takes them (as many as Rust holds); older ones give way. */
  private const val MAX_COUNT = 50

  private val texts = mutableListOf<String>()
  private var openCapture = false
  private var dropped = 0

  /** Keeps what `intent` carries; true if it was a share or the shortcut. */
  @Synchronized
  fun receive(intent: Intent?): Boolean {
    if (intent == null || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) {
      return false
    }
    when (intent.action) {
      Intent.ACTION_SEND -> compose(intent)?.let { keep(it) }
      NEW_CAPTURE -> openCapture = true
      else -> return false
    }
    return true
  }

  /** Everything waiting, emptied: the texts, the shortcut, and how many texts gave way. */
  @Synchronized
  fun take(): Triple<List<String>, Boolean, Int> {
    val taken = Triple(texts.toList(), openCapture, dropped)
    texts.clear()
    openCapture = false
    dropped = 0
    return taken
  }

  private fun keep(text: String) {
    if (texts.size >= MAX_COUNT) {
      texts.removeAt(0)
      dropped += 1
    }
    texts.add(text)
  }

  /** The subject (a page title, say) on its own line above the text, unless the text has it. */
  private fun compose(intent: Intent): String? {
    if (intent.type?.startsWith("text/") != true) {
      return null
    }
    val text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()?.trim().orEmpty()
    val subject = intent.getStringExtra(Intent.EXTRA_SUBJECT)?.trim().orEmpty()
    val whole = when {
      subject.isEmpty() || text.contains(subject) -> text
      text.isEmpty() -> subject
      else -> "$subject\n\n$text"
    }
    return whole.take(MAX_LEN).ifEmpty { null }
  }
}

/** `take` for Rust only (no capability grants it to the WebView): `{texts, open_capture, dropped}`. */
@TauriPlugin
class SharePlugin(activity: Activity) : Plugin(activity) {
  /** Hands over and forgets what other apps shared. */
  @Command
  fun take(invoke: Invoke) {
    val (texts, openCapture, dropped) = SharedText.take()
    val list = JSArray()
    texts.forEach { list.put(it) }
    invoke.resolve(JSObject().put("texts", list).put("open_capture", openCapture).put("dropped", dropped))
  }
}
