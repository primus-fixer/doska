package io.github.primusfixer.doska.day

import android.graphics.Color
import org.json.JSONObject

/**
 * Оформление «Доски» для того, что рисуется без окна, — виджетов и быстрого ввода: цвета, почерк, черта, рисунки знаков.
 * Собирает его экран из тех же настроек, по которым рисует страницу (`app/src/looks/outside.ts`), поэтому новое оформление
 * появляется и здесь само. Размеры — в dp, цвета — «#AARRGGBB».
 */
class Style(json: JSONObject) {
    /** Тема: `light`, `dark` или `system` — как в телефоне. */
    val mode: String = json.optString("mode", "system")
    /** Всё написано от руки — и даты, и часы: это грифельная доска. */
    val byHand: Boolean = json.optBoolean("byHand")
    /** Чем пишут: `pen`, `chalk`, а пусто — просто два цвета. */
    val pens: String = json.text("pens")
    /** Бумага: `line`, `cell`, `dots`, `clean`; `none` — линеек нет. */
    val paper: String = json.optString("paper", "none")
    val hand = Hand(json.getJSONObject("hand"))
    /** Толщина линий у знаков и черты. */
    val mark: Float = json.optDouble("mark", 1.75).toFloat()
    val stroke: Float = json.optDouble("stroke", 1.25).toFloat()
    /** Подсказывать ли личное и рабочее по словам. */
    val guess: Boolean = json.optBoolean("guess", true)
    val light = Tones(json.getJSONObject("light"))
    val dark = Tones(json.getJSONObject("dark"))
    private val marks = json.getJSONObject("marks")

    fun markPath(name: String): String = marks.optString(name)

    /** Клетка привычки закрашивается снизу, как мерный стакан, а не штрихами. */
    val level: Boolean = marks.optBoolean("level")

    /** Чем отмечена клетка привычки: у разных — разные штрихи. */
    fun hatch(id: String): String {
        val all = marks.optJSONArray("fill") ?: return ""
        return if (all.length() == 0) "" else all.optString(Math.floorMod(id.hashCode(), all.length()))
    }

    /** Почерк: `k` — поправка размера, `asc` и `desc` — из самого шрифта, `mid` — середина строчной буквы, по ней идёт черта. */
    class Hand(json: JSONObject) {
        val font: String = json.optString("font", "golos")
        val size: Float = json.optDouble("size", 15.0).toFloat()
        /** Крупнее буквы на линейку не помещаются. */
        val max: Float = json.optDouble("max", 22.0).toFloat()
        val weight: Int = json.optInt("weight", 400)
        val k: Float = json.optDouble("k", 1.0).toFloat()
        val asc: Float = json.optDouble("asc", 0.98).toFloat()
        val desc: Float = json.optDouble("desc", 0.22).toFloat()
        val mid: Float = json.optDouble("mid", 0.115).toFloat()
        val printed: Boolean get() = font == "golos"
    }
}

/** Цвета одной темы. Страница — под своими именами, рама приложения (быстрый ввод) — с приставкой `ui-`. */
class Tones(private val json: JSONObject) {
    operator fun get(name: String): Int = try {
        Color.parseColor(json.getString(name))
    } catch (e: Exception) {
        Color.TRANSPARENT
    }

    /** Чернила строки: личное или рабочее. */
    fun ink(ink: String): Int = this[if (ink == "work") "work" else "own"]
}

/** Строка из ответа Rust; пусто — пустая: `optString` вернул бы слово «null». */
fun JSONObject.text(name: String): String = if (isNull(name)) "" else optString(name)

/** Смешать цвета, как `color-mix` в стилях: `share` — сколько первого. */
fun mix(a: Int, b: Int, share: Float): Int {
    fun part(x: Int, y: Int) = Math.round(x * share + y * (1 - share))
    return Color.argb(part(Color.alpha(a), Color.alpha(b)), part(Color.red(a), Color.red(b)), part(Color.green(a), Color.green(b)), part(Color.blue(a), Color.blue(b)))
}

fun fade(color: Int, share: Float): Int = Color.argb(Math.round(Color.alpha(color) * share), Color.red(color), Color.green(color), Color.blue(color))
