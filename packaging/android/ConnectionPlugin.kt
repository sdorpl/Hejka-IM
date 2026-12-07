// Na podstawie AQQ-RS (packaging/android/ConnectionPlugin.kt), MIT.
package pl.hejka.im

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.SystemClock
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class ConnectedArgs {
  var connected: Boolean = false
  /** Treść stałego powiadomienia (stan kont, z rdzenia). */
  var text: String? = null
}

/**
 * Plugin Tauri „hejka-connection”, wołany tylko z rdzenia w Ruście (`app/src/platform.rs`) – JS nie ma do
 * niego uprawnień (`app/capabilities/`), więc strony w ramkach widoków go nie wywołają.
 *  - `setConnected` – któreś konto łączy się albo jest połączone: [MainActivity] włącza usługę [ConnectionService];
 *    `text` – treść jej stałego powiadomienia (łączenie, ponawianie, połączono).
 *  - `batteryStatus` / `batteryRequest` – wyjątek od oszczędzania baterii (Ustawienia → Ogólne).
 *  - `writeContent` – zapis tekstu (UTF-8) do dokumentu `content://` wybranego w oknie „Zapisz jako” (eksport
 *    kontaktów); rdzeń sprawdza adres i rozmiar, tu – tylko schemat.
 *  - `setTapHandler` – kanał rdzenia dla dotknięć powiadomień o wiadomościach: identyfikator powiadomienia
 *    (`NotificationId` w intencji wtyczki powiadomień Tauri) wraca do rdzenia, który otwiera rozmowę.
 */
@InvokeArg
class WriteContentArgs {
  var uri: String = ""
  var text: String = ""
}

@InvokeArg
class TapHandlerArgs {
  lateinit var handler: Channel
}

@TauriPlugin
class ConnectionPlugin(private val activity: Activity) : Plugin(activity) {
  @Volatile private var lastBatteryRequest = 0L
  private var tapChannel: Channel? = null
  /** Dotknięcie sprzed ustawienia kanału (start aktywności z powiadomienia). */
  private var pendingTap: Int? = null

  override fun load(webView: WebView) {
    super.load(webView)
    activity.intent?.let { onTap(it) }
  }

  override fun onNewIntent(intent: Intent) {
    onTap(intent)
  }

  /** Intencja z powiadomienia wtyczki `tauri-plugin-notification` – jej identyfikator do rdzenia. */
  private fun onTap(intent: Intent) {
    if (intent.action != Intent.ACTION_MAIN) return
    val id = intent.getIntExtra("NotificationId", Int.MIN_VALUE)
    if (id == Int.MIN_VALUE) return
    // Bez usuwania danych z intencji – czyta je też wtyczka powiadomień (zamyka powiadomienie); powtórka
    // tej samej intencji niczego nie otwiera drugi raz (rdzeń zapomina identyfikator po użyciu).
    val ch = tapChannel
    if (ch == null) {
      pendingTap = id
    } else {
      ch.send(tapEvent(id))
    }
  }

  private fun tapEvent(id: Int): JSObject {
    val ev = JSObject()
    ev.put("id", id)
    return ev
  }

  @Command
  fun setTapHandler(invoke: Invoke) {
    val args = invoke.parseArgs(TapHandlerArgs::class.java)
    tapChannel = args.handler
    pendingTap?.let { args.handler.send(tapEvent(it)) }
    pendingTap = null
    invoke.resolve()
  }

  @Command
  fun setConnected(invoke: Invoke) {
    val args = invoke.parseArgs(ConnectedArgs::class.java)
    MainActivity.setConnectionWanted(activity, args.connected, args.text)
    invoke.resolve()
  }

  @Command
  fun writeContent(invoke: Invoke) {
    val args = invoke.parseArgs(WriteContentArgs::class.java)
    val uri = Uri.parse(args.uri)
    if (uri.scheme != "content") {
      invoke.reject("nieprawidłowe miejsce zapisu")
      return
    }
    try {
      // "wt" – nadpisanie od początku (bez resztek dłuższego pliku).
      val out = activity.contentResolver.openOutputStream(uri, "wt")
      if (out == null) {
        invoke.reject("system nie otworzył pliku do zapisu")
        return
      }
      out.use { it.write(args.text.toByteArray(Charsets.UTF_8)) }
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }

  @Command
  fun batteryStatus(invoke: Invoke) {
    val ret = JSObject()
    ret.put("unrestricted", (activity as? MainActivity)?.isIgnoringBatteryOptimizations() ?: true)
    invoke.resolve(ret)
  }

  @Command
  fun batteryRequest(invoke: Invoke) {
    val now = SystemClock.elapsedRealtime()
    if (now - lastBatteryRequest >= 3000) {
      lastBatteryRequest = now
      activity.runOnUiThread { (activity as? MainActivity)?.requestIgnoreBatteryOptimizations() }
    }
    invoke.resolve()
  }
}
