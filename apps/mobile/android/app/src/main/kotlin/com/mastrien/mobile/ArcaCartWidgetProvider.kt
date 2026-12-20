package com.mastrien.mobile

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.view.View
import android.widget.RemoteViews
import org.json.JSONArray

class ArcaCartWidgetProvider : AppWidgetProvider() {
    override fun onUpdate(context: Context, appWidgetManager: AppWidgetManager, appWidgetIds: IntArray) {
        val snapshot = WidgetStore.loadSnapshot(context)
        for (appWidgetId in appWidgetIds) {
            appWidgetManager.updateAppWidget(appWidgetId, buildViews(context, snapshot))
        }
    }

    companion object {
        private val ROW_IDS = intArrayOf(
            R.id.widget_row_1,
            R.id.widget_row_2,
            R.id.widget_row_3,
            R.id.widget_row_4,
            R.id.widget_row_5,
        )
        private val TITLE_IDS = intArrayOf(
            R.id.widget_row_1_title,
            R.id.widget_row_2_title,
            R.id.widget_row_3_title,
            R.id.widget_row_4_title,
            R.id.widget_row_5_title,
        )
        private val META_IDS = intArrayOf(
            R.id.widget_row_1_meta,
            R.id.widget_row_2_meta,
            R.id.widget_row_3_meta,
            R.id.widget_row_4_meta,
            R.id.widget_row_5_meta,
        )

        fun updateAll(context: Context) {
            val manager = AppWidgetManager.getInstance(context)
            val ids = manager.getAppWidgetIds(ComponentName(context, ArcaCartWidgetProvider::class.java))
            if (ids.isEmpty()) return
            val snapshot = WidgetStore.loadSnapshot(context)
            for (id in ids) {
                manager.updateAppWidget(id, buildViews(context, snapshot))
            }
        }

        private fun buildViews(context: Context, snapshot: org.json.JSONObject): RemoteViews {
            val views = RemoteViews(context.packageName, R.layout.widget_arca_cart)
            val cartCount = snapshot.optInt("cartCount", 0)
            val updatedAt = snapshot.nonNullString("updatedAt")
            val tasks = snapshot.optJSONArray("cartTasks") ?: JSONArray()

            views.setTextViewText(R.id.widget_cart_count, cartCount.toString())
            views.setOnClickPendingIntent(R.id.widget_cart_root, WidgetStore.routePendingIntent(context, "cart"))
            views.setOnClickPendingIntent(R.id.widget_cart_add, WidgetStore.routePendingIntent(context, "new_task"))

            if (tasks.length() == 0) {
                views.setViewVisibility(R.id.widget_cart_empty, View.VISIBLE)
                views.setViewVisibility(R.id.widget_cart_list, View.GONE)
            } else {
                views.setViewVisibility(R.id.widget_cart_empty, View.GONE)
                views.setViewVisibility(R.id.widget_cart_list, View.VISIBLE)
            }

            val shown = minOf(tasks.length(), ROW_IDS.size)
            for (i in ROW_IDS.indices) {
                if (i >= shown) {
                    views.setViewVisibility(ROW_IDS[i], View.GONE)
                    continue
                }
                val item = tasks.optJSONObject(i)
                if (item == null) {
                    views.setViewVisibility(ROW_IDS[i], View.GONE)
                    continue
                }
                views.setViewVisibility(ROW_IDS[i], View.VISIBLE)
                val title = item.nonNullString("title")
                val daily = item.optBoolean("daily", false)
                val streak = item.optInt("streak", 0)
                val dueLabel = item.nonNullString("dueLabel")
                val repeatLabel = item.nonNullString("repeatLabel")
                val project = item.nonNullString("project")

                val displayTitle = if (daily) "🔥 $streak · $title" else title
                views.setTextViewText(TITLE_IDS[i], displayTitle)

                val metaParts = mutableListOf<String>()
                if (dueLabel.isNotEmpty()) metaParts.add(dueLabel)
                else if (repeatLabel.isNotEmpty()) metaParts.add(repeatLabel)
                if (project.isNotEmpty()) metaParts.add(project)
                val meta = metaParts.joinToString(" · ")
                if (meta.isEmpty()) {
                    views.setViewVisibility(META_IDS[i], View.GONE)
                } else {
                    views.setViewVisibility(META_IDS[i], View.VISIBLE)
                    views.setTextViewText(META_IDS[i], meta)
                }
            }

            val extra = (cartCount - shown).coerceAtLeast(0)
            val footerParts = mutableListOf<String>()
            if (extra > 0) footerParts.add("+$extra no carrinho")
            if (updatedAt.isNotEmpty()) footerParts.add("atualizado às $updatedAt")
            val footer = footerParts.joinToString(" · ")
            if (footer.isEmpty()) {
                views.setViewVisibility(R.id.widget_cart_footer, View.GONE)
            } else {
                views.setViewVisibility(R.id.widget_cart_footer, View.VISIBLE)
                views.setTextViewText(R.id.widget_cart_footer, footer)
            }

            return views
        }
    }
}
