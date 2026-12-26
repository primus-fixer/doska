package io.github.primusfixer.doska.day

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.res.Configuration
import android.graphics.Bitmap
import android.os.Bundle
import android.util.Log
import android.view.View
import android.widget.RemoteViews
import io.github.primusfixer.kit.bg.Bg
import io.github.primusfixer.kit.bg.BgReceiver
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.floor
import kotlin.math.max

/** Виджет поставили, растянули или Android просит обновить: рисуются все сразу — данные у них общие. */
abstract class BoardWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = draw(context)

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) = draw(context)

    private fun draw(context: Context) {
        // После перезагрузки просят обновить все подряд: пока первый ещё ждёт очереди, остальные рисуются вместе с ним.
        if (waiting.getAndSet(true)) return
        BgReceiver.run(context, goAsync()) {
            waiting.set(false)
            if (Bg.ready(it)) Day.refresh(it, "edit") else Widgets.blank(it)
        }
    }

    private companion object {
        val waiting = AtomicBoolean()
    }
}

class DayWidget : BoardWidget()

class LineWidget : BoardWidget()

class DateWidget : BoardWidget()

class NextWidget : BoardWidget()

class WeekWidget : BoardWidget()

class HabitsWidget : BoardWidget()

/**
 * Шесть виджетов «Доски». Всё написанное — картинками ([Painter]), нажатия — поверх них. Светлая и тёмная картинки лежат
 * рядом: какую показать, решает сам главный экран, когда телефон меняет тему.
 */
object Widgets {
    /** Название — как у Rust и экрана настроек. */
    val ALL: Map<String, Class<out BoardWidget>> = mapOf(
        "day" to DayWidget::class.java,
        "line" to LineWidget::class.java,
        "date" to DateWidget::class.java,
        "next" to NextWidget::class.java,
        "week" to WeekWidget::class.java,
        "habits" to HabitsWidget::class.java,
    )

    private fun ids(context: Context, type: Class<out BoardWidget>): IntArray =
        AppWidgetManager.getInstance(context)?.getAppWidgetIds(ComponentName(context, type)) ?: IntArray(0)

    fun placed(context: Context): List<String> = ALL.filter { ids(context, it.value).isNotEmpty() }.keys.toList()

    /** «Доску» ещё не открывали: показывать нечего. */
    fun blank(context: Context) {
        val views = RemoteViews(context.packageName, R.layout.doska_blank)
        views.setOnClickPendingIntent(R.id.doska_blank, Go.open(context, ""))
        for (type in ALL.values) for (id in ids(context, type)) AppWidgetManager.getInstance(context).updateAppWidget(id, views)
    }

    fun update(context: Context, style: Style?, glance: JSONObject) {
        if (style == null) return blank(context)
        val manager = AppWidgetManager.getInstance(context) ?: return
        for ((name, type) in ALL) for (id in ids(context, type)) {
            val (w, h) = size(context, manager.getAppWidgetOptions(id), name)
            try {
                manager.updateAppWidget(id, draw(context, style, glance, name, w, h))
            } catch (e: Exception) {
                Log.w(Bg.TAG, "виджет $name: $e")
            }
        }
    }

    /** Размер в dp: у телефона, который держат прямо, — наименьшая ширина и наибольшая высота. */
    private fun size(context: Context, options: Bundle, name: String): Pair<Float, Float> {
        val tall = context.resources.configuration.orientation != Configuration.ORIENTATION_LANDSCAPE
        val w = options.getInt(if (tall) AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH else AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH)
        val h = options.getInt(if (tall) AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT else AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT)
        val usual = when (name) {
            "day" -> Pair(340f, 340f)
            "line" -> Pair(340f, 72f)
            "week", "habits" -> Pair(340f, 126f)
            else -> Pair(160f, 160f)
        }
        return Pair(if (w > 0) w.toFloat() else usual.first, if (h > 0) h.toFloat() else usual.second)
    }

