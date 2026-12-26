package io.github.primusfixer.doska.day

import android.Manifest
import android.app.Activity
import android.appwidget.AppWidgetManager
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.pm.ShortcutInfo
import android.content.pm.ShortcutManager
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.webkit.WebView
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import io.github.primusfixer.kit.bg.Alarms

@InvokeArg
class RefreshArgs {
    var why: String = "edit"
}

@InvokeArg
class WatchArgs {
    lateinit var handler: Channel
}

@InvokeArg
class AskArgs {
    var insist: Boolean = false
}

@InvokeArg
class NameArgs {
    lateinit var name: String
}

/** Связь окна «Доски» с тем, что работает без окна: перерисовать виджеты, разрешения, что открыть по нажатию. */
@TauriPlugin(permissions = [Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notices")])
class DayPlugin(private val activity: Activity) : Plugin(activity) {
    /** Страница, которую просили открыть, пока экран её не забрал. */
    private var opened: JSObject? = null
    /** Нажатие, которое уже взяли: одно и то же приходит и в `onNewIntent`, и вместе с окном. */
    private var taken: Intent? = null
    private var channel: Channel? = null

    /** Процесс без окна сделал отметку или записал дело. */
    private val changed = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = tell("changed")
    }

    override fun load(webView: WebView) {
        super.load(webView)
        ContextCompat.registerReceiver(activity.applicationContext, changed, IntentFilter(Day.CHANGED), ContextCompat.RECEIVER_NOT_EXPORTED)
        shortcuts()
        // «Доску» запустило само нажатие: её окно уже показано, а этот код появился только сейчас — и `onNewIntent`, и `onResume`
        // прошли без него.
        asked(activity)
    }

    private fun tell(event: String) {
        channel?.send(JSObject().apply { put("event", event) })
    }

    override fun onNewIntent(intent: Intent) = take(intent)

    /** Окно могли закрыть и открыть заново нажатием на виджет: тогда просьба — в нём самом, а не в `onNewIntent`. */
    override fun onResume(activity: AppCompatActivity) = asked(activity)

    private fun asked(activity: Activity) {
        take(activity.intent)
        // Повернули телефон или вернулись из недавних — второй раз по тому же нажатию не открывать.
        if (activity.intent?.action == Go.OPEN) activity.intent = Intent(Intent.ACTION_MAIN)
    }

    private fun take(intent: Intent?) {
        if (intent === taken || intent?.action != Go.OPEN || intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return
        taken = intent
        opened = JSObject().apply {
            put("day", intent.getStringExtra("day") ?: "")
            put("what", intent.getStringExtra("what") ?: "")
        }
        tell("opened")
    }

    /** Долгое нажатие на значок «Доски». */
    private fun shortcuts() {
        if (Build.VERSION.SDK_INT < 25) return
        fun one(id: String, name: Int, icon: Int, go: Intent) =
            ShortcutInfo.Builder(activity, id).setShortLabel(activity.getString(name)).setIcon(Icon.createWithResource(activity, icon)).setIntent(go).build()
        try {
            activity.getSystemService(ShortcutManager::class.java)?.dynamicShortcuts = listOf(
                one("new", R.string.doska_new, R.drawable.doska_sc_new, Go.writeIntent(activity)),
                one("week", R.string.doska_week, R.drawable.doska_sc_week, Go.openIntent(activity, "", "week")),
                one("sets", R.string.doska_sets, R.drawable.doska_sc_sets, Go.openIntent(activity, "", "sets")),
            )
        } catch (e: RuntimeException) {
            // Главный экран их не показывает — «Доска» работает и без них.
        }
    }

    /** Записи или вид поменялись: пусть процесс без окна всё пересчитает. */
    @Command
    fun refresh(invoke: Invoke) {
        val why = invoke.parseArgs(RefreshArgs::class.java).why
        activity.sendBroadcast(Intent(activity, DayReceiver::class.java).setAction(Day.TICK).putExtra("why", why).addFlags(Intent.FLAG_RECEIVER_FOREGROUND))
        invoke.resolve()
    }

    /** Куда сообщать: просят открыть страницу (`opened`) или записи поменяли без окна (`changed`). */
    @Command
    fun watch(invoke: Invoke) {
        channel = invoke.parseArgs(WatchArgs::class.java).handler
        invoke.resolve()
    }

    @Command
    fun opened(invoke: Invoke) {
        invoke.resolve(opened ?: JSObject())
        opened = null
    }

    @Command
    fun status(invoke: Invoke) {
        val power = activity.getSystemService(PowerManager::class.java)
        invoke.resolve(JSObject().apply {
            put("allowed", Notices.allowed(activity))
            put("exact", Alarms.exact(activity))
            put("free", power.isIgnoringBatteryOptimizations(activity.packageName))
            put("maker", Build.MANUFACTURER)
            put("pins", Build.VERSION.SDK_INT >= 26 && AppWidgetManager.getInstance(activity)?.isRequestPinAppWidgetSupported == true)
            put("widgets", JSArray.from(Widgets.placed(activity).toTypedArray()))
        })
    }

    /** Разрешить уведомления: спросить; `insist` — а если телефон больше не спрашивает, открыть его настройки. */
    @Command
    fun ask(invoke: Invoke) {
        insist = invoke.parseArgs(AskArgs::class.java).insist
        Notices.channels(activity)
        if (Notices.allowed(activity)) return invoke.resolve()
        if (Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(activity, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            asking = System.currentTimeMillis()
            return requestPermissionForAlias("notices", invoke, "asked")
        }
        if (insist) settings("notices")
        invoke.resolve()
    }

    private var asking = 0L
    private var insist = false

    @PermissionCallback
    fun asked(invoke: Invoke) {
        // Ответ пришёл мгновенно, без вопроса: человек уже отказывал, и спрашивать телефон больше не будет.
        if (insist && !Notices.allowed(activity) && System.currentTimeMillis() - asking < 400) settings("notices")
        invoke.resolve()
    }

    @Command
    fun settings(invoke: Invoke) {
        settings(invoke.parseArgs(NameArgs::class.java).name)
        invoke.resolve()
    }

    private fun settings(name: String) {
        val app = Uri.parse("package:" + activity.packageName)
        val details = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app)
        val intent = when {
            name == "notices" && Build.VERSION.SDK_INT >= 26 -> Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, activity.packageName)
            name == "exact" && Build.VERSION.SDK_INT >= 31 -> Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, app)
            name == "battery" -> Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
            else -> details
        }
        try {
            activity.startActivity(intent)
        } catch (e: RuntimeException) {
            activity.startActivity(details)
        }
    }

    /** Поставить виджет на главный экран: место спросит он сам. */
    @Command
    fun pin(invoke: Invoke) {
        val type = Widgets.ALL[invoke.parseArgs(NameArgs::class.java).name]
        val manager = AppWidgetManager.getInstance(activity)
        if (type == null || Build.VERSION.SDK_INT < 26 || manager == null || !manager.isRequestPinAppWidgetSupported) {
            return invoke.reject("Поставьте виджет сами: подержите пустое место на главном экране и выберите «Виджеты»")
        }
        manager.requestPinAppWidget(ComponentName(activity, type), null, null)
        invoke.resolve()
    }
}
