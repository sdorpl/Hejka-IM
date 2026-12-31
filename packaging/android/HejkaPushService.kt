package pl.hejka.im

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.os.Build
import android.util.Log
import androidx.core.app.NotificationCompat
import app.tauri.plugin.Channel
import app.tauri.plugin.JSObject
import org.unifiedpush.android.connector.FailedReason
import org.unifiedpush.android.connector.PushService
import org.unifiedpush.android.connector.UnifiedPush
import org.unifiedpush.android.connector.data.PushEndpoint
import org.unifiedpush.android.connector.data.PushMessage

/**
 * Powiadomienia push (etap 8b B): łącznik UnifiedPush (`org.unifiedpush.android:connector`, Apache-2.0).
 * Dystrybutor w telefonie (np. ntfy) przysyła adres, pod który bramka push (XEP-0357) wysyła powiadomienia,
 * i budzi program, gdy powiadomienie przyjdzie. Adres i obudzenie idą kanałem do rdzenia w Ruście
 * (`app/src/push.rs` sprawdza je jak obce dane). Gdy rdzenia nie ma (system zamknął proces, a dystrybutor
 * uruchomił go od nowa tylko dla tej usługi) – powiadomienie „Nowe wiadomości” otwiera program, który łączy
 * się i odbiera wiadomości z serwera.
 */
class HejkaPushService : PushService() {
  override fun onNewEndpoint(endpoint: PushEndpoint, instance: String) {
    PushBridge.endpoint(this, endpoint.url)
  }

  override fun onMessage(message: PushMessage, instance: String) {
    // Treść powiadomienia bramki nie niesie wiadomości (tylko budzi) – nie jest czytana.
    if (!PushBridge.wake()) PushBridge.notifyCold(this)
  }

  override fun onRegistrationFailed(reason: FailedReason, instance: String) {
    PushBridge.endpoint(this, null)
  }

  override fun onUnregistered(instance: String) {
    PushBridge.endpoint(this, null)
  }
}

/** Stan UnifiedPush między usługą, pluginem i rdzeniem. */
object PushBridge {
  private const val PREFS = "hejka_push"
  private const val KEY_ENDPOINT = "endpoint"
  private const val CHANNEL_ID = "hejka_push"
  private const val NOTIFICATION_ID = 2
  /** Najdłuższy przyjmowany adres (rdzeń sprawdza go jeszcze raz). */
  private const val MAX_URL = 2048

  @Volatile private var channel: Channel? = null

  /** Kanał rdzenia (plugin `hejka-connection`, `setPushHandler`); od razu – zapamiętany adres. */
  fun attach(context: Context, ch: Channel) {
    channel = ch
    send(endpointEvent(context, stored(context)))
    watchNetwork(context)
  }

  private var watching = false

  /**
   * Sieć telefonu do rdzenia: po jej powrocie konta łączą się od razu, a bez niej nie ponawiają co minutę.
   * Raz na proces – przy ponownym [attach] (odtworzona strona) zostaje ten sam nasłuch.
   */
  @Synchronized
  private fun watchNetwork(context: Context) {
    if (watching) return
    try {
      val cm = context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
      // Brak sieci przy starcie: nasłuch zgłasza tylko zmiany.
      if (cm.activeNetwork == null) network(false)
      cm.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) = network(true)
        override fun onLost(network: Network) = network(false)
      })
      watching = true
    } catch (e: Exception) {
      // Bez nasłuchu rdzeń ponawia próby jak dotąd.
      network(true)
      Log.w("HejkaIM", "nasłuch sieci nie działa: $e")
    }
  }

  private fun network(online: Boolean) {
    val ev = JSObject()
    ev.put("kind", "network")
    ev.put("online", online)
    send(ev)
  }

  private fun stored(context: Context): String? =
    context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY_ENDPOINT, null)

  private fun endpointEvent(context: Context, url: String?): JSObject {
    val ev = JSObject()
    ev.put("kind", "endpoint")
    ev.put("endpoint", url ?: org.json.JSONObject.NULL)
    ev.put("distributor", UnifiedPush.getAckDistributor(context) != null || UnifiedPush.getDistributors(context).isNotEmpty())
    return ev
  }

  private fun send(ev: JSObject): Boolean {
    val ch = channel ?: return false
    return try {
      ch.send(ev)
      true
    } catch (e: Exception) {
      false
    }
  }

  fun endpoint(context: Context, url: String?) {
    val clean = url?.takeIf { it.length <= MAX_URL && it.startsWith("https://") }
    context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().apply {
      if (clean == null) remove(KEY_ENDPOINT) else putString(KEY_ENDPOINT, clean)
    }.apply()
    send(endpointEvent(context, clean))
  }

  /** Obudzenie do rdzenia; `false` – rdzenia nie ma (proces uruchomiony od nowa). */
  fun wake(): Boolean {
    val ev = JSObject()
    ev.put("kind", "wake")
    return send(ev)
  }

  /**
   * Rejestracja w dystrybutorze (bramka w ustawieniach) albo wyrejestrowanie. Bez dystrybutora – adres
   * pusty i `distributor: false` (rdzeń pokazuje powód i zostaje przy stałym połączeniu).
   */
  fun setEnabled(context: Context, enabled: Boolean) {
    if (!enabled) {
      try {
        UnifiedPush.unregister(context)
      } catch (_: Exception) {
      }
      endpoint(context, null)
      return
    }
    UnifiedPush.tryUseCurrentOrDefaultDistributor(context) { ok ->
      if (ok) {
        try {
          UnifiedPush.register(context)
        } catch (_: Exception) {
          endpoint(context, null)
        }
      } else {
        send(endpointEvent(context, null))
      }
    }
  }

  /** Identyfikator i nazwa kanału powiadomień ([Texts.set]). */
  fun channelTexts(context: Context): Triple<String, String, String?> =
    Triple(CHANNEL_ID, Texts.of(context, "Nowe wiadomości (push)"), null)

  /** Powiadomienie bez rdzenia: dotknięcie otwiera program. */
  fun notifyCold(context: Context) {
    val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      nm.createNotificationChannel(
        NotificationChannel(CHANNEL_ID, channelTexts(context).second, NotificationManager.IMPORTANCE_HIGH)
      )
    }
    val open = context.packageManager.getLaunchIntentForPackage(context.packageName)
      ?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
    val pi = open?.let {
      PendingIntent.getActivity(context, 0, it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
    val n = NotificationCompat.Builder(context, CHANNEL_ID)
      .setSmallIcon(R.drawable.ic_stat_hejka)
      .setContentTitle("Hejka IM")
      .setContentText(Texts.of(context, "Nowe wiadomości – dotknij, aby odebrać"))
      .setAutoCancel(true)
      .setContentIntent(pi)
      .build()
    try {
      nm.notify(NOTIFICATION_ID, n)
    } catch (_: SecurityException) {
      // Brak zgody na powiadomienia (Android 13+) – nic do pokazania.
    }
  }
}
