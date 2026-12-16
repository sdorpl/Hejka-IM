# Hejka IM: reguły R8 dla wydania (kopiowane przez tools/build-android.sh).
# Tauri woła metody aktywności i wtyczek przez JNI (np. getPluginManager na
# MainActivity) – R8 nie widzi tych wywołań i usuwa je, a program pada na starcie
# (NoSuchMethodError, wydanie 0.8.7). Zachowujemy własne klasy i klasy Tauri.
-keep class pl.hejka.im.** { *; }
-keep class app.tauri.** { *; }
-keep class org.unifiedpush.** { *; }
