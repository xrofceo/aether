package app.aether.vpn

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.webkit.ConsoleMessage
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsControllerCompat
import org.json.JSONObject
import java.io.ByteArrayInputStream

class MainActivity : AppCompatActivity() {

    private companion object {
        const val TAG = "AetherMain"
        const val ASSET_HOST = "appassets.androidplatform.net"
        const val APP_URL = "https://$ASSET_HOST/index.html"
    }

    private lateinit var webView: WebView
    private lateinit var store: AetherStore
    private lateinit var bridge: AndroidBridge

    private var filePathCallback: ValueCallback<Array<Uri>>? = null
    private var pendingVpnStart: PendingVpnStart? = null
    private var pendingDeepLink: String? = null

    private data class PendingVpnStart(
        val profileId: Long,
        val configJson: String,
        val nodeName: String,
        val mtu: Int,
    )

    private val vpnPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val pending = pendingVpnStart
        pendingVpnStart = null
        if (result.resultCode == Activity.RESULT_OK && pending != null) {
            AetherVpnService.start(
                this,
                pending.profileId,
                pending.configJson,
                pending.nodeName,
                pending.mtu,
            )
        } else {
            emitJsEvent("status", buildFallbackDisconnectedStatus())
        }
    }

    private val fileChooserLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        val callback = filePathCallback
        filePathCallback = null
        if (callback == null) return@registerForActivityResult
        val uris = if (result.resultCode == Activity.RESULT_OK) {
            val data = result.data
            when {
                data?.data != null -> arrayOf(data.data!!)
                data?.clipData != null -> Array(data.clipData!!.itemCount) { i ->
                    data.clipData!!.getItemAt(i).uri
                }
                else -> emptyArray()
            }
        } else {
            emptyArray()
        }
        callback.onReceiveValue(uris)
    }

    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { /* optional permission */ }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        try {
            WindowCompat.setDecorFitsSystemWindows(window, false)
            @Suppress("DEPRECATION")
            window.statusBarColor = Color.parseColor("#060608")
            @Suppress("DEPRECATION")
            window.navigationBarColor = Color.parseColor("#060608")
            WindowInsetsControllerCompat(window, window.decorView).apply {
                isAppearanceLightStatusBars = false
                isAppearanceLightNavigationBars = false
            }

            store = AetherStore(this)
            bridge = AndroidBridge(this, store)

            webView = WebView(this).apply {
                setBackgroundColor(Color.parseColor("#060608"))
                isVerticalScrollBarEnabled = false
                isHorizontalScrollBarEnabled = false
                overScrollMode = WebView.OVER_SCROLL_NEVER

                settings.apply {
                    javaScriptEnabled = true
                    domStorageEnabled = true
                    databaseEnabled = true
                    allowFileAccess = false
                    allowContentAccess = true
                    mediaPlaybackRequiresUserGesture = false
                    cacheMode = WebSettings.LOAD_NO_CACHE
                    mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
                    setSupportMultipleWindows(false)
                }

                addJavascriptInterface(bridge, "AndroidBridge")

                webViewClient = object : WebViewClient() {
                    override fun shouldInterceptRequest(
                        view: WebView,
                        request: WebResourceRequest,
                    ): WebResourceResponse? {
                        val url = request.url
                        if (url.scheme == "https" && url.host == ASSET_HOST) {
                            return serveLocalWebAsset(url.path ?: "/index.html")
                        }
                        return null
                    }

                    override fun onReceivedError(
                        view: WebView?,
                        request: WebResourceRequest?,
                        error: WebResourceError?,
                    ) {
                        Log.e(
                            TAG,
                            "WebView error: ${request?.url} -> ${error?.errorCode} ${error?.description}",
                        )
                    }

                    override fun onRenderProcessGone(
                        view: WebView?,
                        detail: RenderProcessGoneDetail?,
                    ): Boolean {
                        Log.e(TAG, "WebView render process gone (didCrash=${detail?.didCrash()})")
                        return true
                    }

                    override fun onPageFinished(view: WebView?, url: String?) {
                        super.onPageFinished(view, url)
                        pendingDeepLink?.let { link ->
                            pendingDeepLink = null
                            emitJsEvent("deepLink", JSONObject.quote(link))
                        }
                    }
                }

                webChromeClient = object : WebChromeClient() {
                    override fun onConsoleMessage(consoleMessage: ConsoleMessage?): Boolean {
                        if (consoleMessage != null) {
                            Log.d(
                                TAG,
                                "JS [${consoleMessage.messageLevel()}] ${consoleMessage.message()} (${consoleMessage.sourceId()}:${consoleMessage.lineNumber()})",
                            )
                        }
                        return true
                    }

                    override fun onShowFileChooser(
                        view: WebView?,
                        callback: ValueCallback<Array<Uri>>,
                        params: FileChooserParams,
                    ): Boolean {
                        filePathCallback?.onReceiveValue(null)
                        filePathCallback = callback
                        return runCatching {
                            fileChooserLauncher.launch(params.createIntent())
                            true
                        }.getOrElse {
                            filePathCallback = null
                            false
                        }
                    }
                }
            }

            setContentView(webView)
            captureDeepLink(intent)
            webView.loadUrl(APP_URL)

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                window.decorView.post {
                    if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
                        != PackageManager.PERMISSION_GRANTED
                    ) {
                        runCatching {
                            notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                        }
                    }
                }
            }
        } catch (t: Throwable) {
            Log.e(TAG, "Startup error", t)
            val tv = TextView(this).apply {
                setBackgroundColor(Color.parseColor("#060608"))
                setTextColor(Color.parseColor("#F4F4F6"))
                setPadding(48, 96, 48, 48)
                textSize = 13f
                text = "Aether startup error:\n${t.javaClass.simpleName}: ${t.message}"
            }
            setContentView(tv)
        }
    }

    private fun serveLocalWebAsset(rawPath: String): WebResourceResponse {
        val cleanPath = rawPath.trimStart('/').ifEmpty { "index.html" }
        // Guard against path traversal and serve root-relative Vite assets from assets/www/
        val safePath = cleanPath.replace("..", "")
        val assetPath = if (safePath.startsWith("www/")) safePath else "www/$safePath"
        val headers = mapOf(
            "Access-Control-Allow-Origin" to "*",
            "Cache-Control" to "no-store",
        )
        return try {
            val stream = assets.open(assetPath)
            WebResourceResponse(guessMimeType(safePath), "UTF-8", 200, "OK", headers, stream)
        } catch (_: Exception) {
            // SPA fallback only for extensionless navigation routes
            if (!safePath.substringAfterLast('/').contains('.')) {
                runCatching {
                    WebResourceResponse(
                        "text/html",
                        "UTF-8",
                        200,
                        "OK",
                        headers,
                        assets.open("www/index.html"),
                    )
                }.getOrElse {
                    notFoundResponse(headers)
                }
            } else {
                Log.w(TAG, "Missing bundled asset: $assetPath")
                notFoundResponse(headers)
            }
        }
    }

    private fun notFoundResponse(headers: Map<String, String>): WebResourceResponse {
        return WebResourceResponse(
            "text/plain",
            "UTF-8",
            404,
            "Not Found",
            headers,
            ByteArrayInputStream(ByteArray(0)),
        )
    }

    private fun guessMimeType(path: String): String {
        return when (path.substringAfterLast('.', "").lowercase()) {
            "html", "htm" -> "text/html"
            "js", "mjs" -> "application/javascript"
            "css" -> "text/css"
            "json" -> "application/json"
            "png" -> "image/png"
            "jpg", "jpeg" -> "image/jpeg"
            "svg" -> "image/svg+xml"
            "webp" -> "image/webp"
            "ico" -> "image/x-icon"
            "woff2" -> "font/woff2"
            "woff" -> "font/woff"
            "ttf" -> "font/ttf"
            "wasm" -> "application/wasm"
            else -> "application/octet-stream"
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        captureDeepLink(intent)
    }

    private fun captureDeepLink(intent: Intent?) {
        val data = intent?.dataString?.trim().orEmpty()
        if (data.isEmpty()) return
        if (::webView.isInitialized && webView.progress == 100) {
            emitJsEvent("deepLink", JSONObject.quote(data))
        } else {
            pendingDeepLink = data
        }
    }

    fun ensureVpnPermissionAndStart(
        profileId: Long,
        configJson: String,
        nodeName: String,
        mtu: Int,
    ) {
        runOnUiThread {
            val prepare = VpnService.prepare(this)
            if (prepare != null) {
                pendingVpnStart = PendingVpnStart(profileId, configJson, nodeName, mtu)
                vpnPermissionLauncher.launch(prepare)
            } else {
                AetherVpnService.start(this, profileId, configJson, nodeName, mtu)
            }
        }
    }

    fun resolveJs(reqId: String, ok: Boolean, payloadJson: String) {
        val safeId = JSONObject.quote(reqId)
        val js = "window.__aetherAndroidResolve && window.__aetherAndroidResolve($safeId, $ok, $payloadJson);"
        runOnUiThread {
            if (::webView.isInitialized) {
                webView.evaluateJavascript(js, null)
            }
        }
    }

    fun emitJsEvent(eventName: String, payloadJson: String) {
        val safeEvent = JSONObject.quote(eventName)
        val js = "window.__aetherAndroidEvent && window.__aetherAndroidEvent($safeEvent, $payloadJson);"
        runOnUiThread {
            if (::webView.isInitialized) {
                webView.evaluateJavascript(js, null)
            }
        }
    }

    private fun buildFallbackDisconnectedStatus(): String {
        return JSONObject()
            .put("connectionState", "disconnected")
            .put("activeProfileId", store.getActiveProfileId() ?: JSONObject.NULL)
            .put("activeRouteProfileId", store.getActiveRouteProfileId())
            .put("coreVersion", AetherVpnService.coreVersion)
            .put(
                "modes",
                JSONObject()
                    .put("tunEnabled", true)
                    .put("systemProxyEnabled", false)
                    .put("allowLan", false),
            )
            .put(
                "liveStats",
                JSONObject()
                    .put("uptimeSeconds", 0)
                    .put(
                        "traffic",
                        JSONObject()
                            .put("uploadSpeedBps", 0)
                            .put("downloadSpeedBps", 0)
                            .put("totalUploadBytes", 0)
                            .put("totalDownloadBytes", 0),
                    )
                    .put("activeConnectionsCount", 0)
                    .put("memoryBytes", 0),
            )
            .toString()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        moveTaskToBack(true)
    }

    override fun onDestroy() {
        AetherVpnService.listener = null
        if (::webView.isInitialized) {
            webView.destroy()
        }
        super.onDestroy()
    }
}
