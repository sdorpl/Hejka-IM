// Na podstawie AQQ-RS (packaging/android/ConnectionPlugin.kt), MIT.
package pl.hejka.im

import android.app.Activity
import android.os.SystemClock
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class ConnectedArgs {
  var connected: Boolean = false
}

/**
 * Plugin Tauri „hejka-connection”, wołany tylko z rdzenia w Ruście (`app/src/platform.rs`) – JS nie ma do
 * niego uprawnień (`app/capabilities/`), więc strony w ramkach widoków go nie wywołają.
 *  - `setConnected` – któreś konto łączy się albo jest połączone: [MainActivity] włącza usługę [ConnectionService].
 *  - `batteryStatus` / `batteryRequest` – wyjątek od oszczędzania baterii (Ustawienia → Ogólne).
 */
@TauriPlugin
class ConnectionPlugin(private val activity: Activity) : Plugin(activity) {
  @Volatile private var lastBatteryRequest = 0L

  @Command
  fun setConnected(invoke: Invoke) {
    val args = invoke.parseArgs(ConnectedArgs::class.java)
    MainActivity.setConnectionWanted(activity, args.connected)
    invoke.resolve()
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
