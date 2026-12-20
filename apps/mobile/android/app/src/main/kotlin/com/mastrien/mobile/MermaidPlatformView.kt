package com.mastrien.mobile

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.view.View
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import io.flutter.FlutterInjector
import io.flutter.plugin.common.StandardMessageCodec
import io.flutter.plugin.platform.PlatformView
import io.flutter.plugin.platform.PlatformViewFactory
import org.json.JSONObject

class MermaidPlatformViewFactory : PlatformViewFactory(StandardMessageCodec.INSTANCE) {
    override fun create(context: Context, viewId: Int, args: Any?): PlatformView {
        val params = args as? Map<*, *>
        val code = params?.get("code") as? String ?: ""
        val isDark = params?.get("isDark") as? Boolean ?: false
        val fullscreen = params?.get("fullscreen") as? Boolean ?: false
        return MermaidPlatformView(context, code, isDark, fullscreen)
    }
}

class MermaidPlatformView(
    context: Context,
    code: String,
    isDark: Boolean,
    fullscreen: Boolean,
) : PlatformView {
    private val webView: WebView = WebView(context)

    init {
        configureWebView(webView, isDark, fullscreen)
        val html = buildHtml(context, code, isDark, fullscreen)
        webView.loadDataWithBaseURL("about:blank", html, "text/html", "UTF-8", null)
    }

    override fun getView(): View = webView

    override fun dispose() {
        webView.stopLoading()
        webView.destroy()
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun configureWebView(view: WebView, isDark: Boolean, fullscreen: Boolean) {
        view.setBackgroundColor(if (isDark) Color.parseColor("#1C201E") else Color.parseColor("#FFFFFF"))
        val settings = view.settings
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = false
        settings.allowFileAccess = false
        settings.allowContentAccess = false
        settings.blockNetworkLoads = true
        settings.cacheMode = WebSettings.LOAD_NO_CACHE
        settings.setSupportZoom(true)
        settings.builtInZoomControls = true
        settings.displayZoomControls = false
        if (fullscreen) {
            settings.useWideViewPort = true
            settings.loadWithOverviewMode = true
        }
        view.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean = true
        }
    }

    private fun buildHtml(context: Context, code: String, isDark: Boolean, fullscreen: Boolean): String {
        val script = loadMermaidScript(context)
        val quotedCode = JSONObject.quote(code).replace("<", "\\u003c").replace(">", "\\u003e")
        val theme = if (isDark) "dark" else "default"
        val bg = if (isDark) "#1C201E" else "#FFFFFF"
        val fg = if (isDark) "#E8EBE7" else "#1B1F1D"
        val errBg = if (isDark) "#3A2A1A" else "#FCEFDF"
        val errFg = if (isDark) "#F0B27A" else "#8A4209"
        val bodyPadding = if (fullscreen) "16px" else "8px"
        val diagramAlign = if (fullscreen) "center" else "left"
        val svgRule = if (fullscreen) "display: block; margin: 0 auto; max-width: none;" else "max-width: none;"
        // Em tela cheia o viewport largo + overview mode enquadra o diagrama; inline usa a largura do aparelho.
        val viewportMeta = if (fullscreen) "" else "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\" />"
        return """
            <!doctype html>
            <html>
              <head>
                <meta charset="utf-8" />
                $viewportMeta
                <style>
                  html, body {
                    margin: 0;
                    padding: $bodyPadding;
                    background: $bg;
                    color: $fg;
                    font-family: sans-serif;
                  }
                  #diagram {
                    text-align: $diagramAlign;
                    overflow-x: auto;
                  }
                  #diagram svg {
                    $svgRule
                  }
                  .err {
                    background: $errBg;
                    color: $errFg;
                    padding: 8px 10px;
                    border-radius: 8px;
                    font-size: 12px;
                    margin-bottom: 8px;
                  }
                  pre {
                    font-size: 11px;
                    white-space: pre-wrap;
                    word-break: break-word;
                    text-align: left;
                  }
                </style>
                <script>$script</script>
              </head>
              <body>
                <div id="diagram">Renderizando…</div>
                <script>
                  (async () => {
                    const source = $quotedCode;
                    const target = document.getElementById('diagram');
                    try {
                      mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme: '$theme' });
                      const res = await mermaid.render('arca-mermaid-svg', source);
                      target.innerHTML = res.svg;
                      // O Mermaid emite width="100%" e style="max-width" inline; força o tamanho natural pelo viewBox.
                      const svg = target.querySelector('svg');
                      const vb = svg && svg.viewBox && svg.viewBox.baseVal;
                      if (vb && vb.width > 0 && vb.height > 0) {
                        svg.setAttribute('width', String(vb.width));
                        svg.setAttribute('height', String(vb.height));
                        svg.style.maxWidth = 'none';
                      }
                    } catch (err) {
                      target.innerHTML = '';
                      const box = document.createElement('div');
                      box.className = 'err';
                      box.textContent = 'Não foi possível renderizar o diagrama: ' + (err?.message || String(err));
                      const pre = document.createElement('pre');
                      pre.textContent = source;
                      target.appendChild(box);
                      target.appendChild(pre);
                    }
                  })();
                </script>
              </body>
            </html>
        """.trimIndent()
    }

    companion object {
        @Volatile
        private var cachedScript: String? = null

        private fun loadMermaidScript(context: Context): String {
            cachedScript?.let { return it }
            synchronized(this) {
                cachedScript?.let { return it }
                val key = FlutterInjector.instance().flutterLoader().getLookupKeyForAsset("assets/mermaid.min.js")
                val text = context.assets.open(key).bufferedReader(Charsets.UTF_8).use { it.readText() }
                cachedScript = text
                return text
            }
        }
    }
}
