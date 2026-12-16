// Na podstawie AQQ-RS (packaging/android/ConnectionPlugin.kt), MIT.
package pl.hejka.im

import android.app.Activity
import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.SystemClock
import android.provider.MediaStore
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
}

/**
 * Plugin Tauri „hejka-connection”, wołany tylko z rdzenia w Ruście (`app/src/platform.rs`) – JS nie ma do
 * niego uprawnień (`app/capabilities/`), więc strony w ramkach widoków go nie wywołają.
 *  - `setConnected` – któreś konto łączy się albo jest połączone: [MainActivity] włącza usługę [ConnectionService];
 *    `text` – treść jej stałego powiadomienia (łączenie, ponawianie, połączono).
 *  - `batteryStatus` / `batteryRequest` – wyjątek od oszczędzania baterii (Ustawienia → Ogólne).
 *  - `writeContent` – zapis tekstu (UTF-8) do dokumentu `content://` wybranego w oknie „Zapisz jako” (eksport
 *    kontaktów); rdzeń sprawdza adres i rozmiar, tu – tylko schemat.
 *  - `readContent` – odczyt dokumentu `content://` wybranego w oknie „Otwórz” (plik dla wtyczki, `open-file`):
 *    nazwa i treść w base64, najwyżej `max` bajtów (dłuższy – odmowa).
 *  - `publishDownload` – odebrany plik z katalogu danych programu do systemowych Pobranych („Download/Hejka IM”,
 *    MediaStore, Android 10+ bez uprawnień); zwraca adres `content://`, na starszych – pusty (plik zostaje).
 *  - `openFile` – odebrany plik w programie systemu (`content://` z Pobranych albo plik programu przez kopię
 *    w `cache` i FileProvider); `openDownloads` – systemowe Pobrane („Folder odebranych”).
 *  - `setBackEnabled` – czy okno ma co zamknąć systemowym Wstecz (inaczej – podgląd powrotu do pulpitu).
 *  - `setPushHandler` / `setPushEnabled` – powiadomienia push UnifiedPush ([PushBridge], `app/src/push.rs`).
 *  - `setTapHandler` – kanał rdzenia dla dotknięć powiadomień o wiadomościach: identyfikator powiadomienia
 *    (`NotificationId` w intencji wtyczki powiadomień Tauri) wraca do rdzenia, który otwiera rozmowę.
 */
@InvokeArg
class BackArgs {
  var enabled: Boolean = true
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

@TauriPlugin
class ConnectionPlugin(private val activity: Activity) : Plugin(activity) {
  @Volatile private var lastBatteryRequest = 0L
  private var tapChannel: Channel? = null
  /** Dotknięcie sprzed ustawienia kanału (start aktywności z powiadomienia). */
  private var pendingTap: Int? = null

  override fun load(webView: WebView) {
    super.load(webView)
    activity.intent?.let { onTap(it); onShare(it) }
  }

  override fun onNewIntent(intent: Intent) {
    onTap(intent)
    onShare(intent)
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
    PushBridge.attach(activity.applicationContext, args.handler)
    invoke.resolve()
  }

  @Command
  fun setPushEnabled(invoke: Invoke) {
    val args = invoke.parseArgs(PushEnabledArgs::class.java)
    PushBridge.setEnabled(activity.applicationContext, args.enabled)
    invoke.resolve()
  }

  /** Okno ma co zamknąć systemowym Wstecz (`MainActivity.setBackEnabled`). */
  @Command
  fun setBackEnabled(invoke: Invoke) {
    val args = invoke.parseArgs(BackArgs::class.java)
    MainActivity.setBackEnabled(activity, args.enabled)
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
  fun readContent(invoke: Invoke) {
    val args = invoke.parseArgs(ReadContentArgs::class.java)
    val uri = Uri.parse(args.uri)
    if (uri.scheme != "content" || args.max <= 0) {
      invoke.reject("nieprawidłowy plik")
      return
    }
    try {
      val input = activity.contentResolver.openInputStream(uri)
      if (input == null) {
        invoke.reject("system nie otworzył pliku")
        return
      }
      val out = java.io.ByteArrayOutputStream()
      val buf = ByteArray(64 * 1024)
      input.use {
        while (true) {
          val n = it.read(buf)
          if (n < 0) break
          if (out.size() + n > args.max) {
            invoke.reject("plik jest za duży")
            return
          }
          out.write(buf, 0, n)
        }
      }
      var name = ""
      activity.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)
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
    val base = File(activity.applicationInfo.dataDir).canonicalPath + File.separator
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
      invoke.reject("nie ma takiego pliku")
      return
    }
    val ret = JSObject()
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
      ret.put("uri", "") // Android 7–9: Pobrane wymagają uprawnienia – plik zostaje w programie
      invoke.resolve(ret)
      return
    }
    val resolver = activity.contentResolver
    val values = ContentValues().apply {
      put(MediaStore.MediaColumns.DISPLAY_NAME, args.name.ifEmpty { src.name })
      put(MediaStore.MediaColumns.MIME_TYPE, mimeOf(args.name.ifEmpty { src.name }))
      put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Hejka IM")
      put(MediaStore.MediaColumns.IS_PENDING, 1)
    }
    val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
    if (uri == null) {
      invoke.reject("system nie utworzył pliku w Pobranych")
      return
    }
    try {
      val out = resolver.openOutputStream(uri, "w") ?: throw IllegalStateException("brak strumienia zapisu")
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
        mime = activity.contentResolver.getType(uri) ?: mimeOf(args.name)
      } else {
        val src = ownFile(args.target)
        if (src == null) {
          invoke.reject("nie ma takiego pliku")
          return
        }
        // Katalog danych nie jest udostępniany – kopia w cache (ścieżka „cache-path” FileProvidera).
        val dir = File(activity.cacheDir, "open").apply { mkdirs() }
        val copy = File(dir, src.name)
        src.copyTo(copy, overwrite = true)
        uri = FileProvider.getUriForFile(activity, activity.packageName + ".fileprovider", copy)
        mime = mimeOf(src.name)
      }
      val intent = Intent(Intent.ACTION_VIEW).setDataAndType(uri, mime)
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
      activity.startActivity(intent)
      invoke.resolve()
    } catch (e: ActivityNotFoundException) {
      invoke.reject("brak programu, który otworzy ten plik")
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }

  @Command
  fun openDownloads(invoke: Invoke) {
    try {
      activity.startActivity(Intent(DownloadManager.ACTION_VIEW_DOWNLOADS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
      invoke.resolve()
    } catch (e: ActivityNotFoundException) {
      invoke.reject("brak programu do przeglądania Pobranych")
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
