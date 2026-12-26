package io.github.primusfixer.doska.day

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri

/** Куда ведут нажатия на виджет, уведомление и значок. Адрес у каждого свой: по нему Android отличает одно от другого. */
object Go {
    const val OPEN = "io.github.primusfixer.doska.OPEN"
    const val ACT = "io.github.primusfixer.doska.ACT"
    const val WRITE = "io.github.primusfixer.doska.WRITE"
    private const val FLAGS = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT

    /** Открыть «Доску» на странице дня; `what` — `week`, `sets`, `habits`, `left` (недоделанное с прошлых дней), `stats_week`, `stats_month` или ничего. */
    fun openIntent(context: Context, day: String, what: String = ""): Intent {
        val main = context.packageManager.getLaunchIntentForPackage(context.packageName)?.component
        return Intent(OPEN, Uri.parse("doska://open/$what/$day"))
            .setComponent(main)
            .putExtra("day", day)
            .putExtra("what", what)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    }

    fun open(context: Context, day: String, what: String = ""): PendingIntent = PendingIntent.getActivity(context, 0, openIntent(context, day, what), FLAGS)

    /** Записать дело, не открывая «Доски»; `pen` — какой ручкой, а пусто — подскажут слова. */
    fun writeIntent(context: Context, pen: String = ""): Intent =
        Intent(context, QuickActivity::class.java)
            .setAction(WRITE)
            .setData(Uri.parse("doska://write/$pen"))
            .putExtra("pen", pen)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)

    fun write(context: Context, pen: String = ""): PendingIntent = PendingIntent.getActivity(context, 0, writeIntent(context, pen), FLAGS)

    /** Кнопка уведомления или знак в виджете: делается без окна. */
    fun act(context: Context, act: String, id: String): PendingIntent {
        val intent = Intent(context, DayReceiver::class.java)
            .setAction(ACT)
            .setData(Uri.parse("doska://act/$act/" + Uri.encode(id)))
            .putExtra("act", act)
            .putExtra("id", id)
            .addFlags(Intent.FLAG_RECEIVER_FOREGROUND)
        return PendingIntent.getBroadcast(context, 0, intent, FLAGS)
    }
}
