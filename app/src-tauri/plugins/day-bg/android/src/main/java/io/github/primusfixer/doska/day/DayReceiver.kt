package io.github.primusfixer.doska.day

import android.content.Context
import android.content.Intent
import io.github.primusfixer.kit.bg.BgReceiver
import org.json.JSONObject

/**
 * Просыпается по будильнику, после перезагрузки, обновления «Доски», смены часов и пояса — и по кнопке уведомления или знаку
 * в виджете. Работает в процессе «:day», без окна.
 */
class DayReceiver : BgReceiver() {
    override fun work(context: Context, intent: Intent) {
        when (intent.action) {
            Go.ACT -> {
                val act = intent.getStringExtra("act") ?: return
                val id = intent.getStringExtra("id") ?: ""
                Notices.pressed(context, act, id)
                Day.change(context, "act", JSONObject().put("act", act).put("id", id))
            }
            Day.TICK -> Day.refresh(context, intent.getStringExtra("why") ?: "time")
            // Всё остальное присылает сам Android: часы, пояс, перезагрузка, обновление, разрешение на точное время.
            else -> Day.refresh(context, "clock")
        }
    }
}
