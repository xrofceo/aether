package app.aether.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import androidx.core.app.NotificationCompat
import libv2ray.CoreCallbackHandler
import libv2ray.CoreController
import libv2ray.Libv2ray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.TimeUnit

class AetherVpnService : VpnService() {

    interface Listener {
        fun onStateChanged(state: String, profileId: Long?)
        fun onStatsUpdated(
            uptimeSeconds: Long,
            upSpeedBps: Long,
            downSpeedBps: Long,
            totalUp: Long,
            totalDown: Long,
        )
        fun onLog(level: String, source: String, message: String)
    }

    companion object {
        const val ACTION_START = "app.aether.vpn.ACTION_START"
        const val ACTION_STOP = "app.aether.vpn.ACTION_STOP"
        const val EXTRA_PROFILE_ID = "profile_id"
        const val EXTRA_CONFIG_JSON = "config_json"
        const val EXTRA_NODE_NAME = "node_name"
        const val EXTRA_MTU = "mtu"

        private const val CHANNEL_ID = "aether_vpn_channel"
        private const val NOTIFICATION_ID = 4001

        @Volatile var connectionState: String = "disconnected"
        @Volatile var activeProfileId: Long? = null
        @Volatile var activeNodeName: String = "Aether"
        @Volatile var uptimeStartMs: Long = 0L
        @Volatile var upSpeedBps: Long = 0L
        @Volatile var downSpeedBps: Long = 0L
        @Volatile var totalUpBytes: Long = 0L
        @Volatile var totalDownBytes: Long = 0L
        @Volatile var coreVersion: String = "Aether Core"
        @Volatile var listener: Listener? = null

        fun start(
            context: Context,
            profileId: Long,
            configJson: String,
            nodeName: String,
            mtu: Int,
        ) {
            val intent = Intent(context, AetherVpnService::class.java).apply {
                action = ACTION_START
                putExtra(EXTRA_PROFILE_ID, profileId)
                putExtra(EXTRA_CONFIG_JSON, configJson)
                putExtra(EXTRA_NODE_NAME, nodeName)
                putExtra(EXTRA_MTU, mtu)
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
        }

        fun stop(context: Context) {
            val intent = Intent(context, AetherVpnService::class.java).apply {
                action = ACTION_STOP
            }
            context.startService(intent)
        }
    }

    private var tunPfd: ParcelFileDescriptor? = null
    private var coreController: CoreController? = null
    private var statsExecutor: ScheduledExecutorService? = null
    private val worker = Executors.newSingleThreadExecutor()

    private var prevUp = 0L
    private var prevDown = 0L
    private var prevPollMs = 0L

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        ensureNotificationChannel()
        when (intent?.action) {
            ACTION_STOP -> {
                stopVpnInternal()
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_START -> {
                val profileId = intent.getLongExtra(EXTRA_PROFILE_ID, -1L)
                val configJson = intent.getStringExtra(EXTRA_CONFIG_JSON).orEmpty()
                val nodeName = intent.getStringExtra(EXTRA_NODE_NAME) ?: "Aether"
                val mtu = intent.getIntExtra(EXTRA_MTU, 1400).coerceIn(1200, 9000)

                if (configJson.isEmpty()) {
                    emitLog("error", "core", "Empty configuration received")
                    stopSelf()
                    return START_NOT_STICKY
                }

                activeProfileId = if (profileId >= 0) profileId else null
                activeNodeName = nodeName
                updateState("connecting")
                startForegroundCompat(buildNotification(nodeName, "Connecting..."))

                worker.execute {
                    startVpnInternal(configJson, nodeName, mtu)
                }
                return START_STICKY
            }
        }
        return START_NOT_STICKY
    }

    private fun startVpnInternal(configJson: String, nodeName: String, mtu: Int) {
        try {
            teardownCoreAndTun()
            ensureGeoAssets()
            Libv2ray.initCoreEnv(filesDir.absolutePath, "")
            coreVersion = runCatching { "Aether Core ${Libv2ray.checkVersionX()}" }.getOrDefault("Aether Core")

            val builder = Builder()
                .setSession("Aether")
                .setMtu(mtu)
                .addAddress("172.19.0.1", 30)
                .addRoute("0.0.0.0", 0)
                .addDnsServer("1.1.1.1")
                .addDnsServer("8.8.8.8")

            // Per-app split tunneling configured by user (Incy-style bypass / proxy-only).
            val appRouting = runCatching { AetherStore(this).getAppRouting() }.getOrNull()
            val routingMode = appRouting?.optString("mode", "bypass") ?: "bypass"
            val pkgArray = appRouting?.optJSONArray("packages")
            val selectedPackages = mutableListOf<String>()
            if (pkgArray != null) {
                for (i in 0 until pkgArray.length()) {
                    val pkg = pkgArray.optString(i).trim()
                    if (pkg.isNotEmpty() && pkg != packageName) {
                        selectedPackages.add(pkg)
                    }
                }
            }

            if (routingMode == "proxy" && selectedPackages.isNotEmpty()) {
                for (pkg in selectedPackages) {
                    runCatching { builder.addAllowedApplication(pkg) }
                }
            } else {
                // Always exclude self to prevent routing loops.
                runCatching { builder.addDisallowedApplication(packageName) }
                if (routingMode == "bypass") {
                    for (pkg in selectedPackages) {
                        runCatching { builder.addDisallowedApplication(pkg) }
                    }
                }
            }

            val pfd = builder.establish()
                ?: throw IllegalStateException("Failed to establish VPN TUN interface")
            tunPfd = pfd

            val controller = Libv2ray.newCoreController(object : CoreCallbackHandler {
                override fun startup(): Long {
                    emitLog("info", "core", "Tunnel started: $nodeName")
                    return 0L
                }

                override fun shutdown(): Long {
                    emitLog("info", "core", "Tunnel stopped")
                    return 0L
                }

                override fun onEmitStatus(code: Long, msg: String): Long {
                    if (msg.isNotBlank()) {
                        val lvl = if (code != 0L) "warn" else "info"
                        emitLog(lvl, "core", msg)
                    }
                    return 0L
                }
            })
            coreController = controller

            controller.startLoop(configJson, pfd.fd)
            uptimeStartMs = System.currentTimeMillis()
            prevUp = 0L
            prevDown = 0L
            prevPollMs = System.currentTimeMillis()
            updateState("connected")
            updateNotification(nodeName, "Connected")
            startStatsPolling(nodeName)
        } catch (t: Throwable) {
            emitLog("error", "tun", t.message ?: "VPN startup failed")
            teardownCoreAndTun()
            updateState("disconnected")
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
    }

    private fun startStatsPolling(nodeName: String) {
        statsExecutor?.shutdownNow()
        statsExecutor = Executors.newSingleThreadScheduledExecutor().also { exec ->
            exec.scheduleAtFixedRate({
                try {
                    val controller = coreController ?: return@scheduleAtFixedRate
                    if (!controller.isRunning) return@scheduleAtFixedRate
                    val raw = controller.queryAllOutboundTrafficStats().orEmpty()
                    val (upTotal, downTotal) = parseOutboundStats(raw)
                    val now = System.currentTimeMillis()
                    val dtSec = ((now - prevPollMs).coerceAtLeast(250L)) / 1000.0
                    if (prevPollMs > 0 && upTotal >= prevUp && downTotal >= prevDown) {
                        upSpeedBps = ((upTotal - prevUp) / dtSec).toLong().coerceAtLeast(0L)
                        downSpeedBps = ((downTotal - prevDown) / dtSec).toLong().coerceAtLeast(0L)
                    }
                    prevUp = upTotal
                    prevDown = downTotal
                    prevPollMs = now
                    totalUpBytes = upTotal
                    totalDownBytes = downTotal

                    val uptimeSec = if (uptimeStartMs > 0) (now - uptimeStartMs) / 1000L else 0L
                    listener?.onStatsUpdated(uptimeSec, upSpeedBps, downSpeedBps, totalUpBytes, totalDownBytes)

                    val speedText = "↓ ${formatSpeed(downSpeedBps)}   ↑ ${formatSpeed(upSpeedBps)}"
                    updateNotification(nodeName, speedText)
                } catch (_: Throwable) {
                    // Ignore transient polling hiccups while stopping.
                }
            }, 1000L, 1000L, TimeUnit.MILLISECONDS)
        }
    }

    private fun parseOutboundStats(raw: String): Pair<Long, Long> {
        if (raw.isBlank()) return 0L to 0L
        return runCatching {
            val obj = JSONObject(raw)
            var up = 0L
            var down = 0L
            val keys = obj.keys()
            while (keys.hasNext()) {
                val key = keys.next()
                val entry = obj.optJSONObject(key)
                if (entry != null) {
                    up += entry.optLong("uplink", 0L)
                    down += entry.optLong("downlink", 0L)
                } else {
                    val v = obj.optLong(key, 0L)
                    if (key.contains("uplink", true)) up += v
                    if (key.contains("downlink", true)) down += v
                }
            }
            up to down
        }.getOrDefault(0L to 0L)
    }

    private fun stopVpnInternal() {
        updateState("disconnecting")
        teardownCoreAndTun()
        uptimeStartMs = 0L
        upSpeedBps = 0L
        downSpeedBps = 0L
        updateState("disconnected")
        stopForeground(STOP_FOREGROUND_REMOVE)
    }

    private fun teardownCoreAndTun() {
        statsExecutor?.shutdownNow()
        statsExecutor = null
        runCatching { coreController?.stopLoop() }
        coreController = null
        runCatching { tunPfd?.close() }
        tunPfd = null
    }

    private fun ensureGeoAssets() {
        for (name in listOf("geoip.dat", "geosite.dat")) {
            val target = File(filesDir, name)
            if (target.exists() && target.length() > 1024) continue
            runCatching {
                assets.open(name).use { input ->
                    target.outputStream().use { output -> input.copyTo(output) }
                }
            }
        }
    }

    private fun updateState(next: String) {
        connectionState = next
        listener?.onStateChanged(next, activeProfileId)
        AetherTileService.requestRefresh(this)
        AetherWidgetProvider.refreshAll(this)
    }

    private fun emitLog(level: String, source: String, message: String) {
        listener?.onLog(level, source, message)
    }

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = getSystemService(NotificationManager::class.java) ?: return
            if (nm.getNotificationChannel(CHANNEL_ID) == null) {
                val ch = NotificationChannel(
                    CHANNEL_ID,
                    "Aether VPN",
                    NotificationManager.IMPORTANCE_LOW,
                ).apply {
                    description = "Active VPN tunnel status"
                    setShowBadge(false)
                }
                nm.createNotificationChannel(ch)
            }
        }
    }

    private fun buildNotification(title: String, text: String): Notification {
        val openIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val openPending = PendingIntent.getActivity(
            this,
            0,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val stopIntent = Intent(this, AetherVpnService::class.java).apply { action = ACTION_STOP }
        val stopPending = PendingIntent.getService(
            this,
            1,
            stopIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText(text)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setContentIntent(openPending)
            .addAction(0, "Disconnect", stopPending)
            .build()
    }

    private fun startForegroundCompat(notification: Notification) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun updateNotification(title: String, text: String) {
        val nm = getSystemService(NotificationManager::class.java) ?: return
        nm.notify(NOTIFICATION_ID, buildNotification(title, text))
    }

    private fun formatSpeed(bps: Long): String {
        val mb = bps / 1_000_000.0
        return if (mb >= 1.0) String.format("%.1f MB/s", mb)
        else String.format("%.0f KB/s", bps / 1000.0)
    }

    override fun onRevoke() {
        stopVpnInternal()
        super.onRevoke()
    }

    override fun onDestroy() {
        stopVpnInternal()
        worker.shutdownNow()
        super.onDestroy()
    }
}
