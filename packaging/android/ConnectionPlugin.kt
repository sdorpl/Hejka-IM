// Na podstawie AQQ-RS (packaging/android/ConnectionPlugin.kt), MIT.
package pl.hejka.im

import android.app.Activity
import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Environment
import android.os.SystemClock
import android.provider.MediaStore
import android.util.Log
import android.webkit.MimeTypeMap
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import androidx.core.content.FileProvider
import java.io.File

@InvokeArg
class ConnectedArgs {
  var connected: Boolean = false
  /** Treść stałego powiadomienia (stan kont, z rdzenia). */
  var text: String? = null
  /** Działa konto sieci lokalnej (EmLan) – odbiór rozgłoszeń Wi-Fi ([LanLock]). */
  var lan: Boolean = false
}

/**
 * Blokada multicast Wi-Fi: bez niej system odrzuca pakiety rozgłoszeniowe, zwłaszcza przy zgaszonym
 * ekranie. Kosztuje baterię, więc tylko na czas działania konta sieci lokalnej.
 */
object LanLock {
  private var lock: WifiManager.MulticastLock? = null

  @Synchronized
  fun set(context: Context, on: Boolean) {
    if (on == (lock != null)) return
    try {
      if (on) {
        val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager ?: return
        lock = wifi.createMulticastLock("hejka-lan").apply {
          setReferenceCounted(false)
          acquire()
        }
      } else {
        lock?.release()
        lock = null
      }
    } catch (e: Exception) {
      // Bez blokady sieć lokalna działa dalej, tylko może gubić rozgłoszenia w tle.
      lock = null
      Log.w("HejkaIM", "blokada multicast: $e")
    }
  }
}

/**
 * Plugin Tauri „hejka-connection”, wołany tylko z rdzenia w Ruście (`app/src/platform.rs`) – JS nie ma do
 * niego uprawnień (`app/capabilities/`), więc strony w ramkach widoków go nie wywołają.
 *  - `setConnected` – któreś konto łączy się albo jest połączone: [MainActivity] włącza usługę [ConnectionService];
 *    `text` – treść jej stałego powiadomienia (łączenie, ponawianie, połączono); `lan` – [LanLock].
 *  - `setTexts` – teksty Kotlina w języku programu ([Texts]); przy starcie rdzenia.
 *  - `batteryStatus` / `batteryRequest` – wyjątek od oszczędzania baterii (Ustawienia → Ogólne).
 *  - `systemColors` – kolory dynamiczne systemu (Android 12+) dla wyglądu systemowego.
 *  - `writeContent` – zapis tekstu (UTF-8) do dokumentu `content://` wybranego w oknie „Zapisz jako” (eksport
 *    kontaktów); rdzeń sprawdza adres i rozmiar, tu – tylko schemat.
 *  - `readContent` – odczyt dokumentu `content://` wybranego w oknie „Otwórz” (plik dla wtyczki, `open-file`):
 *    nazwa i treść w base64, najwyżej `max` bajtów (dłuższy – odmowa).
 *  - `publishDownload` – odebrany plik z katalogu danych programu do systemowych Pobranych („Download/Hejka IM”,
 *    MediaStore, Android 10+ bez uprawnień); zwraca adres `content://`, na starszych – pusty (plik zostaje).
 *  - `openFile` – odebrany plik w programie systemu (`content://` z Pobranych albo plik programu przez kopię
 *    w `cache` i FileProvider); `openDownloads` – systemowe Pobrane („Folder odebranych”).
 *  - `setBackEnabled` – czy okno ma co zamknąć systemowym Wstecz (inaczej Wstecz od razu schodzi do pulpitu).
 *  - `setPushHandler` / `setPushEnabled` – powiadomienia push UnifiedPush ([PushBridge], `app/src/push.rs`).
 *  - `setTapHandler` – kanał rdzenia dla dotknięć powiadomień o wiadomościach: identyfikator powiadomienia
 *    (`NotificationId` w intencji wtyczki powiadomień Tauri) wraca do rdzenia, który otwiera rozmowę.
 *  - `showMessage` / `cancelMessage` / `messageNotice` / `setMessageHandler` – powiadomienia o wiadomościach
 *    z odpowiedzią i „Oznacz jako przeczytane” ([MessageNotifier]); akcje wracają kanałem do rdzenia.
 *  - `showCall` / `cancelCall` – powiadomienie o przychodzącej rozmowie z „Odbierz” i „Odrzuć” ([CallNotifier]);
 *    „Odbierz” otwiera aktywność z [CallNotifier.EXTRA_ANSWER], a odebranie idzie kanałem akcji do rdzenia.
 */
