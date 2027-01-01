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
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.webkit.WebViewAssetLoader
import org.json.JSONObject

class MainActivity : AppCompatActivity() {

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

        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.statusBarColor = Color.parseColor("#060608")
        window.navigationBarColor = Color.parseColor("#060608")
        WindowInsetsControllerCompat(window, window.decorView).apply {
            isAppearanceLightStatusBars = false
            isAppearanceLightNavigationBars = false
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED
            ) {
                notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }

        store = AetherStore(this)
        bridge = AndroidBridge(this, store)

        val assetLoader = WebViewAssetLoader.Builder()
            .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this))
            .build()

        webView = WebView(this).apply {
            setBackgroundColor(Color.parseColor("#060608"))
            isVerticalScrollBarEnabled = false
            isHorizontalScrollBarEnabled = false
            overScrollMode = WebView.OVER_SCROLL_NEVER
            setLayerType(WebView.LAYER_TYPE_HARDWARE, null)

            settings.apply {
                javaScriptEnabled = true
                domStorageEnabled = true
                databaseEnabled = true
                allowFileAccess = false
                allowContentAccess = true
                mediaPlaybackRequiresUserGesture = false
                cacheMode = WebSettings.LOAD_DEFAULT
                mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
                setSupportMultipleWindows(false)
            }

            addJavascriptInterface(bridge, "AndroidBridge")

            webViewClient = object : WebViewClient() {
                override fun shouldInterceptRequest(
                    view: WebView,
                    request: WebResourceRequest,
                ): WebResourceResponse? = assetLoader.shouldInterceptRequest(request.url)

                override fun onPageFinished(view: WebView?, url: String?) {
                    super.onPageFinished(view, url)
                    pendingDeepLink?.let { link ->
                        pendingDeepLink = null
                        emitJsEvent("deepLink", JSONObject.quote(link))
                    }
                }
            }

            webChromeClient = object : WebChromeClient() {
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
        webView.loadUrl("https://appassets.androidplatform.net/assets/www/index.html")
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
