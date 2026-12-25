package pl.hejka.im

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.RingtoneManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.graphics.drawable.IconCompat

/**
 * Powiadomienie o przychodzącej rozmowie głosowej albo wideo: dzwoniący (nazwa, awatar), rodzaj rozmowy,
 * akcje „Odrzuć” i „Odbierz”, kategoria rozmowy, dzwonek kanału; na zablokowanym albo wygaszonym ekranie
 * system może pokazać od razu program (pełnoekranowa intencja – ekran przychodzącej rozmowy w oknie głównym,
 * `ringing.js`). Pokazuje i zdejmuje je rdzeń w Ruście (`platform::notify_call` / `cancel_call`, koniec
 * dzwonienia: odebrana, odrzucona, rozłączona, nieodebrana).
 *
 * „Odrzuć” – odbiorca [MessageActionReceiver] wysyła akcję kanałem akcji powiadomień ([MessageNotifier.send]);
 * „Odbierz” otwiera program (Android 12+ nie pozwala otwierać aktywności z odbiorcy), a [ConnectionPlugin]
 * przekazuje odebranie rdzeniowi. Rdzeń sprawdza, czy jakaś rozmowa właśnie dzwoni (`platform.rs`, `NotifyAction`).
 */
object CallNotifier {
  /** Kanał rozmów (`IMPORTANCE_HIGH`, dzwonek systemu). */
  private const val CHANNEL_ID = "hejka_calls"
  /** Identyfikator powiadomienia (1 – usługa, 2 – push, 3 – podsumowanie wiadomości, rozmowy od 1000). */
  private const val ID = 4
  const val ACTION_DECLINE = "pl.hejka.im.action.CALL_DECLINE"
  /** Intencja aktywności z „Odbierz”. */
  const val EXTRA_ANSWER = "pl.hejka.im.extra.CALL_ANSWER"
  private const val MAX_NAME = 120

  private fun clean(s: String?, max: Int): String =
    (s ?: "").filter { !it.isISOControl() }.trim().take(max)

  /** Identyfikator, nazwa i opis kanału powiadomień ([Texts.set]). */
  fun channelTexts(context: Context): Triple<String, String, String?> = Triple(
    CHANNEL_ID,
    Texts.of(context, "Rozmowy głosowe i wideo"),
    Texts.of(context, "Przychodzące rozmowy – z „Odbierz” i „Odrzuć”"),
  )

  private fun ensureChannel(context: Context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    val nm = context.getSystemService(NotificationManager::class.java)
    if (nm.getNotificationChannel(CHANNEL_ID) != null) return
    val (_, name, description) = channelTexts(context)
    val ch = NotificationChannel(CHANNEL_ID, name, NotificationManager.IMPORTANCE_HIGH)
    ch.description = description
    ch.enableVibration(true)
    ch.vibrationPattern = longArrayOf(0, 800, 600, 800, 600)
    ch.setSound(
      RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE),
      AudioAttributes.Builder()
        .setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE)
        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
        .build()
    )
    nm.createNotificationChannel(ch)
  }

  private fun activity(context: Context, code: Int, answer: Boolean): PendingIntent {
    val intent = Intent(context, MainActivity::class.java)
      .setAction(Intent.ACTION_MAIN)
      .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
    if (answer) intent.putExtra(EXTRA_ANSWER, true)
    return PendingIntent.getActivity(
      context, code, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
  }

  /** Pokazuje powiadomienie; `false` – bez zgody na powiadomienia. */
  @Synchronized
  fun show(context: Context, name: String?, video: Boolean, avatarPath: String?): Boolean {
    val app = context.applicationContext
    if (!NotificationManagerCompat.from(app).areNotificationsEnabled()) return false
    ensureChannel(app)
    val who = clean(name, MAX_NAME).ifEmpty { Texts.of(app, "Nieznany rozmówca") }
    val kind = if (video) Texts.of(app, "Przychodząca rozmowa wideo") else Texts.of(app, "Przychodząca rozmowa głosowa")
    val icon = IconCompat.createWithResource(app, R.drawable.ic_stat_hejka)
    val decline = PendingIntent.getBroadcast(
      app, ID, Intent(app, MessageActionReceiver::class.java).setAction(ACTION_DECLINE),
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
    val open = activity(app, ID, answer = false)
    val b = NotificationCompat.Builder(app, CHANNEL_ID)
      .setSmallIcon(R.drawable.ic_stat_hejka)
      .setContentTitle(who)
      .setContentText(kind)
      .setCategory(NotificationCompat.CATEGORY_CALL)
      .setPriority(NotificationCompat.PRIORITY_MAX)
      .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
      .setOngoing(true)
      .setAutoCancel(false)
      .setContentIntent(open)
      .setFullScreenIntent(open, true)
      .setTimeoutAfter(90_000)
      .addAction(NotificationCompat.Action.Builder(icon, Texts.of(app, "Odrzuć"), decline).build())
      .addAction(
        NotificationCompat.Action.Builder(icon, Texts.of(app, "Odbierz"), activity(app, ID + 1, answer = true)).build()
      )
    MessageNotifier.avatarBitmap(app, avatarPath)?.let { b.setLargeIcon(it) }
    return try {
      val n = b.build()
      // Dzwonek powtarza się, dopóki powiadomienie jest na ekranie (jak w programach do rozmów).
      n.flags = n.flags or android.app.Notification.FLAG_INSISTENT
      NotificationManagerCompat.from(app).notify(ID, n)
      true
    } catch (e: SecurityException) {
      false
    }
  }

  /** Zdejmuje powiadomienie (koniec dzwonienia). */
  @Synchronized
  fun cancel(context: Context) {
    NotificationManagerCompat.from(context.applicationContext).cancel(ID)
  }
}
