package io.github.primusfixer.doska.day

import android.app.Activity
import android.content.Intent
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Shader
import android.graphics.Typeface
import android.graphics.drawable.BitmapDrawable
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.graphics.drawable.RippleDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.InputFilter
import android.text.InputType
import android.text.TextUtils
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import android.widget.Toast
import io.github.primusfixer.kit.bg.BgReceiver
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.min

/**
 * Строка ввода поверх главного экрана: из виджета, по долгому нажатию на значок и из «Поделиться». «Доска» не открывается —
 * понятое из слов видно сразу, а запись делает тот же процесс без окна, что и виджеты. Прежних дел здесь не видно, поэтому
 * PIN-код не спрашивается.
 */
class QuickActivity : Activity() {
    private lateinit var style: Style
    private lateinit var tones: Tones
    private lateinit var painter: Painter
    private lateinit var field: EditText
    private lateinit var got: LinearLayout
    private lateinit var pens: LinearLayout
    private lateinit var more: TextView

    /** Какой ручкой пишут; взяли сами — слова её не меняют. */
    private var pen = "own"
    private var fixed = false
    /** Слова, которые велели оставить текстом. */
    private val skip = LinkedHashSet<String>()
    /** Остальное из «Поделиться» — в заметку. */
    private var note = ""
    /** Черновик хранится, только если окошко открыли писать, а не прислали в него текст. */
    private var shared = false
    private var done = false
    private var asked = 0
    private val main = Handler(Looper.getMainLooper())
    private val rest = Runnable { read(false) }

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        val known = Day.style(this)
        if (known == null) {
            // «Доску» ещё не открывали: ни базы, ни оформления.
            startActivity(Go.openIntent(this, ""))
            return finish()
        }
        style = known
        val night = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        tones = if (style.mode == "dark" || style.mode != "light" && night) style.dark else style.light
        painter = Painter(this, style, tones)
        build()
        take(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (::style.isInitialized) take(intent)
    }

    override fun onStop() {
        super.onStop()
        if (!done && ::field.isInitialized && !shared) Day.keepDraft(this, field.text.toString())
        // Ушли в другое приложение — окошко не висит поверх главного экрана.
        if (!isChangingConfigurations && !isFinishing) finish()
    }

    /** Чем открыли: ручкой, плюсом или текстом из другого приложения. */
    private fun take(intent: Intent) {
        val chosen = intent.getStringExtra("pen") ?: ""
        pen = if (chosen == "work") "work" else "own"
        fixed = chosen.isNotEmpty()
        skip.clear()
        shared = intent.action == Intent.ACTION_SEND
        note = ""
        if (shared) {
            val words = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString() ?: ""
            val title = intent.getStringExtra(Intent.EXTRA_SUBJECT) ?: ""
            BgReceiver.run(this, null) { context ->
                val split = Day.ask(context, "share", JSONObject().put("subject", title.take(1_000)).put("text", words.take(20_000)))
                runOnUiThread {
                    note = split?.text("note") ?: ""
                    put(split?.text("text") ?: words.replace('\n', ' ').take(200))
                }
            }
        } else {
            put(Day.draft(this))
        }
    }

    private fun put(text: String) {
        field.setText(text)
        field.setSelection(field.text.length)
        more.visibility = if (note.isEmpty()) View.GONE else View.VISIBLE
        more.text = "В заметку: ${note.replace('\n', ' ')}"
        field.requestFocus()
        show(null)
        read(false)
    }

    /* ---------- Что понятно ---------- */

    private fun args(typing: Boolean) = JSONObject()
        .put("text", field.text.toString())
        .put("pen", pen)
        .put("guess", style.guess && !fixed)
        .put("skip", JSONArray(skip.toList()))
        .put("typing", typing)

    private fun read(typing: Boolean) {
        val mine = ++asked
        val args = args(typing)
        BgReceiver.run(this, null) { context ->
            // Пока очередь ждала, дописали ещё — прежний вопрос уже не нужен.
            if (mine == asked) {
                val answer = Day.ask(context, "read", args)
                runOnUiThread { if (mine == asked && !isFinishing) show(answer) }
            }
        }
    }