@InvokeArg
class BackArgs {
  var enabled: Boolean = true
}

/** Kolory pasów pod paskiem stanu i nawigacji (0xRRGGBB); `reset` – wygląd motywu aktywności. */
@InvokeArg
class BarColorsArgs {
  var top: Int = 0
  var bottom: Int = 0
  var reset: Boolean = false
}

/** Obiekt JSON: polski tekst → tekst w języku programu ([Texts]). */
@InvokeArg
class TextsArgs {
  var texts: String = "{}"
}

@InvokeArg
class WriteContentArgs {
  var uri: String = ""
  var text: String = ""
}

@InvokeArg
class ReadContentArgs {
  var uri: String = ""
  var max: Int = 0
}

@InvokeArg
class FileArgs {
  /** Ścieżka pliku w katalogu danych programu albo adres `content://` (tylko `openFile`). */
  var target: String = ""
  var name: String = ""
}

@InvokeArg
class TapHandlerArgs {
  lateinit var handler: Channel
}

@InvokeArg
class PushHandlerArgs {
  lateinit var handler: Channel
}

@InvokeArg
class PushEnabledArgs {
  var enabled: Boolean = false
}

@InvokeArg
class MessageArgs {
  /** Identyfikator powiadomienia rozmowy (rdzeń, od 1000). */
  var id: Int = 0
  var title: String? = null
  var sender: String? = null
  var text: String? = null
  /** Plik awatara w katalogu danych programu (pusty – bez awatara). */
  var avatar: String? = null
  var room: Boolean = false
  /** Treść na zablokowanym ekranie (Ustawienia → Powiadomienia). */
  var showContent: Boolean = true
}

@InvokeArg
class CallArgs {
  var name: String? = null
  var video: Boolean = false
  /** Plik awatara dzwoniącego w katalogu danych programu (pusty – bez awatara). */
  var avatar: String? = null
}

@InvokeArg
class MessageIdArgs {
  var id: Int = 0
  var text: String? = null
}

@TauriPlugin
class ConnectionPlugin(private val activity: Activity) : Plugin(activity) {
  @Volatile private var lastBatteryRequest = 0L
  private var tapChannel: Channel? = null
  /** Dotknięcie sprzed ustawienia kanału (start aktywności z powiadomienia). */
  private var pendingTap: Int? = null

  /**
   * Bieżąca aktywność: Tauri tworzy plugin raz, z pierwszą aktywnością, i po jej odtworzeniu (zmiana czcionki
   * albo skali ekranu) zostawia w [activity] starą, zniszczoną – okna systemu otwiera się z bieżącej.
   */
  private val act: Activity
    get() = MainActivity.current() ?: activity

  override fun load(webView: WebView) {
    super.load(webView)
    activity.intent?.let { onTap(it); onShare(it); onOpenFile(it); onCallAnswer(it) }
  }

  override fun onNewIntent(intent: Intent) {
    onTap(intent)
    onShare(intent)
    onOpenFile(intent)
    onCallAnswer(intent)
  }

  /**
   * „Odbierz” z powiadomienia o rozmowie: odebranie do rdzenia (kanał akcji powiadomień). Znacznik zdejmowany
   * z intencji – odtworzona aktywność nie odbiera drugi raz. Bez kanału (rdzeń jeszcze nie gotowy) ekran
   * przychodzącej rozmowy i tak jest w oknie głównym.
   */
  private fun onCallAnswer(intent: Intent) {
    if (!intent.getBooleanExtra(CallNotifier.EXTRA_ANSWER, false)) return
    intent.removeExtra(CallNotifier.EXTRA_ANSWER)
    CallNotifier.cancel(act)
    MessageNotifier.send("call-answer", 0, null)
  }

  private var shareChannel: Channel? = null
  /** Udostępnienie sprzed ustawienia kanału (start aktywności z „Udostępnij”). */
  private var pendingShare: JSObject? = null

