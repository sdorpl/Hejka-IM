// Na podstawie AQQ-RS (packaging/android/ConnectionService.kt), MIT.
package pl.hejka.im

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

/**
 * Usługa pierwszoplanowa Hejka IM: dopóki konto jest połączone (albo łączy się ponownie), trzyma proces
 * aplikacji przy życiu po wyjściu do pulpitu, żeby połączenie XMPP rdzenia w Ruście nie zostało uśpione
 * razem z aktywnością. Sama nie łączy się z siecią – tylko pokazuje stałe powiadomienie „Połączono”.
 * Włącza ją i wyłącza [MainActivity] na polecenie rdzenia ([ConnectionPlugin], stan połączenia kont w `net.rs`).
 */
class ConnectionService : Service() {
  companion object {
    private const val CHANNEL_ID = "hejka_connection"
    private const val NOTIFICATION_ID = 1

    /** Czy usługa jest naprawdę na pierwszym planie (start z tła na Androidzie 12+ potrafi się nie udać). */
    @Volatile var running = false
      private set

    /**
     * Start zlecony, usługa jeszcze nie weszła na pierwszy plan. Zatrzymanie jej w tym czasie kończy się
     * awarią programu (`ForegroundServiceDidNotStartInTimeException`) – wtedy usługa po wejściu na pierwszy
     * plan sama sprawdza, czy jest jeszcze potrzebna (np. konto, które od razu nie połączyło się).
     */
    @Volatile var starting = false
      private set

    /** Rzuca `ForegroundServiceStartNotAllowedException` (Android 12+), gdy aplikacja jest w tle. */
    fun start(context: Context) {
      starting = true
      try {
        ContextCompat.startForegroundService(context, Intent(context, ConnectionService::class.java))
      } catch (e: Exception) {
        starting = false
        throw e
      }
    }

    fun stop(context: Context) {
      if (starting) return
      context.stopService(Intent(context, ConnectionService::class.java))
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    val type = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
    } else {
      0
    }
    try {
      ServiceCompat.startForeground(this, NOTIFICATION_ID, buildNotification(), type)
      running = true
    } catch (e: Exception) {
      // Android 12+ nie pozwala uruchomić usługi pierwszoplanowej z tła – bez niej aplikacja działa dalej,
      // a MainActivity ponowi start po powrocie na pierwszy plan.
      running = false
    }
    starting = false
    if (!running || !MainActivity.connectionWanted) {
      // Nieudany start albo rdzeń zrezygnował, zanim usługa weszła na pierwszy plan.
      ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
      running = false
      stopSelf()
    }
    // Po zabiciu procesu rdzenia w Ruście już nie ma – samo wznowienie usługi nic by nie dało.
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    running = false
    super.onDestroy()
  }

  private fun buildNotification(): Notification {
    val nm = getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && nm.getNotificationChannel(CHANNEL_ID) == null) {
      val channel = NotificationChannel(CHANNEL_ID, "Połączenie w tle", NotificationManager.IMPORTANCE_MIN)
      channel.description = "Stałe powiadomienie, dzięki któremu Hejka IM pozostaje połączona po wyjściu z aplikacji"
      channel.setShowBadge(false)
      nm.createNotificationChannel(channel)
    }
    val open = Intent(this, MainActivity::class.java)
      .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
    val pending = PendingIntent.getActivity(
      this, 0, open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
    return NotificationCompat.Builder(this, CHANNEL_ID)
      .setSmallIcon(R.drawable.ic_stat_hejka)
      .setContentTitle("Hejka IM")
      .setContentText("Połączono – rozmowy docierają także w tle")
      .setContentIntent(pending)
      .setOngoing(true)
      .setShowWhen(false)
      .setPriority(NotificationCompat.PRIORITY_MIN)
      .setCategory(NotificationCompat.CATEGORY_SERVICE)
      .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
      .build()
  }
}
