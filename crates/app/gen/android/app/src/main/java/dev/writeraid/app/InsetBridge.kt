package dev.writeraid.app

import android.view.View
import android.webkit.WebView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.ScriptHandler
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import kotlin.math.ceil

/**
 * Edge to edge and the on-screen keyboard.
 *
 * `host`, the view that holds the WebView, keeps its bottom padding equal to the keyboard's
 * height, so the page shrinks like a browser page with `interactive-widget=resizes-content` and
 * the keyboard covers none of it. The page learns how much the system bars cover through CSS
 * variables on `<html>`, in CSS pixels: `--wa-safe-top`, `--wa-safe-bottom`, `--wa-safe-left`,
 * `--wa-safe-right`, and `--wa-keyboard-inset` (the part of the page under the keyboard, so 0).
 * They are set on the current page and again at the start of every later page load.
 *
 * The listener sits on `host`, not on the WebView, and passes the insets on untouched: the
 * WebView's own inset handling (`env(safe-area-inset-*)`) keeps working.
 */
internal class InsetBridge(private val webView: WebView, private val host: View) {
  private var onLoad: ScriptHandler? = null
  private var sent = ""

  /** Starts following the window insets, beginning with `initial` when the window has them. */
  fun attach(initial: WindowInsetsCompat?) {
    initial?.let(::update)
    ViewCompat.setOnApplyWindowInsetsListener(host) { _, insets ->
      update(insets)
      insets
    }
    ViewCompat.requestApplyInsets(host)
  }

  private fun update(insets: WindowInsetsCompat) {
    val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
    val bars = insets.getInsets(
      WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
    )
    if (host.paddingBottom != keyboard) {
      host.setPadding(host.paddingLeft, host.paddingTop, host.paddingRight, keyboard)
    }
    send(
      listOf(
        "--wa-keyboard-inset" to 0,
        "--wa-safe-top" to bars.top,
        "--wa-safe-bottom" to if (keyboard > 0) 0 else bars.bottom,
        "--wa-safe-left" to bars.left,
        "--wa-safe-right" to bars.right,
      ),
    )
  }

  /** Sets the variables on the page now and registers them for the next page loads. */
  private fun send(pixels: List<Pair<String, Int>>) {
    val density = webView.resources.displayMetrics.density
    val values = pixels.joinToString(",", "{", "}") { (name, px) ->
      "\"$name\":\"${ceil(px / density).toInt()}px\""
    }
    if (values == sent) {
      return
    }
    sent = values
    val script = "(function(v){function a(){var r=document.documentElement;if(!r)return false;" +
      "for(var k in v)r.style.setProperty(k,v[k]);return true}" +
      "if(!a())document.addEventListener('readystatechange',a,{once:true})})($values)"
    webView.evaluateJavascript(script, null)
    if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
      onLoad?.remove()
      onLoad = WebViewCompat.addDocumentStartJavaScript(webView, script, setOf("*"))
    }
  }
}
