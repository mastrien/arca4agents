package com.mastrien.mobile

import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Intent
import android.os.Build
import android.os.Bundle
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

class MainActivity : FlutterActivity() {
    private val channelName = "com.mastrien.arca4agents/widgets"
    private var widgetChannel: MethodChannel? = null
    private var pendingRoute: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        captureRoute(intent, notifyIfReady = false)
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
