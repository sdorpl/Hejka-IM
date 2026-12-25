package pl.hejka.im

import android.app.KeyguardManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.Person
import androidx.core.app.RemoteInput
import androidx.core.content.ContextCompat
import androidx.core.graphics.drawable.IconCompat
import app.tauri.plugin.Channel
import app.tauri.plugin.JSObject
import java.io.File

/**
 * Powiadomienia o wiadomościach (etap 12d M1.3): jedno na rozmowę, `MessagingStyle` z nadawcą, treścią
 * i awatarem, kanał z wyskakiwaniem, akcje „Odpowiedz” (pole odpowiedzi w powiadomieniu) i „Oznacz jako
 * przeczytane”. Treść, nadawcę i identyfikator powiadomienia podaje rdzeń w Ruście (`platform::notify_message`);
 * odpowiedź i „przeczytane” wracają kanałem do rdzenia, który sprawdza je jak obce dane (`platform.rs`,
 * `NotifyAction`) i wysyła wiadomość jak z okna rozmowy. Gdy rdzenia nie ma (proces zamknięty, system uruchomił
 * go tylko dla akcji) – w powiadomieniu informacja, że odpowiedź nie została wysłana.
 */
object MessageNotifier {
  /**
   * Kanał z wyskakiwaniem (`IMPORTANCE_HIGH`). Ważności istniejącego kanału program nie podniesie – stąd nowy
   * identyfikator; wiadomości szły wcześniej kanałem „default” wtyczki powiadomień Tauri (ważność domyślna),
   * który zostaje dla pozostałych zdarzeń (prośby o autoryzację, komunikaty wtyczek).
   */
  private const val CHANNEL_ID = "hejka_messages"
  private const val GROUP = "pl.hejka.im.MESSAGES"
  /** Podsumowanie grupy (1 – usługa połączenia, 2 – push; rozmowy od 1000 – rdzeń). */
  private const val SUMMARY_ID = 3
  const val ACTION_REPLY = "pl.hejka.im.action.REPLY"
  const val ACTION_READ = "pl.hejka.im.action.READ"
  const val ACTION_DISMISS = "pl.hejka.im.action.DISMISS"
  const val EXTRA_ID = "pl.hejka.im.extra.ID"
  const val KEY_REPLY = "reply"
  /** Najwięcej wierszy w jednym powiadomieniu (starsze wypadają). */
  private const val MAX_LINES = 8
  private const val MAX_TEXT = 1000
  private const val MAX_NAME = 120
  /** Największy plik awatara czytany do ikony. */
  private const val MAX_AVATAR = 1024 * 1024

  private class Line(val text: CharSequence, val time: Long, val sender: Person?)

  private class Conversation(
    var title: String,
    var room: Boolean,
    var showContent: Boolean,
    val lines: ArrayDeque<Line> = ArrayDeque(),
  )

  /** Rozmowy z powiadomieniem na ekranie (identyfikator powiadomienia → wiersze). */
  private val conversations = HashMap<Int, Conversation>()

  @Volatile private var channel: Channel? = null

  /** Kanał rdzenia dla akcji z powiadomień (plugin `hejka-connection`, `setMessageHandler`). */
  fun attach(ch: Channel) {
    channel = ch
  }

  private fun clean(s: String?, max: Int): String =
    (s ?: "").filter { it == '\n' || !it.isISOControl() }.trim().take(max)

  /** Identyfikator, nazwa i opis kanału powiadomień ([Texts.set]). */
  fun channelTexts(context: Context): Triple<String, String, String?> = Triple(
    CHANNEL_ID,
    Texts.of(context, "Wiadomości"),
    Texts.of(context, "Nowe wiadomości w rozmowach i pokojach – z treścią, odpowiedzią i „Oznacz jako przeczytane”"),
  )