    /** Виджет `name` размером `w` × `h` dp. */
    fun draw(context: Context, style: Style, glance: JSONObject, name: String, w: Float, h: Float): RemoteViews {
        val root = RemoteViews(context.packageName, R.layout.doska_root)
        val boxes = listOf(R.id.doska_any, R.id.doska_light, R.id.doska_dark)
        for (box in boxes) root.removeAllViews(box)
        val screen = context.resources.displayMetrics
        // Android держит в одном виджете картинок не больше чем на полтора экрана; запас — на всякий случай.
        val limit = screen.widthPixels.toLong() * screen.heightPixels * 5
        val light = if (style.mode == "dark") null else Page(context, style, style.light, w, h).also { it.fill(name, glance) }
        val dark = if (style.mode == "light") null else Page(context, style, style.dark, w, h).also { it.fill(name, glance) }
        if (light != null && dark != null && light.bytes + dark.bytes < limit) {
            root.addView(R.id.doska_light, light.views)
            root.addView(R.id.doska_dark, dark.views)
        } else {
            val night = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
            root.addView(R.id.doska_any, ((if (night) dark else light) ?: light ?: dark)!!.views)
        }
        return root
    }
}

/** Один виджет в одной теме. */
private class Page(private val context: Context, private val style: Style, private val tones: Tones, private val w: Float, private val h: Float) {
    private val paint = Painter(context, style, tones)
    lateinit var views: RemoteViews
        private set
    /** Сколько памяти занимают картинки: одинаковые считаются один раз. */
    var bytes = 0L
        private set
    private val counted = HashSet<Bitmap>()

    fun fill(name: String, glance: JSONObject) {
        when (name) {
            "day" -> day(glance)
            "line" -> line()
            "date" -> date(glance)
            "next" -> next(glance)
            "habits" -> habits(glance)
            else -> week(glance)
        }
    }

    private fun RemoteViews.image(id: Int, bitmap: Bitmap?) {
        if (bitmap == null) return setViewVisibility(id, View.GONE)
        if (counted.add(bitmap)) bytes += bitmap.allocationByteCount
        setViewVisibility(id, View.VISIBLE)
        setImageViewBitmap(id, bitmap)
    }

    /** Лист или доска: цвет, разводы от тряпки, рама. */
    private fun card(layout: Int): RemoteViews = RemoteViews(context.packageName, layout).also {
        it.setInt(R.id.doska_card, "setColorFilter", tones["bg"])
        it.setViewVisibility(R.id.doska_dust, if (style.byHand) View.VISIBLE else View.GONE)
        it.setViewVisibility(R.id.doska_edge, if (style.byHand) View.VISIBLE else View.GONE)
        it.setInt(R.id.doska_edge, "setColorFilter", tones["edge"])
        views = it
    }

    private fun day(g: JSONObject) {
        val v = card(R.layout.doska_day)
        val day = g.text("day")
        v.image(R.id.doska_title, paint.title(g.text("date"), g.text("sub"), w - 68))
        v.setContentDescription(R.id.doska_open, "${g.text("date")}, ${g.text("sub")}")
        v.setOnClickPendingIntent(R.id.doska_open, Go.open(context, day))
        v.image(R.id.doska_plus_art, paint.plus())
        v.setOnClickPendingIntent(R.id.doska_plus, Go.write(context))
        v.removeAllViews(R.id.doska_rows)
        val room = h - HEAD
        val fit = max(1, floor(room / Painter.STEP + 0.05f).toInt())
        val hidden = g.optBoolean("hidden")
        val lines = g.optJSONArray("lines")
        val all = if (hidden || lines == null) 0 else lines.length()
        // В маленьком виджете строка «ещё 5» дороже дела: сколько осталось, видно в заголовке.
        val shown = if (all > fit && fit > 3) fit - 1 else minOf(fit, all)
        // Одна картинка на все строки: в память виджета она попадёт один раз.
        val rule = paint.ruled(w + 24)
        val art = w - EDGE
        for (i in 0..fit) {
            val row = RemoteViews(context.packageName, R.layout.doska_row)
            row.image(R.id.doska_rule, rule)
            if (i < shown) {
                val line = lines!!.getJSONObject(i)
                val id = line.text("id")
                row.image(R.id.doska_art, paint.row(line, art))
                if (line.text("kind") == "task") {
                    row.setOnClickPendingIntent(R.id.doska_mark, Go.act(context, "toggle", id))
                    row.setContentDescription(R.id.doska_mark, (if (line.isNull("state")) "Отметить: " else "Снять отметку: ") + line.text("text"))
                } else {
                    row.setOnClickPendingIntent(R.id.doska_mark, Go.open(context, day))
                }
                row.setContentDescription(R.id.doska_text, line.text("said"))
            } else if (i == shown && all > shown && fit > 3) {
                val more = "ещё ${all - shown}"
                row.image(R.id.doska_art, paint.more(more))
                row.setContentDescription(R.id.doska_text, more)
            } else {
                row.setViewVisibility(R.id.doska_art, View.GONE)
            }
            row.setOnClickPendingIntent(R.id.doska_text, Go.open(context, day))
            v.addView(R.id.doska_rows, row)
        }
        val cover = "${g.text("cover")}. Текст скрыт PIN-кодом"
        v.image(R.id.doska_hidden, if (hidden) paint.hidden(cover, art) else null)
        v.setContentDescription(R.id.doska_hidden, cover)
    }

