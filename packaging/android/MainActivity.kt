// Na podstawie AQQ-RS (packaging/android/MainActivity.kt), MIT.
package pl.hejka.im

import android.annotation.SuppressLint
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.util.Log
import android.view.View
import android.webkit.WebView
import java.lang.ref.WeakReference
import kotlin.math.roundToInt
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

    /**
     * Bieżąca aktywność. Tauri rejestruje pluginy raz, z pierwszą aktywnością – po jej odtworzeniu (zmiana
     * czcionki, skali ekranu) plugin trzyma starą, zniszczoną; polecenia rdzenia idą więc do tej.
     */
    @Volatile private var current: WeakReference<MainActivity>? = null

    fun current(): MainActivity? = current?.get()

    /** Stan żądany przez rdzeń: któreś konto łączy się, jest połączone albo czeka na ponowienie. */
    @Volatile var connectionWanted = false
      private set

    fun setConnectionWanted(context: Context, wanted: Boolean, text: String?) {
      if (wanted != connectionWanted) Log.i(TAG, "połączenie w tle: $wanted")
      connectionWanted = wanted
      if (!text.isNullOrBlank()) ConnectionService.setStatus(context, text)
      current()?.let { a -> a.runOnUiThread { a.syncService() } }
    }

    /** Okno ma co zamknąć systemowym Wstecz (zgłasza `main.js`); inaczej Wstecz od razu schodzi do pulpitu. */
    @Volatile private var backWanted = false

    fun setBackEnabled(enabled: Boolean) {
      backWanted = enabled
    }
  }

  private var webViewRef: WebView? = null

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webViewRef = webView
    applyFontScale(resources.configuration)
  }

  /**
   * Czcionka, skala ekranu i inne zmiany systemu bez odtwarzania aktywności (`configChanges`, dopisuje
   * `tools/build-android.sh`): Tauri nie obsługuje odtworzenia, a wry przy niszczeniu WebView potrafi
   * zablokować główny wątek na stałe (ANR, etap 12d M1.2). Układ WebView przelicza sam; skalę tekstu bierze
   * z systemu tylko przy tworzeniu – tu ustawiana od nowa. Nowa skala obejmuje stronę okna głównego i ramki
   * utworzone później – otwarte ramki widoków `main.js` wczytuje od nowa (`window.__hejkaFontScale`).
   */
  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    if (applyFontScale(newConfig)) {
      webViewRef?.evaluateJavascript("window.__hejkaFontScale&&window.__hejkaFontScale()", null)
    }
  }

  /** Skala tekstu WebView z czcionki systemu; `true` – zmieniona. */
  private fun applyFontScale(config: Configuration): Boolean {
    val zoom = (config.fontScale * 100f).roundToInt().coerceIn(50, 300)
    val settings = webViewRef?.settings ?: return false
    if (settings.textZoom == zoom) return false
    settings.textZoom = zoom
    return true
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
    if (current?.get() === this) current = null
    // Aktywność zamknięta na dobre (usunięta z ostatnich) – rdzeń kończy się razem z nią. Odtworzenie
    // (zmiana konfiguracji) i Wstecz (zejście do pulpitu, [onCreate]) usługi nie zatrzymują.
    if (isFinishing && !isChangingConfigurations) ConnectionService.stop(this)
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

    current = WeakReference(this)

    // Systemowe Wstecz (także „Wstecz z podglądem”): obsługa programu zawsze włączona, żeby system nigdy
    // nie wołał finish() – aktywność uruchomiona nie z ikony (powiadomienie, „Udostępnij”, `xmpp:`) system
    // na dnie stosu kończy, a z nią proces i połączenie. Najpierw okno (`window.__hejkaBack` w `main.js`
    // zamyka menu, arkusz, okno pytania albo widok), a gdy nie ma czego zamknąć – zejście do pulpitu
    // z działającym połączeniem. Program kończy tylko „Zakończ”.
    val callback = object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        val wv = webViewRef
        if (wv == null || !backWanted) {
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
    onBackPressedDispatcher.addCallback(this, callback)
  }
}
