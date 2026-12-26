package com.mastrien.mobile

import android.Manifest
import android.app.NotificationManager
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

class MainActivity : FlutterActivity() {
    private val channelName = "com.mastrien.arca4agents/widgets"
    private var widgetChannel: MethodChannel? = null
    private var pendingRoute: String? = null
    private var pendingPermission: MethodChannel.Result? = null

    companion object {
        private const val REQUEST_NOTIFICATIONS = 40

        /** O app está na tela: os avisos ficam só dentro dele. */
        @Volatile
        var visible = false
            private set
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        captureRoute(intent, notifyIfReady = false)
    }

    override fun onStart() {
        super.onStart()
        visible = true
        Attention.clear(this)
    }

    override fun onStop() {
        visible = false
        super.onStop()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        captureRoute(intent, notifyIfReady = true)
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        flutterEngine.platformViewsController.registry.registerViewFactory(
            "com.mastrien.arca4agents/mermaid_view",
            MermaidPlatformViewFactory(),
        )
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, Attention.CHANNEL).setMethodCallHandler { call, result ->
            if (call.method == "requestPermission") {
                requestNotifications(result)
            } else if (!Attention.handle(applicationContext, call, result)) {
                result.notImplemented()
            }
        }
        widgetChannel = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, channelName).also { channel ->
            channel.setMethodCallHandler { call, result ->
                when (call.method) {
                    "updateWidgets" -> {
                        val snapshot = call.argument<String>("snapshot")
                        if (snapshot == null) {
                            result.error("INVALID_ARGS", "snapshot ausente", null)
                        } else {
                            WidgetStore.saveSnapshot(this, snapshot)
                            ArcaCartWidgetProvider.updateAll(this)
                            ArcaAgentsWidgetProvider.updateAll(this)
                            result.success(null)
                        }
                    }
                    "consumePendingRoute" -> {
                        val route = pendingRoute
                        pendingRoute = null
                        result.success(route)
                    }
                    "requestPinWidget" -> {
                        val kind = call.argument<String>("kind")
                        result.success(requestPin(kind))
                    }
                    else -> result.notImplemented()
                }
            }
        }
    }

    /** No Android 13 ou mais novo, pergunta; antes dele, vale o que está nas configurações do sistema. */
    private fun requestNotifications(result: MethodChannel.Result) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            result.success(getSystemService(NotificationManager::class.java).areNotificationsEnabled())
            return
        }
        pendingPermission?.success(false)
        pendingPermission = result
        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQUEST_NOTIFICATIONS)
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != REQUEST_NOTIFICATIONS) return
        pendingPermission?.success(grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED)
        pendingPermission = null
    }

    private fun captureRoute(intent: Intent?, notifyIfReady: Boolean) {
        val route = intent?.getStringExtra(WidgetStore.EXTRA_ROUTE)?.takeIf { it.isNotBlank() } ?: return
        intent.removeExtra(WidgetStore.EXTRA_ROUTE)
        if (notifyIfReady && widgetChannel != null) {
            widgetChannel?.invokeMethod("onRoute", route)
        } else {
            pendingRoute = route
        }
    }

    private fun requestPin(kind: String?): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return false
        val providerClass = when (kind) {
            "cart" -> ArcaCartWidgetProvider::class.java
            "agents" -> ArcaAgentsWidgetProvider::class.java
            else -> return false
        }
        val manager = AppWidgetManager.getInstance(this)
        if (!manager.isRequestPinAppWidgetSupported) return false
        val provider = ComponentName(this, providerClass)
        return manager.requestPinAppWidget(provider, null, null)
    }
}