    /** Понятое — подсказками, цвет — самим текстом и ручкой. */
    private fun show(read: JSONObject?) {
        val ink = read?.text("ink")?.ifEmpty { null } ?: pen
        field.setTextColor(if (style.hand.printed) tones["ink"] else tones.ink(ink))
        pens.removeAllViews()
        for ((k, name) in listOf("own" to "личное", "work" to "рабочее")) pens.addView(tool(k, name, k == ink))
        got.removeAllViews()
        val parts = read?.optJSONArray("parts") ?: JSONArray()
        if (parts.length() == 0) {
            got.addView(words("Сегодня. Можно с датой: «завтра в 15 созвон»", 13f, tones["ui-ink2"]))
            return
        }
        if (read!!.text("text").isEmpty()) got.addView(words("А что сделать?", 13f, tones["ui-ink2"]).apply { setPadding(0, 0, painter.px(8f), 0) })
        for (i in 0 until parts.length()) got.addView(chip(parts.getJSONObject(i), ink))
    }

    private fun chip(part: JSONObject, ink: String): View {
        val tone = if (part.text("what") == "ink" && ink == "work") "work" else "own"
        val why = part.text("why")
        return words("${part.text("label")}  ×", 14f, tones["ui-$tone"]).apply {
            background = round(tones["ui-${tone}Bg"], 8f)
            gravity = Gravity.CENTER
            setPadding(painter.px(10f), 0, painter.px(10f), 0)
            minHeight = painter.px(34f)
            contentDescription = "${part.text("label")}${if (why.isEmpty()) "" else ", по слову «$why»"}: ${if (why.isEmpty()) "оставить текстом" else "не менять цвет"}"
            layoutParams = LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginEnd = painter.px(6f) }
            setOnClickListener {
                val list = part.optJSONArray("words") ?: JSONArray()
                for (i in 0 until list.length()) skip.add(list.getString(i))
                read(false)
            }
        }
    }

    private fun tool(ink: String, name: String, on: Boolean) = ImageView(this).apply {
        setImageBitmap(painter.pen(ink, name, on, tones["ui-ink"], tones["ui-ink2"]))
        scaleType = ImageView.ScaleType.CENTER
        contentDescription = "Писать: $name"
        isSelected = on
        layoutParams = LinearLayout.LayoutParams(painter.px(Painter.PEN), painter.px(48f)).apply { marginEnd = painter.px(4f) }
        setOnClickListener {
            pen = ink
            fixed = true
            // Подсказанный раньше цвет больше не нужен.
            skip.add("цвет ${if (ink == "own") "рабочее" else "личное"}")
            read(false)
        }
    }

    private fun send() {
        if (done) return
        if (field.text.isBlank()) {
            Day.keepDraft(this, "")
            return finish()
        }
        done = true
        val args = args(false).put("note", note)
        BgReceiver.run(this, null) { context ->
            val said = Day.change(context, "add", args)?.text("wrote") ?: ""
            runOnUiThread {
                Toast.makeText(context, said.ifEmpty { "Не получилось записать. Откройте «Доску»" }, Toast.LENGTH_SHORT).show()
                if (said.isEmpty()) done = false else {
                    Day.keepDraft(context, "")
                    finish()
                }
            }
        }
    }

    /* ---------- Как выглядит ---------- */

    private fun round(color: Int, radius: Float) = GradientDrawable().apply {
        setColor(color)
        cornerRadius = radius * resources.displayMetrics.density
    }

    private fun words(text: String, size: Float, color: Int, weight: Int = 400) = TextView(this).apply {
        this.text = text
        textSize = size
        setTextColor(color)
        typeface = Painter.face(this@QuickActivity, "golos", weight)
        includeFontPadding = false
        gravity = Gravity.CENTER_VERTICAL
    }

    /** Лист или доска под строкой. */
    private fun page(): Drawable {
        val sheet = ColorDrawable(tones["bg"])
        if (!style.byHand) return sheet
        val dust = resources.getDrawable(R.drawable.doska_dust, theme) as? BitmapDrawable ?: return sheet
        dust.setTileModeXY(Shader.TileMode.REPEAT, Shader.TileMode.REPEAT)
        return LayerDrawable(arrayOf(sheet, dust))
    }

    private fun build() {
        val dp = { x: Float -> painter.px(x) }
        val hand = style.hand
        val scale = resources.configuration.fontScale
        field = EditText(this).apply {
            background = null
            hint = "Что сделать"
            setHintTextColor(tones["ink3"])
            typeface = Painter.face(this@QuickActivity, hand.font, hand.weight)
            // Крупнее, чем на странице, на одну шестнадцатую; дальше увеличивает система — но не больше, чем помещается.
            textSize = min(hand.size * 1.06f, hand.max / scale) * hand.k
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_AUTO_CORRECT
            imeOptions = EditorInfo.IME_ACTION_DONE
            // Длинное дело переносится, а Enter — записывает.
            setHorizontallyScrolling(false)
            maxLines = 4
            filters = arrayOf(InputFilter.LengthFilter(2_000))
            setPadding(0, dp(8f), 0, dp(8f))
            minHeight = dp(56f)
            gravity = Gravity.CENTER_VERTICAL
            setOnEditorActionListener { _, _, _ ->
                send()
                true
            }
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
                override fun afterTextChanged(s: Editable?) {
                    read(true)
                    // Остановились — последнее слово дописано, и цвет по нему можно подсказать.
                    main.removeCallbacks(rest)
                    main.postDelayed(rest, 600)
                }
            })
        }
        if (Build.VERSION.SDK_INT >= 29) field.textCursorDrawable = GradientDrawable().apply {
            setColor(tones["ink"])
            setSize(dp(2f), 0)
        }
        more = words("", 13f, tones["ui-ink2"]).apply {
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
            setPadding(dp(20f), dp(10f), dp(20f), 0)
            visibility = View.GONE
        }
        got = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL }
        pens = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL }
        val save = words("Записать", 15f, tones["ui-bg"], 500).apply {
            gravity = Gravity.CENTER
            background = RippleDrawable(ColorStateList.valueOf(fade(tones["ui-bg"], 0.25f)), round(tones["ui-ink"], 12f), null)
            setPadding(dp(18f), 0, dp(18f), 0)
            isFocusable = true
            setOnClickListener { send() }
        }
        val panel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = round(tones["ui-bg"], 26f)
            clipToOutline = true
            isClickable = true
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                background = page()
                setPadding(dp(20f), dp(8f), dp(20f), dp(12f))
                addView(field, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
                val rule = tones[if (style.hand.printed) "line" else "rule"]
                addView(View(context).apply { setBackgroundColor(rule) }, LinearLayout.LayoutParams(MATCH_PARENT, dp(1.5f)))
            })
            addView(more)
            addView(HorizontalScrollView(context).apply {
                isHorizontalScrollBarEnabled = false
                isFillViewport = true
                setPadding(dp(20f), dp(6f), dp(20f), dp(2f))
                clipToPadding = false
                addView(got, FrameLayout.LayoutParams(WRAP_CONTENT, MATCH_PARENT))
            }, LinearLayout.LayoutParams(MATCH_PARENT, dp(48f)))
            addView(LinearLayout(context).apply {
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(12f), dp(if (style.byHand) 10f else 4f), dp(12f), dp(12f))
                if (style.byHand) setBackgroundColor(tones["edge"])
                addView(pens, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                addView(save, LinearLayout.LayoutParams(WRAP_CONTENT, dp(48f)))
            })
        }
        val root = FrameLayout(this).apply {
            setBackgroundColor(Color.argb(107, 8, 16, 22))
            setOnClickListener { finish() }
            addView(panel, FrameLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT, Gravity.BOTTOM).apply { setMargins(dp(10f), 0, dp(10f), dp(10f)) })
        }
        // Окошко стоит над клавиатурой, а без неё — над кнопками системы.
        if (Build.VERSION.SDK_INT >= 30) window.setDecorFitsSystemWindows(false)
        root.setOnApplyWindowInsetsListener { v, insets ->
            val bottom = if (Build.VERSION.SDK_INT >= 30) insets.getInsets(WindowInsets.Type.ime() or WindowInsets.Type.systemBars()).bottom
            else @Suppress("DEPRECATION") insets.systemWindowInsetBottom
            v.setPadding(0, 0, 0, bottom)
            insets
        }
        setContentView(root)
        window.setLayout(MATCH_PARENT, MATCH_PARENT)
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE or WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        show(null)
    }
}
