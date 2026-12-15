// Na podstawie AQQ-RS (packaging/android/MainActivity.kt), MIT.
package pl.hejka.im

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.util.Log
import android.view.View
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

/**
 * Aktywność Hejka IM: odstęp od pasków systemu i klawiatury ekranowej, systemowe Wstecz (najpierw okno –
 * `window.__hejkaBack` w `main.js` zamyka menu, okno dialogowe albo widok), usługa połączenia w tle na
 * polecenie rdzenia ([ConnectionPlugin]) i pytanie o wyjątek od oszczędzania baterii.
 */
class MainActivity : TauriActivity() {
  companion object {
    private const val TAG = "HejkaIM"

    /** Stan żądany przez rdzeń: któreś konto łączy się, jest połączone albo czeka na ponowienie. */
    @Volatile var connectionWanted = false
      private set

    fun setConnectionWanted(activity: Activity, wanted: Boolean, text: String?) {
      if (wanted != connectionWanted) Log.i(TAG, "połączenie w tle: $wanted")
      connectionWanted = wanted
      if (!text.isNullOrBlank()) ConnectionService.setStatus(activity, text)
      activity.runOnUiThread { (activity as? MainActivity)?.syncService() }
    }

    /**
     * „Wstecz z podglądem” (Android 13+, `enableOnBackInvokedCallback`): obsługa Wstecz programu włączona tylko,
     * gdy okno ma co zamknąć (widok, arkusz, menu, okno pytania – zgłasza `main.js`). Wyłączona – system sam
     * schodzi do pulpitu i pokazuje podgląd tego gestu.
     */
    fun setBackEnabled(activity: Activity, enabled: Boolean) {
      activity.runOnUiThread { (activity as? MainActivity)?.backCallback?.isEnabled = enabled }
    }
  }

  private var webViewRef: WebView? = null
  private var backCallback: OnBackPressedCallback? = null

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webViewRef = webView
  }

  /**
   * Doprowadza usługę do stanu żądanego przez rdzeń. Android 12+ nie pozwala uruchomić usługi
   * pierwszoplanowej z tła (chyba że program ma wyjątek od oszczędzania baterii) – wtedy próba
   * w [onStop] (system jeszcze przez chwilę pozwala) i ponownie w [onResume].
   */
  fun syncService() {
    val want = connectionWanted
    if (want && (ConnectionService.running || ConnectionService.starting)) return
    try {
      if (want) {
        ConnectionService.start(this)
        askBatteryOnce()
      } else {
        ConnectionService.stop(this)
      }
    } catch (e: Exception) {
      Log.w(TAG, "usługa połączenia nie wystartowała: $e")
    }
  }

  override fun onResume() {
    super.onResume()
    syncService()
  }

  override fun onStop() {
    syncService()
    super.onStop()
  }

  fun isIgnoringBatteryOptimizations(): Boolean {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M) return true
    val pm = getSystemService(Context.POWER_SERVICE) as PowerManager
    return pm.isIgnoringBatteryOptimizations(packageName)
  }

  /**
   * Bez wyjątku od oszczędzania baterii (Doze) system po kilkunastu minutach bez ekranu odcina programowi
   * sieć mimo usługi pierwszoplanowej.
   */
  @SuppressLint("BatteryLife")
  fun requestIgnoreBatteryOptimizations() {
    if (isIgnoringBatteryOptimizations()) return
    try {
      startActivity(
        Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))
      )
    } catch (e: Exception) {
      // Część nakładek producentów nie ma tego okna – lista programów w ustawieniach baterii.
      try {
        startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
      } catch (_: Exception) {
      }
    }
  }

  /** Pytanie o baterię raz, przy pierwszym połączeniu – potem tylko z Ustawień. */
  private fun askBatteryOnce() {
    val prefs = getSharedPreferences("hejka_android", Context.MODE_PRIVATE)
    if (prefs.getBoolean("battery_asked", false) || isIgnoringBatteryOptimizations()) return
    prefs.edit().putBoolean("battery_asked", true).apply()
    requestIgnoreBatteryOptimizations()
  }

  override fun onDestroy() {
    // Aktywność zamknięta na dobre (np. usunięta z ostatnich) – rdzeń kończy się razem z nią.
    if (isFinishing) ConnectionService.stop(this)
    super.onDestroy()
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)

    // Treść poza paskami systemu i nad klawiaturą ekranową (Android 15+ rysuje pod paskami).
    val root = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }

    val callback = object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        val wv = webViewRef
        if (wv == null) {
          moveTaskToBack(true)
          return
        }
        wv.evaluateJavascript(
          "(function(){try{return !!(window.__hejkaBack&&window.__hejkaBack())}catch(e){return false}})()"
        ) { res ->
          if (res != "true") moveTaskToBack(true)
        }
      }
    }
    backCallback = callback
    onBackPressedDispatcher.addCallback(this, callback)
  }
}