  private fun ensureChannel(context: Context) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    val nm = context.getSystemService(NotificationManager::class.java)
    if (nm.getNotificationChannel(CHANNEL_ID) != null) return
    val (_, name, description) = channelTexts(context)
    val ch = NotificationChannel(CHANNEL_ID, name, NotificationManager.IMPORTANCE_HIGH)
    ch.description = description
    ch.enableVibration(true)
    nm.createNotificationChannel(ch)
  }

  /**
   * Treść ukryta na zablokowanym ekranie (opcja wyłączona). `VISIBILITY_PRIVATE` z wersją publiczną
   * wystarcza tylko, gdy system ukrywa poufne treści; przy domyślnym „pokazuj wszystko” system pokazałby
   * nadawcę i treść – dlatego przy zablokowanym ekranie powiadomienia mają wtedy treść zastępczą, a po
   * odblokowaniu wraca pełna (wygaszenie ekranu i odblokowanie – [screenReceiver]).
   */
  @Volatile private var locked = false
  private var screenHooked = false

  private val screenReceiver = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      when (intent.action) {
        Intent.ACTION_SCREEN_OFF -> {
          handler.removeCallbacks(unlockCheck)
          setLocked(context, true)
        }
        Intent.ACTION_USER_PRESENT -> setLocked(context, false)
        // USER_PRESENT bywa opóźniane albo nie dociera do odbiorców z kodu (emulator Androida 16) – po
        // włączeniu ekranu program sam sprawdza co sekundę, czy ekran jest już odblokowany.
        Intent.ACTION_SCREEN_ON -> {
          unlockContext = context.applicationContext
          unlockTries = 0
          handler.removeCallbacks(unlockCheck)
          handler.post(unlockCheck)
        }
      }
    }
  }

  private val handler = android.os.Handler(android.os.Looper.getMainLooper())
  private var unlockContext: Context? = null
  private var unlockTries = 0
  /** Najdłużej sprawdzane odblokowanie po włączeniu ekranu (sekundy). */
  private const val UNLOCK_CHECKS = 600

  private val unlockCheck = object : Runnable {
    override fun run() {
      val ctx = unlockContext ?: return
      val km = ctx.getSystemService(KeyguardManager::class.java)
      if (km == null || !km.isKeyguardLocked) {
        setLocked(ctx, false)
      } else if (++unlockTries < UNLOCK_CHECKS) {
        handler.postDelayed(this, 1000)
      }
    }
  }

  @Synchronized
  private fun setLocked(context: Context, value: Boolean) {
    if (locked == value) return
    locked = value
    val app = context.applicationContext
    for ((id, conv) in conversations) if (!conv.showContent) post(app, id, conv, alert = false)
  }

  private fun hookScreen(context: Context) {
    if (screenHooked) return
    screenHooked = true
    val app = context.applicationContext
    locked = app.getSystemService(KeyguardManager::class.java)?.isKeyguardLocked ?: false
    val filter = IntentFilter().apply {
      addAction(Intent.ACTION_SCREEN_OFF)
      addAction(Intent.ACTION_SCREEN_ON)
      addAction(Intent.ACTION_USER_PRESENT)
    }
    ContextCompat.registerReceiver(app, screenReceiver, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
  }

  /** Awatar z pliku programu (rdzeń podaje ścieżkę w katalogu danych) – okrągły, do ikony nadawcy. */
  private fun avatar(context: Context, path: String?): IconCompat? =
    avatarBitmap(context, path)?.let { IconCompat.createWithBitmap(it) }

  /** Okrągły awatar z pliku programu (tylko katalog danych programu, do 1 MiB) – także [CallNotifier]. */
  internal fun avatarBitmap(context: Context, path: String?): Bitmap? {
    if (path.isNullOrEmpty()) return null
    return try {
      val base = File(context.applicationInfo.dataDir).canonicalPath + File.separator
      val f = File(path)
      if (!f.isFile || !f.canonicalPath.startsWith(base) || f.length() > MAX_AVATAR) return null
      val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
      BitmapFactory.decodeFile(f.path, opts)
      if (opts.outWidth <= 0 || opts.outHeight <= 0) return null
      var sample = 1
      while (opts.outWidth / (sample * 2) >= 128 && opts.outHeight / (sample * 2) >= 128) sample *= 2
      val src = BitmapFactory.decodeFile(f.path, BitmapFactory.Options().apply { inSampleSize = sample })
        ?: return null
      val size = minOf(src.width, src.height)
      val out = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
      val canvas = Canvas(out)
      val clip = Path().apply { addCircle(size / 2f, size / 2f, size / 2f, Path.Direction.CW) }
      canvas.clipPath(clip)
      canvas.drawBitmap(src, (size - src.width) / 2f, (size - src.height) / 2f, Paint(Paint.FILTER_BITMAP_FLAG))
      out
    } catch (e: Exception) {
      null
    }
  }

  private fun me(): Person = Person.Builder().setName("Ty").build()

  /**
   * Nowa wiadomość: dopisuje wiersz do powiadomienia rozmowy `id` i pokazuje je (z dźwiękiem kanału).
   * `room` – pokój (tytuł rozmowy nad wierszami, nadawca przy każdym), `showContent` – treść także
   * na zablokowanym ekranie (Ustawienia → Powiadomienia); wyłączona – tam tylko „Nowa wiadomość”.
   */
  @Synchronized
  fun show(
    context: Context,
    id: Int,
    title: String?,
    sender: String?,
    text: String?,
    avatarPath: String?,
    room: Boolean,
    showContent: Boolean,
  ): Boolean {
    val app = context.applicationContext
    val name = clean(title, MAX_NAME).ifEmpty { "Hejka IM" }
    val who = clean(sender, MAX_NAME).ifEmpty { name }
    val body = clean(text, MAX_TEXT)
    if (body.isEmpty()) return false
    val person = Person.Builder().setName(who).setKey(who).also { b -> avatar(app, avatarPath)?.let { b.setIcon(it) } }.build()
    val conv = conversations.getOrPut(id) { Conversation(name, room, showContent) }
    conv.title = name
    conv.room = room
    conv.showContent = showContent
    conv.lines.addLast(Line(body, System.currentTimeMillis(), person))
    while (conv.lines.size > MAX_LINES) conv.lines.removeFirst()
    return post(app, id, conv, alert = true)
  }

  /** Własna odpowiedź z powiadomienia – dopisana bez dźwięku (system czeka na odświeżenie po RemoteInput). */
  @Synchronized
  fun replied(context: Context, id: Int, text: CharSequence) {
    val conv = conversations[id] ?: return
    conv.lines.addLast(Line(text, System.currentTimeMillis(), null))
    while (conv.lines.size > MAX_LINES) conv.lines.removeFirst()
    post(context.applicationContext, id, conv, alert = false)
  }

  /** Komunikat programu w powiadomieniu rozmowy (np. odpowiedź niewysłana) – bez dźwięku. */
  @Synchronized
  fun notice(context: Context, id: Int, text: String) {
    val conv = conversations[id] ?: return
    val program = Person.Builder().setName("Hejka IM").setKey("hejka").build()
    conv.lines.addLast(Line(clean(text, MAX_TEXT), System.currentTimeMillis(), program))
    while (conv.lines.size > MAX_LINES) conv.lines.removeFirst()
    post(context.applicationContext, id, conv, alert = false)
  }

  /** Zdejmuje powiadomienie rozmowy (przeczytana w programie, „Oznacz jako przeczytane”, odrzucone). */
  @Synchronized
  fun cancel(context: Context, id: Int) {
    conversations.remove(id)
    val nm = NotificationManagerCompat.from(context)
    nm.cancel(id)
    if (conversations.isEmpty()) nm.cancel(SUMMARY_ID)
  }

  private fun pending(context: Context, action: String, id: Int, mutable: Boolean): PendingIntent {
    val intent = Intent(context, MessageActionReceiver::class.java).setAction(action).putExtra(EXTRA_ID, id)
    val flags = PendingIntent.FLAG_UPDATE_CURRENT or
      if (mutable && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE
      else PendingIntent.FLAG_IMMUTABLE
    // Kod żądania – identyfikator rozmowy (każda rozmowa ma własne intencje akcji).
    return PendingIntent.getBroadcast(context, id, intent, flags)
  }

  private fun post(context: Context, id: Int, conv: Conversation, alert: Boolean): Boolean {
    if (!NotificationManagerCompat.from(context).areNotificationsEnabled()) return false
    ensureChannel(context)
    if (!conv.showContent) hookScreen(context)
    val hide = !conv.showContent && locked
    val channelId = CHANNEL_ID
    val style = NotificationCompat.MessagingStyle(me())
    if (conv.room) style.conversationTitle = conv.title
    style.isGroupConversation = conv.room
    for (l in conv.lines) style.addMessage(NotificationCompat.MessagingStyle.Message(l.text, l.time, l.sender))

    // Dotknięcie – rozmowa w programie (ConnectionPlugin.onTap przekazuje identyfikator rdzeniowi).
    val open = Intent(context, MainActivity::class.java)
      .setAction(Intent.ACTION_MAIN)
      .putExtra("NotificationId", id)
      .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
    val content = PendingIntent.getActivity(
      context, id, open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
    val input = RemoteInput.Builder(KEY_REPLY).setLabel(Texts.of(context, "Odpowiedz")).build()
    val reply = NotificationCompat.Action.Builder(
      IconCompat.createWithResource(context, R.drawable.ic_stat_hejka), Texts.of(context, "Odpowiedz"),
      pending(context, ACTION_REPLY, id, mutable = true)
    )
      .addRemoteInput(input)
      .setAllowGeneratedReplies(true)
      .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_REPLY)
      .setShowsUserInterface(false)
      .build()
    val read = NotificationCompat.Action.Builder(
      IconCompat.createWithResource(context, R.drawable.ic_stat_hejka), Texts.of(context, "Oznacz jako przeczytane"),
      pending(context, ACTION_READ, id, mutable = false)
    )
      .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_MARK_AS_READ)
      .setShowsUserInterface(false)
      .build()
    val last = conv.lines.lastOrNull()
    val b = NotificationCompat.Builder(context, channelId)
      .setSmallIcon(R.drawable.ic_stat_hejka)
      .setStyle(style)
      .setContentTitle(conv.title)
      .setContentText(last?.text ?: "")
      .setContentIntent(content)
      .setDeleteIntent(pending(context, ACTION_DISMISS, id, mutable = false))
      .addAction(reply)
      .addAction(read)
      .setCategory(NotificationCompat.CATEGORY_MESSAGE)
      .setPriority(NotificationCompat.PRIORITY_HIGH)
      .setAutoCancel(true)
      .setOnlyAlertOnce(!alert)
      .setGroup(GROUP)
      .setWhen(last?.time ?: System.currentTimeMillis())
      .setNumber(conv.lines.count { it.sender != null })
    if (hide) {
      // Zablokowany ekran przy wyłączonej opcji: bez nadawcy, treści i pola odpowiedzi.
      b.setStyle(null)
        .setContentTitle("Hejka IM")
        .setContentText(
          if (conv.lines.size > 1) Texts.of(context, "Nowe wiadomości") else Texts.of(context, "Nowa wiadomość")
        )
        .clearActions()
    }
    if (conv.showContent) {
      b.setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
    } else {
      // Zablokowany ekran: bez nadawcy i treści.
      b.setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
      b.setPublicVersion(
        NotificationCompat.Builder(context, channelId)
          .setSmallIcon(R.drawable.ic_stat_hejka)
          .setContentTitle("Hejka IM")
          .setContentText(Texts.of(context, "Nowa wiadomość"))
          .setCategory(NotificationCompat.CATEGORY_MESSAGE)
          .build()
      )
    }
    return try {
      val nm = NotificationManagerCompat.from(context)
      nm.notify(id, b.build())
      // Podsumowanie grupy – bez niego Android nie zbiera powiadomień rozmów w jedno.
      val summary = NotificationCompat.Builder(context, channelId)
        .setSmallIcon(R.drawable.ic_stat_hejka)
        .setContentTitle("Hejka IM")
        .setContentText(Texts.of(context, "Nowe wiadomości"))
        .setStyle(NotificationCompat.InboxStyle().also { s ->
          if (!hide) conversations.values.forEach { c -> if (c.showContent || !locked) s.addLine(c.title) }
        })
        .setGroup(GROUP)
        .setGroupSummary(true)
        .setAutoCancel(true)
        .setOnlyAlertOnce(true)
        .setVisibility(if (conv.showContent) NotificationCompat.VISIBILITY_PUBLIC else NotificationCompat.VISIBILITY_PRIVATE)
        .build()
      nm.notify(SUMMARY_ID, summary)
      true
    } catch (e: SecurityException) {
      false // bez zgody na powiadomienia
    }
  }

  /** Akcja z powiadomienia do rdzenia; `false` – rdzenia nie ma (proces uruchomiony tylko dla akcji). */
  fun send(action: String, id: Int, text: String?): Boolean {
    val ch = channel ?: return false
    val ev = JSObject()
    ev.put("action", action)
    ev.put("id", id)
    if (text != null) ev.put("text", text)
    ch.send(ev)
    return true
  }
}

