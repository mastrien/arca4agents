package com.mastrien.mobile

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.view.View
import android.widget.RemoteViews
import org.json.JSONArray

class ArcaAgentsWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(context: Context, appWidgetManager: AppWidgetManager, appWidgetIds: IntArray) {
        val snapshot = WidgetStore.loadSnapshot(context)
        for (appWidgetId in appWidgetIds) {
            appWidgetManager.updateAppWidget(appWidgetId, buildViews(context, snapshot))
        }
    }

    companion object {
        private val ROW_IDS = intArrayOf(
            R.id.agent_row_1,
            R.id.agent_row_2,
            R.id.agent_row_3,
        )
        private val DOT_IDS = intArrayOf(
            R.id.agent_row_1_dot,
            R.id.agent_row_2_dot,
            R.id.agent_row_3_dot,
        )
        private val TEXT_IDS = intArrayOf(
            R.id.agent_row_1_text,
            R.id.agent_row_2_text,
            R.id.agent_row_3_text,
        )
        private val STATE_IDS = intArrayOf(
            R.id.agent_row_1_state,
            R.id.agent_row_2_state,
            R.id.agent_row_3_state,
        )

        fun updateAll(context: Context) {
            val manager = AppWidgetManager.getInstance(context)
            val ids = manager.getAppWidgetIds(ComponentName(context, ArcaAgentsWidgetProvider::class.java))
            if (ids.isEmpty()) return
            val snapshot = WidgetStore.loadSnapshot(context)
            for (id in ids) {
                manager.updateAppWidget(id, buildViews(context, snapshot))
            }
        }

        private fun buildViews(context: Context, snapshot: org.json.JSONObject): RemoteViews {
            val views = RemoteViews(context.packageName, R.layout.widget_arca_agents)
            val attention = snapshot.nonNullString("attentionText")
            val cartCount = snapshot.optInt("cartCount", 0)
            val doneCount = snapshot.optInt("doneCount", 0)
            val datesCount = snapshot.optInt("upcomingSoonCount", 0)
            val sessions = snapshot.optJSONArray("sessions") ?: JSONArray()
            val recentSessionsCount = snapshot.optInt("recentSessionsCount", sessions.length())

            if (attention.isEmpty()) {
                views.setViewVisibility(R.id.widget_agents_attention, View.GONE)
            } else {
                views.setViewVisibility(R.id.widget_agents_attention, View.VISIBLE)
                views.setTextViewText(R.id.widget_agents_attention, attention)
                views.setOnClickPendingIntent(
                    R.id.widget_agents_attention,
                    WidgetStore.routePendingIntent(context, "agents"),
                )
            }

            views.setTextViewText(R.id.widget_stat_cart_val, cartCount.toString())
            views.setTextViewText(R.id.widget_stat_done_val, doneCount.toString())
            views.setTextViewText(R.id.widget_stat_dates_val, datesCount.toString())
            views.setTextViewText(R.id.widget_stat_agents_val, recentSessionsCount.toString())

            views.setOnClickPendingIntent(R.id.widget_agents_root, WidgetStore.routePendingIntent(context, "agents"))
            views.setOnClickPendingIntent(R.id.widget_stat_cart, WidgetStore.routePendingIntent(context, "cart"))
            views.setOnClickPendingIntent(R.id.widget_stat_done, WidgetStore.routePendingIntent(context, "done"))
            views.setOnClickPendingIntent(R.id.widget_stat_dates, WidgetStore.routePendingIntent(context, "dates"))
            views.setOnClickPendingIntent(R.id.widget_stat_agents, WidgetStore.routePendingIntent(context, "agents"))

            if (sessions.length() == 0) {
                views.setViewVisibility(R.id.widget_agents_empty, View.VISIBLE)
                views.setViewVisibility(R.id.widget_agents_list, View.GONE)
            } else {
                views.setViewVisibility(R.id.widget_agents_empty, View.GONE)
                views.setViewVisibility(R.id.widget_agents_list, View.VISIBLE)
            }

            val shown = minOf(sessions.length(), ROW_IDS.size)
            for (i in ROW_IDS.indices) {
                if (i >= shown) {
                    views.setViewVisibility(ROW_IDS[i], View.GONE)
                    continue
                }
                val item = sessions.optJSONObject(i)
                if (item == null) {
                    views.setViewVisibility(ROW_IDS[i], View.GONE)
                    continue
                }
                views.setViewVisibility(ROW_IDS[i], View.VISIBLE)
                val agent = item.nonNullString("agent")
                val place = item.nonNullString("place")
                val activity = item.nonNullString("activity")
                val activityLabel = item.nonNullString("activityLabel")

                val dotRes = when (activity) {
                    "working" -> R.drawable.widget_dot_ok
                    "waiting" -> R.drawable.widget_dot_attention
                    else -> R.drawable.widget_dot_idle
                }
                views.setImageViewResource(DOT_IDS[i], dotRes)
                views.setTextViewText(TEXT_IDS[i], if (place.isNotEmpty()) "$agent · $place" else agent)
                views.setTextViewText(STATE_IDS[i], activityLabel)
            }

            return views
        }
    }
}