    private fun line() {
        val v = card(R.layout.doska_line)
        v.image(R.id.doska_hint, paint.hint("Новое дело…"))
        v.setContentDescription(R.id.doska_hint, "Новое дело")
        v.setOnClickPendingIntent(R.id.doska_hint, Go.write(context))
        for ((id, ink, name) in listOf(Triple(R.id.doska_own, "own", "личное"), Triple(R.id.doska_work, "work", "рабочее"))) {
            v.image(id, paint.pen(ink, name))
            v.setContentDescription(id, "Писать: $name")
            v.setOnClickPendingIntent(id, Go.write(context, ink))
        }
    }

    private fun date(g: JSONObject) {
        val v = card(R.layout.doska_date)
        v.image(R.id.doska_art, paint.date(g.text("month"), g.optInt("number").toString(), g.text("weekday"), g.text("left")))
        v.setContentDescription(R.id.doska_open, "${g.text("date")}, ${g.text("weekday")}, ${g.text("left")}")
        v.setOnClickPendingIntent(R.id.doska_open, Go.open(context, g.text("day")))
    }

    private fun next(g: JSONObject) {
        val v = card(R.layout.doska_next)
        val n = g.optJSONObject("next")
        val wide = w - 36
        val rows = max(1, floor((h - 28 - 56 - 22) / 27).toInt()).coerceAtMost(4)
        if (n == null) {
            v.image(R.id.doska_art, paint.next("", "Сегодня по времени больше ничего", "own", wide, 4))
            v.setViewVisibility(R.id.doska_wait, View.GONE)
            v.setContentDescription(R.id.doska_open, "Сегодня по времени больше ничего")
        } else {
            val text = if (g.optBoolean("hidden")) "одно дело" else n.text("text")
            v.image(R.id.doska_art, paint.next(n.text("time"), text, n.text("ink"), wide, rows))
            v.image(R.id.doska_wait, paint.wait(n.text("wait")))
            v.setContentDescription(R.id.doska_open, "Дальше: ${n.text("time")}, $text, ${n.text("wait")}")
        }
        v.setOnClickPendingIntent(R.id.doska_open, Go.open(context, g.text("day")))
    }

    private fun week(g: JSONObject) {
        // Есть место — дни крупнее, но событиям под ними должно остаться хотя бы две полосы.
        val tall = h >= TALL + 2 * LANE
        val v = card(if (tall) R.layout.doska_week_tall else R.layout.doska_week)
        v.removeAllViews(R.id.doska_days)
        val days = g.optJSONArray("week")
        for (i in 0 until (days?.length() ?: 0)) {
            val cell = days!!.getJSONObject(i)
            val one = RemoteViews(context.packageName, R.layout.doska_week_day)
            one.image(R.id.doska_art, paint.day(cell, tall))
            one.setContentDescription(R.id.doska_open, cell.text("said"))
            one.setOnClickPendingIntent(R.id.doska_open, Go.open(context, cell.text("day")))
            v.addView(R.id.doska_days, one)
        }
        val rows = floor((h - if (tall) TALL else LOW) / LANE).toInt()
        val lanes = g.optJSONArray("lanes")
        v.image(R.id.doska_lanes, if (rows > 0 && lanes != null) paint.lanes(lanes, w - 16, rows.coerceAtMost(4)) else null)
    }

