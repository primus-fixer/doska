package io.github.primusfixer.doska.day

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import io.github.primusfixer.kit.bg.Bg
import org.json.JSONArray
import org.json.JSONObject

/** Уведомления: напоминания с кнопками, утренняя сводка, вечерний итог и короткий ответ на кнопку. */
object Notices {
    private const val REMIND = "doska_remind"
    private const val SUMMARY = "doska_summary"
    private const val QUIET = "doska_quiet"
    /** Номер у всех один: различает их метка — номер строки. */
    private const val ID = 4753
    private const val SAID = "said"
    /** Ответ на кнопку исчезает сам. */
    private const val SAID_FOR = 8_000L

    fun channels(context: Context) {
        if (Build.VERSION.SDK_INT < 26) return
        val manager = context.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannels(
            listOf(
                NotificationChannel(REMIND, "Напоминания", NotificationManager.IMPORTANCE_HIGH).apply {
                    description = "О делах и событиях — в срок или заранее"
                    enableVibration(true)
                },
                NotificationChannel(SUMMARY, "Утром и вечером", NotificationManager.IMPORTANCE_DEFAULT).apply {
                    description = "Что на сегодня и что осталось"
                },
                NotificationChannel(QUIET, "Ответ на кнопку", NotificationManager.IMPORTANCE_LOW).apply {
                    description = "«Перенесено на завтра» с кнопкой «Вернуть»: на несколько секунд и без звука"
                    setShowBadge(false)
                },
            ),
        )
    }

    fun allowed(context: Context): Boolean = NotificationManagerCompat.from(context).areNotificationsEnabled()

    fun show(context: Context, list: JSONArray?) {
        for (i in 0 until (list?.length() ?: 0)) post(context, list!!.getJSONObject(i))
    }

    fun drop(context: Context, tags: JSONArray?) {
        val manager = NotificationManagerCompat.from(context)
        for (i in 0 until (tags?.length() ?: 0)) manager.cancel(tags!!.getString(i), ID)
    }

    /** Кнопку нажали — уведомление убирается сразу, не дожидаясь базы. */
    fun pressed(context: Context, act: String, id: String) {
        // Знак и клетка в виджете: уведомление, если оно было, уберёт ответ ядра.
        if (act == "toggle" || act == "habit") return
        val manager = NotificationManagerCompat.from(context)
        manager.cancel(if (act == "today_all") "morning" else if (act == "tomorrow_all") "evening" else id, ID)
        manager.cancel(SAID, ID)
    }

    /** Ответ на кнопку: «Перенесено на завтра» с «Вернуть» — или само уведомление, которое вернули. */
    fun said(context: Context, notice: JSONObject) = post(context, notice)

    private fun post(context: Context, n: JSONObject) {
        if (Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
        channels(context)
        val tag = n.text("tag")
        try {
            NotificationManagerCompat.from(context).notify(tag, ID, build(context, tag, n))
        } catch (e: Exception) {
            Log.w(Bg.TAG, "уведомление: $e")
        }
    }

    private fun build(context: Context, tag: String, n: JSONObject): Notification {
        val quiet = n.optBoolean("quiet")
        val summary = tag == "morning" || tag == "evening"
        val channel = if (tag == SAID) QUIET else if (summary) SUMMARY else REMIND
        val day = n.text("day")
        val text = n.text("text")
        // На заблокированном экране, если телефон скрывает содержание, — только на какое время.
        val cover = NotificationCompat.Builder(context, channel).setSmallIcon(R.drawable.doska_notify).setContentTitle(n.text("cover")).build()
        val out = NotificationCompat.Builder(context, channel)
            .setSmallIcon(R.drawable.doska_notify)
            .setColor(0xFF1F5F86.toInt())
            .setContentTitle(n.text("title"))
            .setCategory(if (summary || tag == SAID) NotificationCompat.CATEGORY_STATUS else NotificationCompat.CATEGORY_REMINDER)
            .setPriority(if (summary || quiet) NotificationCompat.PRIORITY_DEFAULT else NotificationCompat.PRIORITY_HIGH)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setPublicVersion(cover)
            .setWhen(n.optLong("at") * 1000)
            .setShowWhen(true)
            .setAutoCancel(true)
            .setSilent(quiet)
            .setContentIntent(Go.open(context, day))
        if (text.isNotEmpty()) out.setContentText(text).setStyle(NotificationCompat.BigTextStyle().bigText(text))
        if (tag == SAID) out.setTimeoutAfter(SAID_FOR)
        val buttons = n.optJSONArray("buttons") ?: JSONArray()
        for (i in 0 until buttons.length()) {
            val b = buttons.getJSONObject(i)
            val act = b.text("act")
            // «Разобрать» и «Итоги» открывают «Доску», остальное делается без неё.
            val go = when (act) {
                "sort" -> Go.open(context, day, "left")
                "stats_week", "stats_month" -> Go.open(context, day, act)
                else -> Go.act(context, act, tag)
            }
            out.addAction(NotificationCompat.Action.Builder(null, b.text("label"), go).build())
        }
        return out.build()
    }
}
