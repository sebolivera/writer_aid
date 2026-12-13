package dev.writeraid.app

import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.view.View
import android.webkit.WebSettings
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat

/**
 * Writer Aid's only activity: Tauri's WebView, edge to edge, hardened, behind the privacy shield.
 *
 * System back is left to Tauri's app plugin, which hands it to the UI (`onBackButtonPress`).
 * Shared text and the "New capture" shortcut go to [SharedText], in memory only.
 */
class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    if (savedInstanceState == null && SharedText.receive(intent)) {
      setIntent(Intent(Intent.ACTION_MAIN))
    }
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    SharedText.receive(intent)
  }

  override fun onWebViewCreate(webView: WebView) {
    harden(webView)
    val host = findViewById<View>(android.R.id.content)
    InsetBridge(webView, host).attach(ViewCompat.getRootWindowInsets(window.decorView))
  }

  override fun onResume() {
    PrivacyShield.apply(this)
    super.onResume()
  }

  override fun onPause() {
    PrivacyShield.apply(this)
    super.onPause()
  }

  /** Keeps the writing in the app: no autofill, content capture, Safe Browsing or share/search menu. */
  private fun harden(webView: WebView) {
    webView.importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
      webView.importantForContentCapture =
        View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS
    }
    webView.settings.safeBrowsingEnabled = false
    webView.settings.disabledActionModeMenuItems = WebSettings.MENU_ITEM_SHARE or
      WebSettings.MENU_ITEM_WEB_SEARCH or
      WebSettings.MENU_ITEM_PROCESS_TEXT
  }
}