    /**
     * Клетки сегодняшних привычек — подряд, имена целиком, как внизу страницы. Нажали — отмечена или прибавился шаг; всё, что
     * мимо, открывает сетку месяца. Не поместились — в конце «ещё 3».
     */
    private fun habits(g: JSONObject) {
        val v = card(R.layout.doska_habits)
        val open = Go.open(context, g.text("day"), "habits")
        val sub = g.text("habits_sub")
        val hidden = g.optBoolean("hidden")
        v.setOnClickPendingIntent(R.id.doska_open, open)
        v.setContentDescription(R.id.doska_open, "Привычки, $sub")
        val cover = "${sub.replaceFirstChar { it.uppercase() }}. Текст скрыт PIN-кодом"
        v.image(R.id.doska_hidden, if (hidden) paint.hidden(cover, w - EDGE) else null)
        v.setContentDescription(R.id.doska_hidden, cover)

        val tiles = g.optJSONArray("habits") ?: JSONArray()
        val wide = w - 16
        val room = h - 12
        val most = max(1, floor(room / Painter.CELL).toInt())
        val rows = ArrayList<ArrayList<Pair<Bitmap, Int>>>()
        var left = 0f
        var next = 0
        while (next < tiles.length()) {
            val art = paint.habit(tiles.getJSONObject(next), wide)
            if (rows.isEmpty() || paint.dp(art.width) > left) {
                if (rows.size == most) break
                rows.add(ArrayList())
                left = wide
            }
            rows.last().add(Pair(art, next++))
            left -= paint.dp(art.width)
        }
        var more: Bitmap? = null
        if (next < tiles.length()) {
            val last = rows.last()
            more = paint.others("ещё ${tiles.length() - next}")
            while (last.size > 1 && paint.dp(more!!.width) > left) {
                left += paint.dp(last.removeAt(last.size - 1).first.width)
                more = paint.others("ещё ${tiles.length() - --next}")
            }
            // Одна клетка во всю ширину: она важнее, чем «ещё 4».
            if (paint.dp(more!!.width) > left) more = null
        }
        // Осталась высота — сверху видно, сколько отмечено.
        val head = !hidden && room - rows.size * Painter.CELL >= TITLE
        v.image(R.id.doska_title, if (head) paint.head("Привычки", sub, wide) else null)
        v.removeAllViews(R.id.doska_rows)
        for ((i, list) in rows.withIndex()) {
            val row = RemoteViews(context.packageName, R.layout.doska_habit_row)
            row.removeAllViews(R.id.doska_tiles)
            for ((art, at) in list) {
                val habit = tiles.getJSONObject(at)
                row.addView(R.id.doska_tiles, tile(art, habit.text("said"), Go.act(context, "habit", habit.text("id"))))
            }
            if (i == rows.size - 1 && more != null) row.addView(R.id.doska_tiles, tile(more, "ещё ${tiles.length() - next}", open))
            v.addView(R.id.doska_rows, row)
        }
    }

    private fun tile(art: Bitmap, said: String, go: PendingIntent): RemoteViews =
        RemoteViews(context.packageName, R.layout.doska_habit).also {
            it.image(R.id.doska_art, art)
            it.setContentDescription(R.id.doska_tile, said)
            it.setOnClickPendingIntent(R.id.doska_tile, go)
        }

    private companion object {
        /** «Привычки»: высота шапки. */
        const val TITLE = 34f
        /** Высота шапки «Дня» и толщина рамы доски — как в разметке. */
        const val HEAD = 68f
        const val EDGE = 4f
        /** «Неделя»: дни с полями — обычные и крупные — и полоса события. */
        const val LOW = 92f
        const val TALL = 110f
        const val LANE = 28f
    }
}
