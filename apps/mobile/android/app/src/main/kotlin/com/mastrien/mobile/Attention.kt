package com.mastrien.mobile

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.Handler
import android.os.Looper
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequest
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import io.flutter.FlutterInjector
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.embedding.engine.dart.DartExecutor.DartEntrypoint
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.json.JSONArray
import org.json.JSONObject

/**
 * Avisos de "agente esperando você". O que avisar é decidido no núcleo em Rust; aqui ficam só as
 * notificações do sistema e o agendamento.
 */
object Attention {
    const val CHANNEL = "com.mastrien.arca4agents/attention"
    private const val NOTIFICATION_CHANNEL = "attention"
    private const val NOTIFICATION_ID = 4040
    private const val WORK = "attention-sync"

    /** Métodos que servem com e sem tela. Devolve `false` se o método não é daqui. */
    fun handle(context: Context, call: MethodCall, result: MethodChannel.Result): Boolean {
        when (call.method) {
            "show" -> {
                show(context, JSONObject(call.arguments as String))
                result.success(null)
            }
            "schedule" -> {
                schedule(context, call.arguments as Boolean)
                result.success(null)
            }
            "permitted" -> result.success(manager(context).areNotificationsEnabled())
            else -> return false
        }
        return true
    }

    private fun manager(context: Context) =
        context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

    /** `updates`: `attention::Updates` do núcleo. */
    private fun show(context: Context, updates: JSONObject) {
        clear(context, updates.getJSONArray("keep").strings())
        // O app pode ter sido aberto enquanto a sincronização corria.
        if (MainActivity.visible) return
        val manager = manager(context)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            manager.createNotificationChannel(
                NotificationChannel(
                    NOTIFICATION_CHANNEL,
                    context.getString(R.string.attention_channel),
                    NotificationManager.IMPORTANCE_DEFAULT,
                ),
            )
        }
        val posts = updates.getJSONArray("post")
        for (i in 0 until posts.length()) {
            val notice = posts.getJSONObject(i)
            manager.notify(notice.getString("key"), NOTIFICATION_ID, build(context, notice))
        }
    }

    private fun build(context: Context, notice: JSONObject): Notification {
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(context, NOTIFICATION_CHANNEL)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(context).setDefaults(Notification.DEFAULT_ALL)
        }
        return builder
            .setSmallIcon(R.drawable.ic_attention)
            .setColor(context.getColor(R.color.arca_widget_accent))
            .setContentTitle(notice.getString("title"))
            .setContentText(notice.getString("text"))
            .setContentIntent(WidgetStore.routePendingIntent(context, notice.getString("route")))
            .setCategory(Notification.CATEGORY_STATUS)
            // O núcleo só manda o agente e o projeto, que podem aparecer com a tela bloqueada.
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setAutoCancel(true)
            .build()
    }

    /** Tira da tela os avisos que não estão em `keep`. */
    fun clear(context: Context, keep: Set<String> = emptySet()) {
        val manager = manager(context)
        for (shown in manager.activeNotifications) {
            if (shown.id == NOTIFICATION_ID && shown.tag !in keep) manager.cancel(shown.tag, NOTIFICATION_ID)
        }
    }

    private fun JSONArray.strings(): Set<String> = (0 until length()).map { getString(it) }.toSet()

    private fun schedule(context: Context, on: Boolean) {
        val work = WorkManager.getInstance(context)
        if (!on) {
            work.cancelUniqueWork(WORK)
            clear(context)
            return
        }
        // Só no Wi-Fi, mesmo sem internet ou com uma VPN ligada: o PC está na rede local.
        val wifi = NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
            .build()
        val request = PeriodicWorkRequest.Builder(AttentionWorker::class.java, 15, TimeUnit.MINUTES)
            .setConstraints(Constraints.Builder().setRequiredNetworkRequest(wifi, NetworkType.UNMETERED).build())
            .build()
        work.enqueueUniquePeriodicWork(WORK, ExistingPeriodicWorkPolicy.UPDATE, request)
    }
}

/**
 * Sincroniza com o app fechado: sobe um motor do Flutter sem tela, roda `backgroundSync` (main.dart)
 * e espera ele avisar que acabou. Fora de casa a sincronização falha, e a próxima tenta de novo.
 */
class AttentionWorker(context: Context, params: WorkerParameters) : Worker(context, params) {
    private val done = CountDownLatch(1)

    override fun doWork(): Result {
        // Com o app na tela, ele mesmo sincroniza a cada minuto.
        if (MainActivity.visible) return Result.success()
        val main = Handler(Looper.getMainLooper())
        var engine: FlutterEngine? = null
        main.post {
            try {
                val loader = FlutterInjector.instance().flutterLoader()
                loader.startInitialization(applicationContext)
                loader.ensureInitializationComplete(applicationContext, null)
                engine = FlutterEngine(applicationContext).also {
                    listen(it.dartExecutor.binaryMessenger)
                    it.dartExecutor.executeDartEntrypoint(DartEntrypoint(loader.findAppBundlePath(), "backgroundSync"))
                }
            } catch (_: Exception) {
                done.countDown()
            }
        }
        done.await(5, TimeUnit.MINUTES)
        main.post { engine?.destroy() }
        return Result.success()
    }

    override fun onStopped() = done.countDown()

    private fun listen(messenger: BinaryMessenger) {
        MethodChannel(messenger, Attention.CHANNEL).setMethodCallHandler { call, result ->
            if (call.method == "done") {
                result.success(null)
                done.countDown()
            } else if (!Attention.handle(applicationContext, call, result)) {
                result.notImplemented()
            }
        }
    }
}
