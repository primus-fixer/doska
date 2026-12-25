package io.github.primusfixer.doska.day

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PathMeasure
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.text.TextPaint
import android.text.TextUtils
import androidx.core.graphics.PathParser
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Пишет и рисует так же, как страница «Доски», — картинками: свои шрифты виджетам недоступны. Размеры — как в стилях
 * приложения, в dp; картинка обрезана по написанному, чтобы занимать меньше памяти.
 */
class Painter(private val context: Context, private val style: Style, val tones: Tones) {
    /** Пикселей в одном dp. Не `density`: внутри рисования это слово значит плотность самого холста. */
    private val unit = context.resources.displayMetrics.density
    /** Крупный шрифт телефона: дела растут, пока помещаются на линейку, рамка — не больше чем на четверть. */
    private val zoom = context.resources.configuration.fontScale.coerceIn(0.85f, 2f)
    private val frame = min(zoom, 1.25f)
    private val hand = style.hand
    /** Размер написанного: в виджете — чуть мельче, чем на странице. */
    private val size = min(hand.size * zoom, hand.max) * hand.k
    /** Служебные надписи мелом крупнее печатных: строчные буквы у почерка ниже. */
    private val lettering = if (style.byHand) 1.44f * hand.k else 1f
    private val bg = tones["bg"]

    fun px(dp: Float): Int = (dp * unit).roundToInt()

    fun dp(px: Int): Float = px / unit

    /* ---------- Чем писать ---------- */

