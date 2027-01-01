package app.aether.vpn

import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.drawable.Drawable
import android.util.Base64
import java.io.ByteArrayOutputStream
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.webkit.JavascriptInterface
import androidx.core.app.NotificationCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import libv2ray.Libv2ray
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.URL
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean

class AndroidBridge(
    private val activity: MainActivity,
    private val store: AetherStore,
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val cancelUrlTestFlag = AtomicBoolean(false)

    init {
        AetherVpnService.listener = object : AetherVpnService.Listener {
            override fun onStateChanged(state: String, profileId: Long?) {
                activity.emitJsEvent("status", buildStatusJson().toString())
            }

            override fun onStatsUpdated(
                uptimeSeconds: Long,
                upSpeedBps: Long,
                downSpeedBps: Long,
                totalUp: Long,
                totalDown: Long,
            ) {
                val stats = JSONObject()
                    .put("uptimeSeconds", uptimeSeconds)
                    .put(
                        "traffic",
                        JSONObject()
                            .put("uploadSpeedBps", upSpeedBps)
                            .put("downloadSpeedBps", downSpeedBps)
                            .put("totalUploadBytes", totalUp)
                            .put("totalDownloadBytes", totalDown),
                    )
                    .put("activeConnectionsCount", 0)
                    .put("memoryBytes", 0)
                activity.emitJsEvent("stats", stats.toString())
            }

            override fun onLog(level: String, source: String, message: String) {
                val entry = store.addLog(level, source, message)
                activity.emitJsEvent("logs", entry.toString())
            }
        }
    }

    @JavascriptInterface
    fun isAvailable(): Boolean = true

    @JavascriptInterface
    fun haptic() {
        runCatching {
            val vibrator = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                (activity.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager)?.defaultVibrator
            } else {
                @Suppress("DEPRECATION")
                activity.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
            } ?: return
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                vibrator.vibrate(VibrationEffect.createOneShot(12, VibrationEffect.DEFAULT_AMPLITUDE))
            } else {
                @Suppress("DEPRECATION")
                vibrator.vibrate(12)
            }
        }
    }

    @JavascriptInterface
    fun call(reqId: String, method: String, argsJson: String) {
        scope.launch {
            try {
                val args = runCatching {
                    if (argsJson.isBlank()) JSONObject() else JSONObject(argsJson)
                }.getOrDefault(JSONObject())
                val result = handleMethod(method, args)
                val payload = when (result) {
                    null -> "null"
                    is JSONObject, is JSONArray -> result.toString()
                    is String -> JSONObject.quote(result)
                    is Boolean, is Number -> result.toString()
                    else -> JSONObject.quote(result.toString())
                }
                activity.resolveJs(reqId, true, payload)
            } catch (t: Throwable) {
                val err = JSONObject.quote(t.message ?: "Operation failed")
                activity.resolveJs(reqId, false, err)
            }
        }
    }

    private fun handleMethod(method: String, args: JSONObject): Any? {
        return when (method) {
            "getStatus" -> buildStatusJson()

            "connect" -> {
                val profileId = args.optLong("profileId", -1L)
                val profile = store.getProfile(profileId)
                    ?: throw IllegalArgumentException("Profile not found")
                store.setActiveProfileId(profile.id)
                val route = store.getActiveRoute()
                val settings = store.getSettingsObj()
                val mtu = settings.optInt("mtu", 1400)
                val configJson = AetherConfigBuilder.buildFullConfigJson(
                    profileUri = profile.uri,
                    routeSimpleDirect = route.optJSONObject("simple")?.optString("direct").orEmpty(),
                    routeSimpleProxy = route.optJSONObject("simple")?.optString("proxy").orEmpty(),
                    routeSimpleBlock = route.optJSONObject("simple")?.optString("block").orEmpty(),
                    defaultOutbound = route.optInt("defaultOutbound", -1),
                    remoteDns = settings.optString("remoteDns", "1.1.1.1"),
                    directDns = settings.optString("directDns", "77.88.8.8"),
                    logLevel = settings.optString("logLevel", "warning"),
                    mixedPort = settings.optInt("inboundMixedPort", 2080),
                    mtu = mtu,
                )
                activity.ensureVpnPermissionAndStart(profile.id, configJson, profile.name, mtu)
                buildStatusJson()
            }

            "disconnect" -> {
                AetherVpnService.stop(activity)
                buildStatusJson()
            }

            "setModes" -> {
                JSONObject()
                    .put("tunEnabled", true)
                    .put("systemProxyEnabled", false)
                    .put("allowLan", false)
            }

            "listGroups" -> store.listGroupsDto()

            "listProfiles" -> {
                val gid = if (args.has("groupId") && !args.isNull("groupId")) args.optLong("groupId") else null
                store.listProfilesDto(gid)
            }

            "importProfile" -> {
                val uri = args.optString("uri").trim()
                val gid = if (args.has("groupId") && !args.isNull("groupId")) args.optLong("groupId") else null
                val stored = store.importProfile(uri, gid)
                store.addLog("info", "core", "Imported profile: ${stored.name}")
                stored.toDto()
            }

            "deleteProfile" -> {
                store.deleteProfile(args.optLong("profileId"))
                null
            }

            "addGroup" -> {
                val name = args.optString("name")
                val url = if (args.has("url") && !args.isNull("url")) args.optString("url") else null
                val group = store.addGroup(name, url)
                if (!url.isNullOrBlank()) {
                    val gid = group.optLong("id")
                    val fetched = SubscriptionFetcher.fetch(url)
                    return store.replaceGroupProfiles(gid, fetched.uris)
                }
                group
            }

            "updateSubscription" -> {
                val gid = args.optLong("groupId")
                val url = store.getGroupUrl(gid)
                    ?: throw IllegalArgumentException("Group has no subscription URL")
                val fetched = SubscriptionFetcher.fetch(url)
                store.addLog("info", "core", "Synced ${fetched.uris.size} nodes from subscription")
                store.replaceGroupProfiles(gid, fetched.uris)
            }

            "deleteGroup" -> {
                store.deleteGroup(args.optLong("groupId"))
                null
            }

            "listRouteProfiles" -> store.listRoutesDto()
            "setActiveRouteProfile" -> store.setActiveRoute(args.optLong("routeProfileId"))
            "createRouteProfile" -> store.createRouteProfile(
                args.optString("name"),
                args.optInt("defaultOutbound", -1),
            )
            "updateRouteSimple" -> {
                val rid = args.optLong("routeProfileId")
                val simple = args.optJSONObject("simple") ?: JSONObject()
                val defOut = if (args.has("defaultOutbound") && !args.isNull("defaultOutbound")) {
                    args.optInt("defaultOutbound")
                } else {
                    null
                }
                store.updateRouteSimple(rid, simple, defOut)
            }
            "deleteRouteProfile" -> {
                store.deleteRouteProfile(args.optLong("routeProfileId"))
                null
            }
            "saveRouteRule" -> store.saveRouteRule(
                args.optLong("routeProfileId"),
                args.optJSONObject("rule") ?: JSONObject(),
            )

            "updateRuleSets" -> "Rule-sets bundled with Aether Core"
            "updateGeoAssets" -> "Geo assets ready (geoip.dat / geosite.dat)"

            "startUrlTest" -> runUrlTest(args)
            "cancelUrlTest" -> {
                cancelUrlTestFlag.set(true)
                null
            }

            "getLiveStats" -> buildLiveStatsJson()
            "listConnections" -> JSONArray()
            "closeConnection" -> null

            "getLogs" -> {
                val limit = if (args.has("limit") && !args.isNull("limit")) args.optInt("limit") else null
                store.getLogs(limit)
            }
            "clearLogs" -> {
                store.clearLogs()
                null
            }

            "getSettings" -> store.getSettingsObj()
            "updateSettings" -> store.updateSettings(args.optJSONObject("patch") ?: JSONObject())
            "registerWarp" -> JSONObject().put("registered", false).put("endpoint", "")
            "restartCore" -> {
                if (AetherVpnService.connectionState == "connected") {
                    val pid = AetherVpnService.activeProfileId ?: store.getActiveProfileId()
                    if (pid != null) {
                        handleMethod("connect", JSONObject().put("profileId", pid))
                    }
                }
                null
            }
            "exportBackup" -> store.exportBackup()
            "restoreBackup" -> {
                store.restoreBackup(args.optString("json"))
                null
            }

            "fetchSubscriptionInfo" -> {
                val url = args.optString("url")
                SubscriptionFetcher.fetchUserInfoOnly(url)
            }

            "checkIpDiagnostics" -> runIpDiagnostics()
            "runQuickSpeedtest" -> runQuickSpeedtest()
            "probeProxyThroughput" -> probeProxyThroughput(args.optLong("bytes", 2_000_000L))

            "showNotification" -> {
                showSimpleNotification(
                    args.optString("title", "Aether"),
                    args.optString("body", ""),
                )
                null
            }

            "shareText" -> {
                val text = args.optString("text")
                activity.runOnUiThread {
                    val send = Intent(Intent.ACTION_SEND).apply {
                        type = "text/plain"
                        putExtra(Intent.EXTRA_TEXT, text)
                    }
                    activity.startActivity(Intent.createChooser(send, "Share"))
                }
                null
            }

            "copyClipboard" -> {
                val text = args.optString("text")
                val cm = activity.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                cm?.setPrimaryClip(ClipData.newPlainText("Aether", text))
                null
            }

            "readClipboard" -> {
                val cm = activity.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                cm?.primaryClip?.getItemAt(0)?.coerceToText(activity)?.toString().orEmpty()
            }

            "listInstalledApps" -> listInstalledAppsJson()

            "getAppRouting" -> store.getAppRouting()

            "setAppRouting" -> {
                val mode = args.optString("mode", "bypass")
                val hideSystem = args.optBoolean("hideSystem", true)
                val pkgs = mutableListOf<String>()
                val arr = args.optJSONArray("packages")
                if (arr != null) {
                    for (i in 0 until arr.length()) {
                        val pkg = arr.optString(i).trim()
                        if (pkg.isNotEmpty()) pkgs.add(pkg)
                    }
                }
                store.setAppRouting(mode, pkgs, hideSystem)
            }

            else -> throw IllegalArgumentException("Unknown bridge method: $method")
        }
    }

    private fun runUrlTest(args: JSONObject): JSONObject {
        cancelUrlTestFlag.set(false)
        val jobId = UUID.randomUUID().toString()
        val settings = store.getSettingsObj()
        val testUrl = settings.optString("testUrl", "https://www.gstatic.com/generate_204")
        val allProfiles = store.getStoredProfiles()
        val filterIds = mutableSetOf<Long>()
        val idsArr = args.optJSONArray("profileIds")
        if (idsArr != null && idsArr.length() > 0) {
            for (i in 0 until idsArr.length()) filterIds.add(idsArr.optLong(i))
        }
        val targets = if (filterIds.isNotEmpty()) {
            allProfiles.filter { it.id in filterIds }
        } else {
            allProfiles
        }

        val resultsArr = JSONArray()
        var completed = 0
        for (p in targets) {
            if (cancelUrlTestFlag.get()) break
            val resObj = JSONObject().put("profileId", p.id)
            try {
                val cfg = AetherConfigBuilder.buildTestConfigJson(p.uri)
                val delay = Libv2ray.measureOutboundDelay(cfg, testUrl, 4500L)
                if (delay > 0) {
                    store.updateProfileLatency(p.id, delay)
                    resObj.put("latencyMs", delay)
                } else {
                    store.updateProfileLatency(p.id, null)
                    resObj.put("latencyMs", JSONObject.NULL)
                }
            } catch (t: Throwable) {
                store.updateProfileLatency(p.id, null)
                resObj.put("latencyMs", JSONObject.NULL)
                resObj.put("error", t.message ?: "timeout")
            }
            resultsArr.put(resObj)
            completed += 1

            val progress = JSONObject()
                .put("jobId", jobId)
                .put("status", if (completed < targets.size) "running" else "completed")
                .put("completedCount", completed)
                .put("totalCount", targets.size)
                .put("results", resultsArr)
            activity.emitJsEvent("urlTest", progress.toString())
        }

        return JSONObject()
            .put("jobId", jobId)
            .put("status", if (cancelUrlTestFlag.get()) "cancelled" else "completed")
            .put("completedCount", completed)
            .put("totalCount", targets.size)
            .put("results", resultsArr)
    }

    private fun runIpDiagnostics(): JSONObject {
        val port = store.getSettingsObj().optInt("inboundMixedPort", 2080)
        val proxyRes = fetchIpInfo(viaProxyPort = if (AetherVpnService.connectionState == "connected") port else null)
        return JSONObject()
            .put("directIp", JSONObject.NULL)
            .put("directCountry", JSONObject.NULL)
            .put("proxyIp", proxyRes?.optString("query") ?: JSONObject.NULL)
            .put("proxyCountry", proxyRes?.optString("country") ?: JSONObject.NULL)
            .put("proxyIsp", proxyRes?.optString("isp") ?: JSONObject.NULL)
            .put("dnsLeakWarning", false)
            .put("latencyMs", proxyRes?.optLong("latencyMs") ?: JSONObject.NULL)
            .put("error", if (proxyRes == null) "Could not reach IP diagnostic service" else JSONObject.NULL)
    }

    private fun fetchIpInfo(viaProxyPort: Int?): JSONObject? {
        return runCatching {
            val start = System.currentTimeMillis()
            val url = URL("http://ip-api.com/json/?fields=query,country,isp,status")
            val conn = (if (viaProxyPort != null) {
                url.openConnection(Proxy(Proxy.Type.HTTP, InetSocketAddress("127.0.0.1", viaProxyPort)))
            } else {
                url.openConnection()
            }) as HttpURLConnection
            conn.connectTimeout = 6000
            conn.readTimeout = 6000
            try {
                val body = conn.inputStream.bufferedReader().use { it.readText() }
                JSONObject(body).put("latencyMs", System.currentTimeMillis() - start)
            } finally {
                conn.disconnect()
            }
        }.getOrNull()
    }

    private fun runQuickSpeedtest(): JSONObject {
        val bytesTarget = 5_000_000L
        val res = probeProxyThroughput(bytesTarget)
        return JSONObject()
            .put("downloadMbps", res.optDouble("downloadMbps", 0.0))
            .put("bytesDownloaded", res.optLong("bytesDownloaded", 0L))
            .put("durationMs", res.optLong("durationMs", 0L))
            .put("latencyMs", 0)
    }

    private fun probeProxyThroughput(bytes: Long): JSONObject {
        val clamped = bytes.coerceIn(250_000L, 10_000_000L)
        val port = store.getSettingsObj().optInt("inboundMixedPort", 2080)
        val started = System.currentTimeMillis()
        return runCatching {
            val url = URL("https://speed.cloudflare.com/__down?bytes=$clamped")
            val conn = (if (AetherVpnService.connectionState == "connected") {
                url.openConnection(Proxy(Proxy.Type.HTTP, InetSocketAddress("127.0.0.1", port)))
            } else {
                url.openConnection()
            }) as HttpURLConnection
            conn.connectTimeout = 6000
            conn.readTimeout = 6000
            var total = 0L
            var firstByteAt = 0L
            try {
                val buf = ByteArray(16 * 1024)
                conn.inputStream.use { input ->
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        if (firstByteAt == 0L) firstByteAt = System.currentTimeMillis()
                        total += n
                    }
                }
            } finally {
                conn.disconnect()
            }
            val durMs = (System.currentTimeMillis() - (if (firstByteAt > 0) firstByteAt else started)).coerceAtLeast(1L)
            val mbps = Math.round(((total * 8.0) / (durMs / 1000.0) / 1_000_000.0) * 10.0) / 10.0
            JSONObject()
                .put("downloadMbps", mbps)
                .put("durationMs", durMs)
                .put("bytesDownloaded", total)
                .put("error", JSONObject.NULL)
        }.getOrElse { t ->
            JSONObject()
                .put("downloadMbps", 0.0)
                .put("durationMs", System.currentTimeMillis() - started)
                .put("bytesDownloaded", 0L)
                .put("error", t.message ?: "Probe failed")
        }
    }

    private fun buildLiveStatsJson(): JSONObject {
        val uptimeSec = if (AetherVpnService.connectionState == "connected" && AetherVpnService.uptimeStartMs > 0) {
            (System.currentTimeMillis() - AetherVpnService.uptimeStartMs) / 1000L
        } else {
            0L
        }
        return JSONObject()
            .put("uptimeSeconds", uptimeSec)
            .put(
                "traffic",
                JSONObject()
                    .put("uploadSpeedBps", AetherVpnService.upSpeedBps)
                    .put("downloadSpeedBps", AetherVpnService.downSpeedBps)
                    .put("totalUploadBytes", AetherVpnService.totalUpBytes)
                    .put("totalDownloadBytes", AetherVpnService.totalDownBytes),
            )
            .put("activeConnectionsCount", 0)
            .put("memoryBytes", 0)
    }

    private fun buildStatusJson(): JSONObject {
        val activeId = AetherVpnService.activeProfileId ?: store.getActiveProfileId()
        return JSONObject()
            .put("connectionState", AetherVpnService.connectionState)
            .put("activeProfileId", activeId ?: JSONObject.NULL)
            .put("activeRouteProfileId", store.getActiveRouteProfileId())
            .put("coreVersion", AetherVpnService.coreVersion)
            .put(
                "modes",
                JSONObject()
                    .put("tunEnabled", true)
                    .put("systemProxyEnabled", false)
                    .put("allowLan", false),
            )
            .put("liveStats", buildLiveStatsJson())
    }

    private fun listInstalledAppsJson(): JSONArray {
        val pm = activity.packageManager
        val selfPkg = activity.packageName
        val apps = pm.getInstalledApplications(0)
        val entries = mutableListOf<Triple<String, Boolean, JSONObject>>()

        for (info in apps) {
            val pkg = info.packageName ?: continue
            if (pkg == selfPkg) continue
            val isSystem = (info.flags and ApplicationInfo.FLAG_SYSTEM) != 0 &&
                (info.flags and ApplicationInfo.FLAG_UPDATED_SYSTEM_APP) == 0
            val label = runCatching { pm.getApplicationLabel(info).toString().trim() }
                .getOrDefault(pkg)
                .ifEmpty { pkg }
            val iconDataUrl = runCatching { drawableToDataUrl(pm.getApplicationIcon(info)) }.getOrNull()
            val obj = JSONObject()
                .put("packageName", pkg)
                .put("name", label)
                .put("isSystem", isSystem)
                .put("icon", iconDataUrl ?: JSONObject.NULL)
            entries.add(Triple(label.lowercase(), isSystem, obj))
        }

        entries.sortWith(compareBy<Triple<String, Boolean, JSONObject>> { it.second }.thenBy { it.first })
        val out = JSONArray()
        for ((_, _, obj) in entries) out.put(obj)
        return out
    }

    private fun drawableToDataUrl(drawable: Drawable): String {
        val size = 56
        val bitmap = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        drawable.setBounds(0, 0, size, size)
        drawable.draw(canvas)
        val baos = ByteArrayOutputStream()
        bitmap.compress(Bitmap.CompressFormat.PNG, 85, baos)
        bitmap.recycle()
        val b64 = Base64.encodeToString(baos.toByteArray(), Base64.NO_WRAP)
        return "data:image/png;base64,$b64"
    }

    private fun showSimpleNotification(title: String, body: String) {
        val nm = activity.getSystemService(NotificationManager::class.java) ?: return
        val chId = "aether_alerts"
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && nm.getNotificationChannel(chId) == null) {
            nm.createNotificationChannel(
                NotificationChannel(chId, "Aether Alerts", NotificationManager.IMPORTANCE_DEFAULT),
            )
        }
        val n = NotificationCompat.Builder(activity, chId)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText(body)
            .setAutoCancel(true)
            .build()
        nm.notify((System.currentTimeMillis() and 0x7FFF).toInt(), n)
    }
}