/** Akcje powiadomień o wiadomościach i „Odrzuć” rozmowy (manifest: `exported="false"` – tylko intencje programu). */
class MessageActionReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    // „Odrzuć” z powiadomienia o przychodzącej rozmowie ([CallNotifier]) – bez identyfikatora rozmowy.
    if (intent.action == CallNotifier.ACTION_DECLINE) {
      MessageNotifier.send("call-decline", 0, null)
      CallNotifier.cancel(context)
      return
    }
    val id = intent.getIntExtra(MessageNotifier.EXTRA_ID, Int.MIN_VALUE)
    if (id == Int.MIN_VALUE) return
    when (intent.action) {
      MessageNotifier.ACTION_REPLY -> {
        val text = RemoteInput.getResultsFromIntent(intent)?.getCharSequence(MessageNotifier.KEY_REPLY)
          ?.toString()?.trim().orEmpty()
        if (text.isEmpty()) {
          MessageNotifier.notice(context, id, Texts.of(context, "Pusta odpowiedź – nic nie wysłano"))
          return
        }
        if (MessageNotifier.send("reply", id, text)) {
          MessageNotifier.replied(context, id, text)
        } else {
          MessageNotifier.notice(
            context, id, Texts.of(context, "Nie wysłano – Hejka IM nie działa. Otwórz program i odpowiedz w rozmowie.")
          )
        }
      }
      MessageNotifier.ACTION_READ -> {
        MessageNotifier.send("read", id, null)
        MessageNotifier.cancel(context, id)
      }
      MessageNotifier.ACTION_DISMISS -> {
        MessageNotifier.cancel(context, id)
      }
    }
  }
}