  /**
   * „Udostępnij do Hejki” (`ACTION_SEND`, `ACTION_SEND_MULTIPLE`): tekst i adresy `content://` plików do rdzenia
   * (`share.rs` sprawdza je i czyta pliki przez `readContent`). Intencja jest czyszczona – obrót ekranu nie
   * udostępnia drugi raz.
   */
  private fun onShare(intent: Intent) {
    if (intent.action != Intent.ACTION_SEND && intent.action != Intent.ACTION_SEND_MULTIPLE) return
    val ev = JSObject()
    intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.let { ev.put("text", it.toString().take(70000)) }
    val uris = org.json.JSONArray()
    @Suppress("DEPRECATION")
    if (intent.action == Intent.ACTION_SEND) {
      (intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM))?.let { uris.put(it.toString()) }
    } else {
      intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)?.take(10)?.forEach { uris.put(it.toString()) }
    }
    ev.put("uris", uris)
    sendShare(intent, ev)
  }

  /** Plik otwarty w menedżerze plików (`ACTION_VIEW`, `.hjk`): sam adres – sprawdza go i czyta rdzeń. */
  private fun onOpenFile(intent: Intent) {
    if (intent.action != Intent.ACTION_VIEW || intent.data?.scheme != "content") return
    val ev = JSObject()
    ev.put("open", intent.data.toString())
    sendShare(intent, ev)
  }

  private fun sendShare(intent: Intent, ev: JSObject) {
    intent.action = Intent.ACTION_MAIN
    val ch = shareChannel
    if (ch == null) pendingShare = ev else ch.send(ev)
  }

  @Command
  fun setShareHandler(invoke: Invoke) {
    val args = invoke.parseArgs(TapHandlerArgs::class.java)
    shareChannel = args.handler
    pendingShare?.let { args.handler.send(it) }
    pendingShare = null
    invoke.resolve()
  }

  /** Intencja z powiadomienia wtyczki `tauri-plugin-notification` – jej identyfikator do rdzenia. */
  private fun onTap(intent: Intent) {
    if (intent.action != Intent.ACTION_MAIN) return
    val id = intent.getIntExtra("NotificationId", Int.MIN_VALUE)
    if (id == Int.MIN_VALUE) return
    // Bez usuwania danych z intencji – czyta je też wtyczka powiadomień (zamyka powiadomienie); powtórka
    // tej samej intencji niczego nie otwiera drugi raz (rdzeń zapomina identyfikator po użyciu).
    // Powiadomienie rozmowy znika po dotknięciu – jego wiersze też.
    if (id >= 1000) MessageNotifier.cancel(act, id)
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

  /**
   * Powiadomienia push (UnifiedPush, [PushBridge]): kanał rdzenia dla adresu od dystrybutora i obudzeń;
   * `setPushEnabled` – bramka w ustawieniach: rejestracja w dystrybutorze albo wyrejestrowanie.
   */
  @Command
  fun setPushHandler(invoke: Invoke) {
    val args = invoke.parseArgs(PushHandlerArgs::class.java)
    PushBridge.attach(act.applicationContext, args.handler)
    invoke.resolve()
  }

  @Command
  fun setPushEnabled(invoke: Invoke) {
    val args = invoke.parseArgs(PushEnabledArgs::class.java)
    PushBridge.setEnabled(act.applicationContext, args.enabled)
    invoke.resolve()
  }

  @Command
  fun setMessageHandler(invoke: Invoke) {
    val args = invoke.parseArgs(TapHandlerArgs::class.java)
    MessageNotifier.attach(args.handler)
    invoke.resolve()
  }

  @Command
  fun showMessage(invoke: Invoke) {
    val args = invoke.parseArgs(MessageArgs::class.java)
    if (args.id < 1000) {
      invoke.reject(Texts.of(act, "nieprawidłowy identyfikator powiadomienia"))
      return
    }
    val ret = JSObject()
    ret.put(
      "shown",
      MessageNotifier.show(act, args.id, args.title, args.sender, args.text, args.avatar, args.room, args.showContent)
    )
    invoke.resolve(ret)
  }

  @Command
  fun showCall(invoke: Invoke) {
    val args = invoke.parseArgs(CallArgs::class.java)
    CallNotifier.show(act, args.name, args.video, args.avatar)
    invoke.resolve()
  }

  @Command
  fun setCallScreen(invoke: Invoke) {
    MainActivity.setCallOnLockScreen(invoke.parseArgs(PushEnabledArgs::class.java).enabled)
    invoke.resolve()
  }

  @Command
  fun cancelCall(invoke: Invoke) {
    CallNotifier.cancel(act)
    invoke.resolve()
  }

  @Command
  fun cancelMessage(invoke: Invoke) {
    val args = invoke.parseArgs(MessageIdArgs::class.java)
    if (args.id >= 1000) MessageNotifier.cancel(act, args.id)
    invoke.resolve()
  }

  @Command
  fun messageNotice(invoke: Invoke) {
    val args = invoke.parseArgs(MessageIdArgs::class.java)
    if (args.id >= 1000 && !args.text.isNullOrBlank()) MessageNotifier.notice(act, args.id, args.text!!)
    invoke.resolve()
  }

  /** Okno ma co zamknąć systemowym Wstecz (`MainActivity.setBackEnabled`). */
  @Command
  fun setBackEnabled(invoke: Invoke) {
    val args = invoke.parseArgs(BackArgs::class.java)
    MainActivity.setBackEnabled(args.enabled)
    invoke.resolve()
  }

  /** Kolory pod paskami systemu zgodne z widokiem (nowy interfejs telefonu, etap 12d M3.9). */
  @Command
  fun setBarColors(invoke: Invoke) {
    val args = invoke.parseArgs(BarColorsArgs::class.java)
    MainActivity.current()?.let { a ->
      a.runOnUiThread { if (args.reset) a.resetBarColors() else a.setBarColors(args.top, args.bottom) }
    }
    invoke.resolve()
  }

  @Command
  fun setConnected(invoke: Invoke) {
    val args = invoke.parseArgs(ConnectedArgs::class.java)
    MainActivity.setConnectionWanted(act, args.connected, args.text)
    LanLock.set(act, args.lan)
    invoke.resolve()
  }

  @Command
  fun setTexts(invoke: Invoke) {
    Texts.set(act, invoke.parseArgs(TextsArgs::class.java).texts)
    invoke.resolve()
  }

  @Command
  fun writeContent(invoke: Invoke) {
    val args = invoke.parseArgs(WriteContentArgs::class.java)
    val uri = Uri.parse(args.uri)
    if (uri.scheme != "content") {
      invoke.reject(Texts.of(act, "nieprawidłowe miejsce zapisu"))
      return
    }
    try {
      // "wt" – nadpisanie od początku (bez resztek dłuższego pliku).
      val out = act.contentResolver.openOutputStream(uri, "wt")
      if (out == null) {
        invoke.reject(Texts.of(act, "system nie otworzył pliku do zapisu"))
        return
      }
      out.use { it.write(args.text.toByteArray(Charsets.UTF_8)) }
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }

  @Command
  fun readContent(invoke: Invoke) {
    val args = invoke.parseArgs(ReadContentArgs::class.java)
    val uri = Uri.parse(args.uri)
    if (uri.scheme != "content" || args.max <= 0) {
      invoke.reject(Texts.of(act, "nieprawidłowy plik"))
      return
    }
    try {
      val input = act.contentResolver.openInputStream(uri)
      if (input == null) {
        invoke.reject(Texts.of(act, "system nie otworzył pliku"))
        return
      }
      val out = java.io.ByteArrayOutputStream()
      val buf = ByteArray(64 * 1024)
      input.use {
        while (true) {
          val n = it.read(buf)
          if (n < 0) break
          if (out.size() + n > args.max) {
            invoke.reject(Texts.of(act, "plik jest za duży"))
            return
          }
          out.write(buf, 0, n)
        }
      }
      var name = ""
      act.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { c -> if (c.moveToFirst()) name = c.getString(0) ?: "" }
      val ret = JSObject()
      ret.put("name", name)
      ret.put("data", android.util.Base64.encodeToString(out.toByteArray(), android.util.Base64.NO_WRAP))
      invoke.resolve(ret)
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }

  /** Plik programu: tylko wewnątrz katalogu danych (rdzeń podaje własne ścieżki – druga linia obrony). */
  private fun ownFile(path: String): File? {
    val base = File(act.applicationInfo.dataDir).canonicalPath + File.separator
    val f = File(path)
    return if (f.isFile && f.canonicalPath.startsWith(base)) f else null
  }

  private fun mimeOf(name: String): String =
    MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
      ?: "application/octet-stream"

  @Command
  fun publishDownload(invoke: Invoke) {
    val args = invoke.parseArgs(FileArgs::class.java)
    val src = ownFile(args.target)
    if (src == null) {
      invoke.reject(Texts.of(act, "nie ma takiego pliku"))
      return
    }
    val ret = JSObject()
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
      ret.put("uri", "") // Android 7–9: Pobrane wymagają uprawnienia – plik zostaje w programie
      invoke.resolve(ret)
      return
    }
    val resolver = act.contentResolver
    val values = ContentValues().apply {
      put(MediaStore.MediaColumns.DISPLAY_NAME, args.name.ifEmpty { src.name })
      put(MediaStore.MediaColumns.MIME_TYPE, mimeOf(args.name.ifEmpty { src.name }))
      put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Hejka IM")
      put(MediaStore.MediaColumns.IS_PENDING, 1)
    }
    val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
    if (uri == null) {
      invoke.reject(Texts.of(act, "system nie utworzył pliku w Pobranych"))
      return
    }
    try {
      val out = resolver.openOutputStream(uri, "w") ?: throw IllegalStateException(Texts.of(act, "system nie otworzył pliku do zapisu"))
      out.use { o -> src.inputStream().use { it.copyTo(o) } }
      values.clear()
      values.put(MediaStore.MediaColumns.IS_PENDING, 0)
      resolver.update(uri, values, null, null)
      src.delete()
      ret.put("uri", uri.toString())
      invoke.resolve(ret)
    } catch (e: Exception) {
      resolver.delete(uri, null, null)
      invoke.reject(e.message ?: e.toString())
    }
  }

  @Command
  fun openFile(invoke: Invoke) {
    val args = invoke.parseArgs(FileArgs::class.java)
    try {
      val uri: Uri
      val mime: String
      if (args.target.startsWith("content://")) {
        uri = Uri.parse(args.target)
        mime = act.contentResolver.getType(uri) ?: mimeOf(args.name)
      } else {
        val src = ownFile(args.target)
        if (src == null) {
          invoke.reject(Texts.of(act, "nie ma takiego pliku"))
          return
        }
        // Katalog danych nie jest udostępniany – kopia w cache (ścieżka „cache-path” FileProvidera).
        val dir = File(act.cacheDir, "open").apply { mkdirs() }
        val copy = File(dir, src.name)
        src.copyTo(copy, overwrite = true)
        uri = FileProvider.getUriForFile(act, act.packageName + ".fileprovider", copy)
        mime = mimeOf(src.name)
      }
      val intent = Intent(Intent.ACTION_VIEW).setDataAndType(uri, mime)
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
      act.startActivity(intent)
      invoke.resolve()
    } catch (e: ActivityNotFoundException) {
      invoke.reject(Texts.of(act, "brak programu, który otworzy ten plik"))
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }

  @Command
  fun openDownloads(invoke: Invoke) {
    try {
      act.startActivity(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
      invoke.resolve()
    } catch (e: ActivityNotFoundException) {
      invoke.reject(Texts.of(act, "brak programu do przeglądania Pobranych"))
    }
  }

  /** Kolory Material You motywu jasnego i ciemnego jako `#rrggbb`; przed Androidem 12 – pusto. */
  @Command
  fun systemColors(invoke: Invoke) {
    val ret = JSObject()
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      val colors = mapOf(
        "light_accent" to android.R.color.system_accent1_600,
        "light_bg" to android.R.color.system_neutral1_10,
        "light_bar" to android.R.color.system_neutral1_50,
        "light_fg" to android.R.color.system_neutral1_900,
        "light_border" to android.R.color.system_neutral2_200,
        "dark_accent" to android.R.color.system_accent1_200,
        "dark_bg" to android.R.color.system_neutral1_900,
        "dark_bar" to android.R.color.system_neutral1_800,
        "dark_fg" to android.R.color.system_neutral1_100,
        "dark_border" to android.R.color.system_neutral2_700,
      )
      for ((name, id) in colors) {
        ret.put(name, String.format(java.util.Locale.ROOT, "#%06x", act.getColor(id) and 0xffffff))
      }
    }
    invoke.resolve(ret)
  }

  @Command
  fun batteryStatus(invoke: Invoke) {
    val ret = JSObject()
    ret.put("unrestricted", (act as? MainActivity)?.isIgnoringBatteryOptimizations() ?: true)
    invoke.resolve(ret)
  }

  @Command
  fun batteryRequest(invoke: Invoke) {
    val now = SystemClock.elapsedRealtime()
    if (now - lastBatteryRequest >= 3000) {
      lastBatteryRequest = now
      act.runOnUiThread { (act as? MainActivity)?.requestIgnoreBatteryOptimizations() }
    }
    invoke.resolve()
  }
}
