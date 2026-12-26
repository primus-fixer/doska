#!/usr/bin/env bash
# Своя донастройка Android-проекта «Доски» — после общей из kit (название, иконки, разрешения сети, запрет копии
# Android и targetSdk делает `kit/scripts/android-patch.sh`): клавиатура не закрывает строку, в которой пишут, страница не
# заходит под часы, значки строки состояния видно в любой теме «Доски», а нажатие на виджет или уведомление открывает своё и
# тогда, когда «Доску» запустило оно само.
#
#   bash scripts/android-patch.sh <gen/android>
set -euo pipefail

PROJECT="${1:?путь к gen/android}"
MAIN="$PROJECT/app/src/main"
MANIFEST="$MAIN/AndroidManifest.xml"

# Страница занимает экран целиком, под строкой состояния и полосой навигации, а такое окно Android под клавиатуру сам не
# уменьшает. Уменьшаем мы: низ страницы встаёт на верхний край клавиатуры, и полочка с ручками остаётся под рукой.
# Android до 11 сообщает высоту клавиатуры только с adjustResize.
if ! grep -q 'android:windowSoftInputMode' "$MANIFEST"; then
  sed -i '0,/<activity/s//<activity\n            android:windowSoftInputMode="adjustResize"/' "$MANIFEST"
fi

# Короткая вибрация, когда дело подняли пальцем.
if ! grep -q 'android.permission.VIBRATE' "$MANIFEST"; then
  sed -i 's#<application#<uses-permission android:name="android.permission.VIBRATE" />\n    <application#' "$MANIFEST"
fi

ACTIVITY=$(find "$MAIN" -name MainActivity.kt | head -1)
[ -n "$ACTIVITY" ] || { echo "Нет MainActivity.kt — это не проект tauri android init"; exit 1; }
if ! grep -q 'WindowInsetsCompat' "$ACTIVITY"; then
  PACKAGE=$(grep -m1 '^package ' "$ACTIVITY")
  {
    echo "$PACKAGE"
    cat <<'KT'

import android.content.Intent
import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.graphics.Insets
import androidx.core.view.DisplayCutoutCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // Android закрывал процесс и теперь возвращает окно: нажатие, которое когда-то его открыло, уже старое.
    if (savedInstanceState != null) intent = Intent(Intent.ACTION_MAIN)
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    ViewCompat.setOnApplyWindowInsetsListener(findViewById(android.R.id.content)) { view, insets ->
      val keyboard = insets.getInsets(WindowInsetsCompat.Type.ime()).bottom
      view.setPadding(0, 0, 0, keyboard)
      val left = WindowInsetsCompat.Builder(insets)
      // Место под клавиатуру и полосу навигации уже отдано — странице о них не говорим, иначе отступ выйдет двойным.
      if (keyboard > 0) left.setInsets(WindowInsetsCompat.Type.ime(), Insets.NONE).setInsets(WindowInsetsCompat.Type.navigationBars(), Insets.NONE)
      // Старые WebView рассказывают странице только о вырезе камеры, и на телефоне без выреза она заходила под часы. Поэтому
      // строку состояния и полосу навигации называем им вырезом; новым это то же самое, что они знают и так.
      val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout())
      val safe = Insets.of(bars.left, bars.top, bars.right, if (keyboard > 0) 0 else bars.bottom)
      left.setDisplayCutout(DisplayCutoutCompat(safe, null, null, null, null, Insets.NONE)).build()
    }
  }

  /** Новое нажатие приходит раньше, чем появятся плагины, если процесс запустило оно: они заберут его из окна (DayPlugin). */
  override fun onNewIntent(intent: Intent) {
    setIntent(intent)
    super.onNewIntent(intent)
  }

  override fun onWebViewCreate(webView: WebView) {
    super.onWebViewCreate(webView)
    webView.addJavascriptInterface(Bars(), "DoskaBars")
  }

  /** Тёмные или светлые значки строки состояния и полосы навигации. Система знает только свою тему, а у «Доски» она своя:
   *  на зелёной доске тёмных часов не видно. Зовёт страница (app/src/fit.ts). */
  inner class Bars {
    @JavascriptInterface
    fun set(darkOnTop: Boolean, darkBelow: Boolean) = runOnUiThread {
      WindowCompat.getInsetsController(window, window.decorView).apply {
        isAppearanceLightStatusBars = darkOnTop
        isAppearanceLightNavigationBars = darkBelow
      }
    }
  }
}
KT
  } > "$ACTIVITY.new"
  mv "$ACTIVITY.new" "$ACTIVITY"
fi

echo "Android-проект донастроен (своё у «Доски»):"
grep -E "windowSoftInputMode|uses-permission|targetSdk|minSdk" -r "$MANIFEST" "$PROJECT/app/build.gradle.kts" 2>/dev/null || true
cat "$ACTIVITY"
