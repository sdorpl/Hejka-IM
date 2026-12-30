// Na podstawie AQQ-RS (packaging/android/MainActivity.kt), MIT.
package pl.hejka.im

import android.annotation.SuppressLint
import android.app.KeyguardManager
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.drawable.Drawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.util.Log
import android.view.View
import android.view.WindowManager
import android.webkit.WebView
import java.lang.ref.WeakReference
import kotlin.math.roundToInt
import androidx.activity.BackEventCompat
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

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
      if (enabled) current()?.let { a -> a.runOnUiThread { a.raiseBack() } }
    }

    /**
     * Trwa rozmowa (dzwoni, łączy się albo jest połączona): okno pokazuje się na zablokowanym ekranie
     * i włącza ekran – jak systemowy telefon i komunikatory. Po rozmowie znowu tylko po odblokowaniu.
     */
    @Volatile var callOnLockScreen = false
      private set

    fun setCallOnLockScreen(on: Boolean) {
      if (on == callOnLockScreen) return
      callOnLockScreen = on
      current()?.let { a -> a.runOnUiThread { a.applyLockScreen() } }
    }
  }

  /** Flagi okna według [callOnLockScreen] (od Androida 8.1 metody aktywności, wcześniej flagi okna). */
  fun applyLockScreen() {
    val on = callOnLockScreen
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1) {
      setShowWhenLocked(on)
      setTurnScreenOn(on)
    } else {
      @Suppress("DEPRECATION")
      val flags = WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED or WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON
      if (on) window.addFlags(flags) else window.clearFlags(flags)
    }
  }

  /** Okno widać ponad blokadą ekranu (rozmowa) – reszta programu dopiero po odblokowaniu. */
  private fun overLockScreen(): Boolean =
    callOnLockScreen && (getSystemService(Context.KEYGUARD_SERVICE) as KeyguardManager).isKeyguardLocked

  private var webViewRef: WebView? = null

  /**
   * Pasy pod paskiem stanu i nawigacji (odstęp treści od pasków – tło widoku treści): górna połowa kolorem
   * górnej części widoku, dolna – dolnej; ikony systemu jasne albo ciemne według jasności koloru (etap 12d M3.9).
   */
  private class SplitColor(var top: Int, var bottom: Int) : Drawable() {
    private val paint = Paint()
    override fun draw(canvas: Canvas) {
      val b = bounds
      val mid = b.top + b.height() / 2
      paint.color = top
      canvas.drawRect(b.left.toFloat(), b.top.toFloat(), b.right.toFloat(), mid.toFloat(), paint)
      paint.color = bottom
      canvas.drawRect(b.left.toFloat(), mid.toFloat(), b.right.toFloat(), b.bottom.toFloat(), paint)
    }
    override fun setAlpha(alpha: Int) {}
    override fun setColorFilter(colorFilter: ColorFilter?) {}
    @Deprecated("Drawable API") override fun getOpacity(): Int = PixelFormat.OPAQUE
  }

  private fun isLight(rgb: Int): Boolean =
    (0.299 * Color.red(rgb) + 0.587 * Color.green(rgb) + 0.114 * Color.blue(rgb)) > 150

  fun setBarColors(top: Int, bottom: Int) {
    val t = Color.rgb(Color.red(top), Color.green(top), Color.blue(top))
    val b = Color.rgb(Color.red(bottom), Color.green(bottom), Color.blue(bottom))
    findViewById<View>(android.R.id.content).background = SplitColor(t, b)
    val c = WindowInsetsControllerCompat(window, window.decorView)
    c.isAppearanceLightStatusBars = isLight(t)
    c.isAppearanceLightNavigationBars = isLight(b)
  }

  fun resetBarColors() {
    findViewById<View>(android.R.id.content).background = null
    val c = WindowInsetsControllerCompat(window, window.decorView)
    val night = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    c.isAppearanceLightStatusBars = !night
    c.isAppearanceLightNavigationBars = !night
  }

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
    raiseBack()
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

    // Do Androida 10 wysokość klawiatury dostaje tylko okno z „adjustResize” – bez tego klawiatura zasłaniała
    // pole pisania. Od Androida 11 podaje ją zawsze.
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
      @Suppress("DEPRECATION")
      window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
    }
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
    applyLockScreen()

    // Systemowe Wstecz (także „Wstecz z podglądem”): obsługa programu zawsze włączona, żeby system nigdy
    // nie wołał finish() – aktywność uruchomiona nie z ikony (powiadomienie, „Udostępnij”, `xmpp:`) system
    // na dnie stosu kończy, a z nią proces i połączenie. Najpierw okno (`window.__hejkaBack` w `main.js`
    // zamyka menu, arkusz, okno pytania albo widok), a gdy nie ma czego zamknąć – zejście do pulpitu
    // z działającym połączeniem. Program kończy tylko „Zakończ”.
    val callback = object : OnBackPressedCallback(true) {
      // „Wstecz z podglądem” (Android 14+): widok odsuwa się za palcem (`window.__hejkaBackPeek` w `main.js`).
      private fun peek(progress: Float?) {
        if (progress != null && (!backWanted || overLockScreen())) return
        val p = progress?.takeIf { it.isFinite() }?.coerceIn(0f, 1f)
        webViewRef?.evaluateJavascript("window.__hejkaBackPeek&&window.__hejkaBackPeek($p)", null)
      }

      override fun handleOnBackProgressed(backEvent: BackEventCompat) = peek(backEvent.progress)

      override fun handleOnBackCancelled() = peek(null)

      override fun handleOnBackPressed() {
        val wv = webViewRef
        // Na zablokowanym ekranie Wstecz wraca do blokady (rozmowa trwa), nie do list programu.
        if (wv == null || !backWanted || overLockScreen()) {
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
    onBackPressedDispatcher.addCallback(callback)
  }

  private var backCallback: OnBackPressedCallback? = null

  /**
   * Obsługa Wstecz programu na wierzch. Wtyczka „app” z Tauri dokłada swoją później (i znowu po każdym powrocie
   * na ekran), a postęp gestu dostaje tylko ostatnia – samo Wstecz i tak oddawała tej.
   */
  private fun raiseBack() {
    val cb = backCallback ?: return
    cb.remove()
    onBackPressedDispatcher.addCallback(cb)
  }
}
