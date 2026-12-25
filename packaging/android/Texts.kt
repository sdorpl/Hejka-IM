package pl.hejka.im

import android.app.NotificationManager
import android.content.Context
import android.os.Build
import org.json.JSONObject

/**
 * Teksty programu w języku z Ustawień. Kluczem jest polski tekst, jak w reszcie programu (`docs/TLUMACZENIA.md`).
 * Tłumaczenia podaje rdzeń przy starcie (`setTexts`, `app/src/android_texts.rs`), a tu zostają zapisane, bo usługi
 * i odbiorniki (push, akcje powiadomień) działają też bez rdzenia. Bez zapisu albo wpisu – tekst polski.
 *
 * Klucz musi być napisem w cudzysłowie w wywołaniu `Texts.of(…)` – test `kotlin_texts_match_the_list` porównuje
 * wywołania z listą w rdzeniu.
 */
object Texts {
  private const val PREFS = "hejka_texts"
  private const val KEY = "texts"

  @Volatile private var loaded: Map<String, String>? = null

  private fun parse(json: String?): Map<String, String> = try {
    val o = JSONObject(json ?: "{}")
    o.keys().asSequence().associateWith { o.getString(it) }
  } catch (_: Exception) {
    emptyMap()
  }

  fun of(context: Context, polish: String): String {
    val texts = loaded ?: parse(
      context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, null)
    ).also { loaded = it }
    return texts[polish]?.takeIf { it.isNotBlank() } ?: polish
  }

  /** Nowy zestaw z rdzenia (pusty – polski); po zmianie poprawia też nazwy istniejących kanałów powiadomień. */
  fun set(context: Context, json: String) {
    val app = context.applicationContext
    val texts = parse(json)
    val prefs = app.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    if (texts == parse(prefs.getString(KEY, null))) {
      loaded = texts
      return
    }
    prefs.edit().putString(KEY, JSONObject(texts).toString()).apply()
    loaded = texts
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    val nm = app.getSystemService(NotificationManager::class.java)
    for ((id, name, description) in listOf(
      CallNotifier.channelTexts(app),
      ConnectionService.channelTexts(app),
      MessageNotifier.channelTexts(app),
      PushBridge.channelTexts(app),
    )) {
      // Kanał o tym samym identyfikatorze zmienia tylko nazwę i opis – ustawienia użytkownika zostają.
      val channel = nm.getNotificationChannel(id) ?: continue
      channel.name = name
      if (description != null) channel.description = description
      nm.createNotificationChannel(channel)
    }
  }
}