    private fun pen(dp: Float, color: Int, font: String, weight: Int): TextPaint = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG).apply {
        typeface = face(context, font, weight)
        textSize = dp * unit
        this.color = color
        // У Bad Script и Marck Script одна толщина: на доске, как и в приложении, они жирнее.
        isFakeBoldText = weight >= 600 && (font == "bad" || font == "marck")
    }

    /** Почерк — тем, что написал человек. */
    private fun written(dp: Float, color: Int, weight: Int = hand.weight) = pen(dp, color, hand.font, weight)

    /** Подпись: печатная, а на доске — мелом. */
    private fun label(dp: Float, color: Int, weight: Int = 400) =
        if (style.byHand) pen(dp * lettering * frame, color, hand.font, 700) else pen(dp * frame, color, "golos", weight)

    /** Число или дата: у них свой печатный шрифт, на доске — тот же мел своего размера. */
    private fun number(dp: Float, chalk: Float, color: Int, weight: Int = 500) =
        if (style.byHand) pen(chalk * hand.k * frame, color, hand.font, 700) else pen(dp * frame, color, "geologica", weight)

    private fun line(color: Int, width: Float) = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        this.style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        strokeWidth = width
        this.color = color
    }

    private fun fill(color: Int) = Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = color }

    /** Картинка `w` × `h` dp; на доске поверх ложится зерно мела — одно на всю картинку. */
    private fun picture(w: Float, h: Float, grain: Boolean = true, draw: Canvas.() -> Unit): Bitmap {
        val bitmap = Bitmap.createBitmap(max(1, px(w)), max(1, px(h)), Bitmap.Config.ARGB_8888)
        bitmap.density = context.resources.displayMetrics.densityDpi
        val canvas = Canvas(bitmap)
        val still = canvas.save()
        canvas.draw()
        canvas.restoreToCount(still)
        if (style.byHand && grain) canvas.drawRect(0f, 0f, bitmap.width.toFloat(), bitmap.height.toFloat(), chalk)
        return bitmap
    }

    private val chalk: Paint by lazy {
        val tile = BitmapFactory.decodeResource(context.resources, R.drawable.doska_grain, BitmapFactory.Options().apply { inScaled = false })
        Paint(Paint.FILTER_BITMAP_FLAG).apply {
            xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_IN)
            shader = BitmapShader(tile, Shader.TileMode.REPEAT, Shader.TileMode.REPEAT).apply { setLocalMatrix(Matrix().apply { setScale(unit, unit) }) }
        }
    }

    /** Рисунок из стилей: `box` — его поле, `side` — сколько dp он займёт. */
    private fun Canvas.drawPath(data: String, x: Float, y: Float, side: Float, box: Float, paint: Paint) {
        if (data.isNotEmpty()) drawShape(shape(data), x, y, side, box, paint)
    }

    private fun shape(data: String): Path = paths.getOrPut(data) { PathParser.createPathFromPathData(data) }

    private fun Canvas.drawShape(path: Path, x: Float, y: Float, side: Float, box: Float, paint: Paint) {
        save()
        translate(x * unit, y * unit)
        val k = side * unit / box
        scale(k, k)
        drawPath(path, paint)
        restore()
    }

    private fun Canvas.write(text: String, x: Float, baseline: Float, paint: Paint) = drawText(text, x * unit, baseline * unit, paint)

    private fun width(text: String, paint: Paint) = paint.measureText(text) / unit

    private fun cut(text: String, paint: TextPaint, dp: Float): String = TextUtils.ellipsize(text, paint, dp * unit, TextUtils.TruncateAt.END).toString()

    /** Базовая линия строки высотой `h`, у которой верх на `top`. */
    private fun base(paint: Paint, top: Float, h: Float): Float {
        val m = paint.fontMetrics
        return top + h / 2 - (m.ascent + m.descent) / 2 / unit
    }

    /* ---------- Страница ---------- */

    private val rowSize = size * 0.96f
    private val rowBase = STEP / 2 + rowSize * (hand.asc - hand.desc) / 2

    /** Одна линейка листа с полем: ею выложены все строки виджета. `null` — лист чистый. */
    fun ruled(w: Float): Bitmap? {
        val margin = tones["margin"]
        if (style.paper == "none" && !style.byHand) return null
        val rule = tones["rule"]
        val y = STEP / 2 + size * (hand.asc - hand.desc) / 2 + 2
        val canvasDraw: Canvas.() -> Unit = {
            val thin = Paint().apply { color = rule }
            fun across(at: Float) = drawRect(0f, px(at).toFloat(), w * unit, px(at) + unit.roundToInt().toFloat(), thin)
            when (style.paper) {
                "line" -> across(y)
                "cell" -> {
                    across(y)
                    across(y - STEP / 2)
                    var x = GUT - 1
                    while (x > 0) x -= STEP / 2
                    while (x < w) {
                        drawRect(px(x).toFloat(), 0f, px(x) + unit.roundToInt().toFloat(), STEP * unit + 1, thin)
                        x += STEP / 2
                    }
                }
                "dots" -> {
                    val dot = fill(mix(rule, tones["ink"], 0.76f))
                    var x = GUT - 1
                    while (x > 0) x -= STEP / 2
                    while (x < w) {
                        drawCircle(x * unit, y * unit, 1.1f * unit, dot)
                        drawCircle(x * unit, (y - STEP / 2) * unit, 1.1f * unit, dot)
                        x += STEP / 2
                    }
                }
                else -> if (style.byHand) across(y)
            }
        }
        // Линейка на доске едва видна и без зерна, а черта поля — мелом.
        val thick = if (style.byHand) 2f else 1f
        val side = picture(GUT + 2, STEP) { drawRect((GUT - 1) * unit, 0f, (GUT - 1 + thick) * unit, STEP * unit + 1, fill(margin)) }
        val bitmap = Bitmap.createBitmap(px(w), px(STEP), Bitmap.Config.ARGB_8888)
        bitmap.density = context.resources.displayMetrics.densityDpi
        Canvas(bitmap).apply {
            canvasDraw()
            drawBitmap(side, 0f, 0f, null)
        }
        return bitmap
    }

    /** Строка: часы, знак и текст с чертой — ширины `w`. */
    fun row(row: JSONObject, w: Float): Bitmap {
        val ink = tones.ink(row.text("ink"))
        val state = row.text("state")
        val done = state == "done" || state == "dropped"
        val top = row.optBoolean("top")
        val kind = row.text("kind")
        val flat = hand.printed
        val color = when {
            done && flat -> tones["ink3"]
            done -> mix(ink, bg, 0.66f)
            kind == "note" -> mix(if (flat) tones["ink"] else ink, bg, if (flat) 1f else 0.82f)
            flat -> tones["ink"]
            else -> ink
        }
        val paint = written(rowSize, color, if (flat && top) 600 else hand.weight)
        val text = cut(row.text("text"), paint, w - LEFT - 14)
        val length = width(text, paint)
        return picture(min(w, LEFT + length + 12), STEP) {
            val time = row.text("time")
            if (time.isNotEmpty()) {
                val late = row.optBoolean("late")
                val p = number(13f, 18.7f, if (late) tones["red"] else tones["ink2"], if (late) 500 else 400)
                write(time, GUT - 8 - width(time, p), rowBase, p)
            } else if (top) {
                val star = fill(if (flat) tones["ink2"] else if (style.byHand) tones["glow"] else tones["red"])
                drawPath(STAR, GUT - 8 - 14, rowBase + 2 - 14, 14f, 24f, star)
            }
            val at = GUT + (MARK - 26) / 2
            val mark = line(if (done && flat) mix(ink, bg, 0.62f) else ink, style.mark)
            when (kind) {
                "note" -> drawPath(style.markPath("dash"), at, (STEP - 26) / 2, 26f, 28f, line(tones["ink"], style.mark))
                "event" -> drawPath(style.markPath("event"), at, (STEP - 26) / 2, 26f, 28f, mark)
                else -> {
                    drawPath(style.markPath("ring"), at, (STEP - 26) / 2, 26f, 28f, mark)
                    if (done) drawPath(style.markPath(if (state == "done") "check" else "cross"), at, (STEP - 26) / 2, 26f, 28f, mark)
                }
            }
            if (top && !done && !flat) {
                // Главное: на бумаге — маркером, на доске — подчёркнуто цветным мелком.
                val glow = fill(tones["glow"])
                val (a, h) = Pair(rowBase - rowSize * hand.asc, rowSize * (hand.asc + hand.desc))
                if (style.byHand) drawRect((LEFT - 4) * unit, (rowBase + 6) * unit, (LEFT + length + 5) * unit, (rowBase + 9) * unit, glow)
                else drawRect((LEFT - 4) * unit, (a + h * 0.26f) * unit, (LEFT + length + 4) * unit, (a + h * 0.76f) * unit, glow)
            }
            write(text, LEFT, rowBase, paint)
            if (done) {
                save()
                translate((LEFT - if (style.byHand) 4 else 0) * unit, (STEP / 2 + rowSize * hand.mid - 4) * unit)
                val span = length + if (style.byHand) 13 else 0
                val path = Path(paths.getOrPut(STRIKE) { PathParser.createPathFromPathData(STRIKE) })
                path.transform(Matrix().apply { setScale(span * unit / 60, unit) })
                drawPath(path, line(if (flat) tones["ink3"] else ink, style.stroke * unit))
                restore()
            }
        }
    }

    /** Клетка привычки с именем и одним числом рядом — не шире `w`. Сделана не вся — закрашена часть. */
    fun habit(tile: JSONObject, w: Float): Bitmap {
        val ink = tones.ink(tile.text("ink"))
        val on = tile.optBoolean("on")
        val part = tile.optDouble("part").toFloat()
        val flat = hand.printed
        val run = tile.optBoolean("run")
        val extra = tile.text("extra")
        val n = number(13f, 18.7f, tones["ink2"], 400)
        val flame = if (run) 15f * frame else 0f
        val tail = if (extra.isEmpty()) 0f else 5 + flame + width(extra, n)
        val left = 6f
        val text = left + BOXED + 5
        val p = written(rowSize, if (flat) tones[if (on) "ink3" else "ink"] else if (on) mix(ink, bg, 0.77f) else ink)
        val name = cut(tile.text("text"), p, w - text - tail - 4)
        val length = width(name, p)
        return picture(min(w, text + length + tail + 8), CELL) {
            val top = (CELL - BOXED) / 2
            val hatch = style.hatch(tile.text("id"))
            if (style.level && on) {
                drawPath(style.markPath("box"), left, top, BOXED, 28f, fill(ink))
                drawPath(hatch, left, top, BOXED, 28f, line(bg, 2.4f))
            } else {
                if (style.level && part > 0) {
                    // Как в мерном стакане: снизу — сколько сделано.
                    val k = BOXED / 28
                    box(left + 7 * k, top + (21 - 14 * part) * k, 14 * k, 14 * part * k, 2 * k, fade(ink, 0.5f))
                } else if (part > 0 && hatch.isNotEmpty()) {
                    val whole = shape(hatch)
                    val some = if (part >= 1) whole else PathMeasure(whole, false).let { m -> Path().also { m.getSegment(0f, m.length * part, it, true) } }
                    drawShape(some, left, top, BOXED, 28f, line(ink, style.mark))
                }
                drawPath(style.markPath("box"), left, top, BOXED, 28f, line(ink, style.mark))
            }
            write(name, text, base(p, 0f, CELL), p)
            if (extra.isNotEmpty()) {
                val at = text + length + 5
                if (run) drawPath(FLAME, at, (CELL - 14 * frame) / 2, 14 * frame, 24f, line(tones["ink2"], 2f))
                write(extra, at + flame, base(n, 0f, CELL), n)
            }
        }
    }

    /** «ещё 3» вместо клетки. */
    fun others(text: String): Bitmap {
        val p = label(14f, tones["ink2"])
        return picture(6 + width(text, p) + 6, CELL) { write(text, 6f, base(p, 0f, CELL), p) }
    }

    /** Шапка «Привычек»: название и сколько отмечено — в одну строку. */
    fun head(name: String, sub: String, w: Float): Bitmap {
        val big = number(15f, 24f, tones["ink"])
        val small = label(13f, tones["ink2"])
        val from = 8 + width(name, big) + 8
        val rest = cut(sub, small, w - from - 4)
        return picture(min(w, from + width(rest, small) + 4), 34f) {
            val y = base(big, 0f, 34f)
            write(name, 8f, y, big)
            write(rest, from, y, small)
        }
    }

    /** Подпись в ряду строк: «ещё 5» или «Осталось 5 дел. Текст скрыт PIN-кодом» — в две строки, с замком. */
    fun more(text: String): Bitmap {
        val p = label(14f, tones["ink2"])
        return picture(LEFT + width(text, p) + 6, STEP) { write(text, LEFT, base(p, 0f, STEP), p) }
    }

    fun hidden(text: String, w: Float): Bitmap {
        val p = label(15f, tones["ink2"])
        val lines = wrap(text, p, w - LEFT - 14, 3)
        val step = 21f * if (style.byHand) 1.2f else 1f
        return picture(w, 20 + step * lines.size + 8) {
            drawPath(LOCK, GUT, 20 + (step * lines.size - 26) / 2, 26f, 24f, line(tones["ink2"], 1.75f))
            lines.forEachIndexed { i, s -> write(s, LEFT, base(p, 20 + i * step, step), p) }
        }
    }

    /** Слова по строкам: не поместились в `most` — последняя с многоточием. */
    private fun wrap(text: String, paint: TextPaint, w: Float, most: Int): List<String> {
        val out = ArrayList<String>()
        var rest = text.trim()
        while (rest.isNotEmpty() && out.size < most) {
            if (out.size == most - 1 || width(rest, paint) <= w) {
                out.add(cut(rest, paint, w))
                break
            }
            val fits = paint.breakText(rest, true, w * unit, null)
            val space = rest.lastIndexOf(' ', fits)
            val at = if (space > 0) space else max(1, fits)
            out.add(rest.substring(0, at).trim())
            rest = rest.substring(at).trim()
        }
        return out
    }

    /* ---------- Шапка и кнопки ---------- */

    /** Высота шапки «Дня». */
    private val head = 68f

    fun title(date: String, sub: String, w: Float): Bitmap {
        val big = number(21f, 32f, tones["ink"])
        val small = label(13f, tones["ink2"])
        val a = if (style.byHand) 30f else 26f
        val b = 18f * if (style.byHand) 1.2f else 1f
        val top = 10 + (48 - a - b) / 2 + if (style.byHand) 2 else 0
        val (d, s) = Pair(cut(date, big, w - 18), cut(sub, small, w - 18))
        return picture(min(w, 18 + max(width(d, big), width(s, small)) + 8), head) {
            write(d, 18f, base(big, top, a), big)
            write(s, 18f, base(small, top + a, b), small)
        }
    }

    fun plus(): Bitmap = picture(48f, 48f) {
        val box = RectF(px(1f).toFloat(), px(1f).toFloat(), px(47f).toFloat(), px(47f).toFloat())
        if (style.byHand) drawPath(BOX, 0f, 0f, 48f, 48f, line(fade(tones["ink"], 0.74f), 2f))
        else drawRoundRect(box, 18 * unit, 18 * unit, fill(tones["inset"]))
        drawPath(PLUS, 12f, 12f, 24f, 24f, line(tones["ink"], 2f))
    }

    /**
     * Ручка или мелок с подписью; в «Минимализме» — просто цвет. `on` — эта ручка сейчас в руке. В быстром вводе ручки лежат
     * не на листе, а на полочке: подпись там печатная и цветом рамы (`bright` и `dim`).
     */
    fun pen(ink: String, name: String, on: Boolean = true, bright: Int? = null, dim: Int? = null): Bitmap {
        val color = if (bright != null && style.pens.isEmpty()) tones["ui-$ink"] else tones.ink(ink)
        val p = when {
            style.byHand && bright == null -> pen(18f * hand.k * frame, tones["ink"], hand.font, 700)
            else -> pen(12f * frame, (if (on) bright else dim) ?: tones[if (on) "ink" else "ink2"], "golos", if (on) 500 else 400)
        }
        return picture(PEN, 48f, bright == null) {
            val y = if (style.pens.isEmpty()) 4f else 8f
            if (style.pens.isEmpty()) drawCircle(PEN / 2 * unit, (y + 11) * unit, 11 * unit, fill(if (on) color else fade(color, 0.42f)))
            else tool(color, 2f, y, on)
            write(name, (PEN - width(name, p)) / 2, base(p, y + if (style.pens.isEmpty()) 24f else 17f, 16f), p)
        }
    }

    /** Сама ручка — рисунок 88 × 16 из стилей приложения, шириной 72. */
    private fun Canvas.tool(color: Int, x: Float, y: Float, on: Boolean) {
        val k = 72f / 88
        fun shade(c: Int) = if (on) c else fade(c, if (style.pens == "pen") 0.42f else 0.6f)
        if (style.pens == "pen") {
            drawPath("M2 8 16 3.4v9.2z", x, y, 72f, 88f, fill(shade(tones["ink3"])))
            box(x + 15 * k, y + 3 * k, 13 * k, 10 * k, 2 * k, shade(tones["ink2"]))
            box(x + 27 * k, y + 2 * k, 58 * k, 12 * k, 4 * k, shade(color))
            drawPath("M52 4.6h25", x, y, 72f, 88f, line(shade(0x8CFFFFFF.toInt()), 1.4f))
        } else {
            drawPath(CHALK, x, y, 72f, 88f, fill(shade(color)))
            drawPath("M12 5.2h64", x, y, 72f, 88f, line(shade(0x24000000), 1.6f))
        }
    }

    private fun Canvas.box(x: Float, y: Float, w: Float, h: Float, r: Float, color: Int) =
        drawRoundRect(RectF(x * unit, y * unit, (x + w) * unit, (y + h) * unit), r * unit, r * unit, fill(color))

    fun hint(text: String): Bitmap {
        val p = if (hand.printed) label(16f, tones["ink2"]) else written(size, tones["ink2"])
        return picture(20 + width(text, p) + 8, 48f) { write(text, 20f, base(p, 0f, 48f), p) }
    }

    /* ---------- «Число» и «Дальше» ---------- */

    fun date(month: String, number: String, week: String, left: String): Bitmap {
        val a = label(14f, tones["red"], 500)
        val b = number(66f, 92f, tones["ink"])
        val c = label(13f, tones["ink2"])
        val w = listOf(width(month, a), width(number, b), width(week, c), width(left, c)).max() + 12
        return picture(w, 132f) {
            fun mid(s: String, p: Paint, top: Float, h: Float) = write(s, (w - width(s, p)) / 2, base(p, top, h), p)
            mid(month, a, 0f, 20f)
            mid(number, b, 21f, 70f)
            mid(week, c, 92f, 20f)
            mid(left, c, 112f, 20f)
        }
    }

    /** Ближайшее дело: «дальше», часы и текст в `rows` строк. */
    fun next(time: String, text: String, ink: String, w: Float, rows: Int): Bitmap {
        val a = label(13f, tones["ink2"])
        val b = number(30f, 44f, tones["ink"])
        val flat = hand.printed
        val c = written(if (flat) 15f * frame else size, if (flat) tones["ink"] else tones.ink(ink), if (flat) 500 else hand.weight)
        // Длинное слово не рвётся посередине: ради него всё дело чуть мельче.
        val widest = text.split(' ').maxOf { width(it, c) }
        if (widest > w) c.textSize *= max(0.7f, w / widest * 0.99f)
        val step = if (flat) 21f * frame else 27f * max(1f, size / hand.k / 26)
        val lines = wrap(text, c, w, rows)
        val clock = if (time.isEmpty()) 0f else 38f
        return picture(w, 18 + clock + lines.size * step + 4) {
            write("дальше", 0f, base(a, 0f, 18f), a)
            if (time.isNotEmpty()) write(time, 0f, base(b, 18f, 38f), b)
            lines.forEachIndexed { i, s -> write(s, 0f, base(c, 18 + clock + i * step, step), c) }
        }
    }

    fun wait(text: String): Bitmap {
        val p = label(13f, tones["ink2"])
        return picture(width(text, p) + 4, 22f) { write(text, 0f, base(p, 0f, 22f), p) }
    }

    /* ---------- «Неделя» ---------- */

    /** День недели: название, число и точки дел; `large` — на четверть крупнее, если шрифт телефона ещё не крупный. */
    fun day(cell: JSONObject, large: Boolean): Bitmap {
        val today = cell.optBoolean("today")
        val a = label(13f, if (today) tones["ink"] else tones["ink2"], if (today) 600 else 400)
        val plate = today && hand.printed
        val b = number(19f, 28f, if (plate) bg else if (cell.optBoolean("off")) tones["red"] else tones["ink"])
        val name = cell.text("name")
        val n = cell.optInt("number").toString()
        val w = 46f
        val k = if (large) max(1f, 1.25f / frame) else 1f
        return picture(w, 72f * k) {
            scale(k, k, w / 2 * unit, 0f)
            write(name, (w - width(name, a)) / 2, base(a, 0f, 18f), a)
            val span = width(n, b)
            if (plate) box((w - span) / 2 - 7, 18f, span + 14, 28f, 9f, tones["ink"])
            write(n, (w - span) / 2, base(b, 18f, 28f), b)
            if (today && !plate) halo((w - span) / 2 - 7, 14f, span + 14, 36f)
            dots(cell.optJSONArray("dots") ?: JSONArray(), w / 2, 50f)
        }
    }

    /** Сегодняшнее число обведено от руки. */
    private fun Canvas.halo(x: Float, y: Float, w: Float, h: Float) {
        val path = Path(paths.getOrPut(HALO) { PathParser.createPathFromPathData(HALO) })
        path.transform(Matrix().apply { setScale(w * unit / 44, h * unit / 36) })
        save()
        translate(x * unit, y * unit)
        drawPath(path, line(tones[if (style.byHand) "glow" else "red"], (if (style.byHand) 2.6f else 2f) * unit))
        restore()
    }

    /** Точки в два ряда, по четыре в ряду. */
    private fun Canvas.dots(list: JSONArray, middle: Float, top: Float) {
        for (i in 0 until list.length()) {
            val dot = list.getJSONObject(i)
            val row = i / 4
            val count = min(4, list.length() - row * 4)
            val x = middle - (count * 9 - 3) / 2f + (i % 4) * 9 + 3
            val color = tones.ink(dot.text("ink"))
            drawCircle(x * unit, (top + 3 + row * 9) * unit, 3 * unit, fill(if (dot.optBoolean("done")) fade(color, 0.35f) else color))
        }
    }

    /** Полосы событий на несколько дней под неделей шириной `w`; `rows` — сколько полос помещается. */
    fun lanes(list: JSONArray, w: Float, rows: Int): Bitmap? {
        val shown = place(list, rows)
        if (shown.isEmpty()) return null
        val count = shown.maxOf { it.second } + 1
        return picture(w, count * 28f) {
            for ((lane, at) in shown) {
                val ink = tones.ink(lane.text("ink"))
                val a = lane.optInt("from") / 7f * w
                val z = (lane.optInt("to") + 1) / 7f * w
                val y = at * 28f + 1
                val name = if (lane.text("ink") == "work") "workBg" else "ownBg"
                if (style.byHand) drawRoundRect(RectF((a + 1) * unit, (y + 1) * unit, (z - 1) * unit, (y + 23) * unit), 8 * unit, 8 * unit, line(ink, 2 * unit))
                else box(a, y, z - a, 24f, 8f, if (hand.printed) tones[name] else mix(ink, bg, 0.16f))
                val p = written(if (hand.printed) 12f * frame else size * 0.68f, ink)
                val text = cut(lane.text("text"), p, z - a - 12)
                write(text, a + 6, base(p, y, 24f), p)
            }
        }
    }

    /** Раскладывает полосы по рядам: те, что не пересекаются, — в одном. */
    private fun place(list: JSONArray, rows: Int): List<Pair<JSONObject, Int>> {
        val busy = Array(rows) { BooleanArray(7) }
        val out = ArrayList<Pair<JSONObject, Int>>()
        for (i in 0 until list.length()) {
            val lane = list.getJSONObject(i)
            val days = lane.optInt("from")..lane.optInt("to")
            val row = busy.indexOfFirst { b -> days.none { b[it] } }
            if (row < 0) continue
            days.forEach { busy[row][it] = true }
            out.add(Pair(lane, row))
        }
        return out
    }

    companion object {
        /** Шаг строки, поле с часами и место знака — как в стилях виджета. */
        const val STEP = 42f
        const val GUT = 52f
        const val MARK = 34f
        const val LEFT = GUT + MARK
        const val PEN = 76f
        /** Высота клетки привычки вместе с полями и сторона самой клетки. */
        const val CELL = 46f
        private const val BOXED = 26f

        private val faces = ConcurrentHashMap<String, Typeface>()
        private val paths = ConcurrentHashMap<String, Path>()

        /** Шрифт из папки `assets/fonts`; у Caveat, Golos Text и Geologica толщин несколько. */
        fun face(context: Context, font: String, weight: Int): Typeface {
            val known = when (font) {
                "caveat" -> if (weight >= 600) "caveat-700" else "caveat-500"
                "bad" -> "bad-400"
                "marck" -> "marck-400"
                "geologica" -> if (weight >= 500) "geologica-500" else "geologica-400"
                else -> if (weight >= 600) "golos-600" else if (weight >= 500) "golos-500" else "golos-400"
            }
            return faces.getOrPut(known) {
                try {
                    Typeface.createFromAsset(context.assets, "fonts/$known.ttf")
                } catch (e: RuntimeException) {
                    Typeface.DEFAULT
                }
            }
        }

        private const val STRIKE = "M-1 4.6C14 3.1 22 5.2 33 4s17-1.3 28 .3"
        private const val HALO = "M24 3.5C12 2.2 3.4 8.6 3.6 18.4c.2 9 8.8 14.4 19.4 14.2 11.4-.2 18-7 17.4-15.8C39.8 8.4 31 2.9 19.6 4.4"
        private const val BOX = "M21 1.6C33 1 40 1.500 43.500 5 47 9 47 17 46.500 27 46 38 45 43 39 45.500 31 47.500 21 47 12 46.200 5 45 2 41 1.500 32 1 22 1 12 4 7 8 2.500 14 2 21 1.600z"
        private const val CHALK = "M5.5 2.2h76a3 3 0 0 1 3 3v5.6a3 3 0 0 1-3 3h-74C3 13.8 2 11.6 2.6 9.4L4 4.2a2.6 2.6 0 0 1 1.5-2z"
        private const val PLUS = "M5 12h14M12 5v14"
        private const val FLAME = "M8.5 14.5A2.5 2.5 0 0 0 11 12c0-1.38-.5-2-1-3-1.072-2.143-.224-4.054 2-6 .5 2.5 2 4.9 4 6.5 2 1.6 3 3.5 3 5.5a7 7 0 1 1-14 0c0-1.153.433-2.294 1-3a2.5 2.5 0 0 0 2.5 2.5z"
        private const val LOCK = "M6 11h12v10H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3"
        private const val STAR = "M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z"
    }
}
