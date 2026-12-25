package io.github.primusfixer.doska.day

import android.content.Context
import android.content.Intent
import io.github.primusfixer.kit.bg.Alarms
import io.github.primusfixer.kit.bg.Bg
import org.json.JSONArray
import org.json.JSONObject
import java.util.TimeZone

/**
 * «Доска» без окна: спросить у Rust, что показать, — и показать. Считает всё ядро (`doska_core::remind` и `glance`), здесь —
 * уведомления, виджеты и будильники Android.
 */
object Day {
    const val TICK = "io.github.primusfixer.doska.TICK"
    /** Записи поменяли без окна: если оно открыто, пусть перечитает. */
    const val CHANGED = "io.github.primusfixer.doska.CHANGED"
    private const val PREFS = "doska_day"
    /** Сколько ближайших напоминаний держать будильниками: сработает любой из них — остальные ставятся заново. */
    private const val ALARMS = 8
    /** Будильник виджетов: телефон ради него не просыпается. */
    private const val SOFT = 100

    /** Который час — и всё, что к нему относится. `why`: `time`, `edit`, `clock`. */
    fun refresh(context: Context, why: String) {
        ask(context, "tick", JSONObject().put("why", why))?.let { show(context, it) }
    }

    /** Спросить Rust: к вопросу добавляется пояс телефона и какие виджеты стоят. */
    fun ask(context: Context, what: String, args: JSONObject): JSONObject? =
        Bg.call(context, what, args.put("zone", TimeZone.getDefault().id).put("widgets", JSONArray(Widgets.placed(context))))

    /** Кнопка, знак в виджете или новое дело: спросить, показать и сказать окну. */
    fun change(context: Context, what: String, args: JSONObject): JSONObject? {
        val answer = ask(context, what, args) ?: return null
        show(context, answer)
        context.sendBroadcast(Intent(CHANGED).setPackage(context.packageName))
        return answer
    }

    /** Показать ответ: уведомления, будильники, виджеты. */
    private fun show(context: Context, answer: JSONObject) {
        answer.optJSONObject("tick")?.let { tick ->
            Notices.drop(context, tick.optJSONArray("drop"))
            Notices.show(context, tick.optJSONArray("show"))
            wake(context, tick.optJSONArray("wake") ?: JSONArray(), answer.optJSONObject("glance")?.optLong("until") ?: 0)
        }
        answer.optJSONObject("said")?.let { Notices.said(context, it) }
        val style = answer.optJSONObject("style")
        if (style != null) keep(context, style)
        val glance = answer.optJSONObject("glance")
        if (glance != null) Widgets.update(context, style(context), glance)
    }

    private fun wake(context: Context, times: JSONArray, soft: Long) {
        val intent = Intent(context, DayReceiver::class.java).setAction(TICK)
        for (i in 0 until ALARMS) Alarms.set(context, i, intent, if (i < times.length()) times.getLong(i) * 1000 else null, true)
        // Полночь и «через 35 мин» никого не будят: виджет обновится, когда телефон возьмут в руки.
        Alarms.set(context, SOFT, intent, if (soft > 0) soft * 1000 else null, false)
    }

    /** Оформление хранится и здесь: окошко быстрого ввода открывается сразу, не дожидаясь базы. */
    private fun keep(context: Context, style: JSONObject) {
        val text = style.toString()
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        if (prefs.getString("style", null) != text) prefs.edit().putString("style", text).apply()
    }

    fun style(context: Context): Style? = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("style", null)?.let {
        try {
            Style(JSONObject(it))
        } catch (e: Exception) {
            null
        }
    }

    /** Недописанное в окошке быстрого ввода: закрыли случайно — текст не пропал. */
    fun draft(context: Context): String = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("draft", "") ?: ""

    fun keepDraft(context: Context, text: String) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString("draft", text).apply()
}
