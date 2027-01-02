package app.aether.vpn

import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

class AetherTileService : TileService() {

    companion object {
        fun requestRefresh(context: Context) {
            runCatching {
                val appContext = context.applicationContext
                requestListeningState(
                    appContext,
                    ComponentName(appContext, AetherTileService::class.java),
                )
            }
        }
    }

    override fun onStartListening() {
        super.onStartListening()
        syncTileState()
    }

    override fun onClick() {
        super.onClick()
        if (AetherVpnService.connectionState == "connected" ||
            AetherVpnService.connectionState == "connecting"
        ) {
            AetherVpnService.stop(this)
            syncTileState("disconnecting")
            return
        }

        val prepare = VpnService.prepare(this)
        val store = AetherStore(this)
        val profile = store.getLastActiveOrFirstProfile()
        if (prepare != null || profile == null) {
            val open = Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            }
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                val pending = PendingIntent.getActivity(
                    this,
                    100,
                    open,
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
                )
                startActivityAndCollapse(pending)
            } else {
                @Suppress("DEPRECATION")
                startActivityAndCollapse(open)
            }
            return
        }

        val route = store.getActiveRoute()
        val settings = store.getSettingsObj()
        val configJson = runCatching {
            AetherConfigBuilder.buildFullConfigJson(
                profileUri = profile.uri,
                routeSimpleDirect = route.optJSONObject("simple")?.optString("direct").orEmpty(),
                routeSimpleProxy = route.optJSONObject("simple")?.optString("proxy").orEmpty(),
                routeSimpleBlock = route.optJSONObject("simple")?.optString("block").orEmpty(),
                defaultOutbound = route.optInt("defaultOutbound", -1),
                remoteDns = settings.optString("remoteDns", "1.1.1.1"),
                directDns = settings.optString("directDns", "77.88.8.8"),
                logLevel = settings.optString("logLevel", "warning"),
                mixedPort = settings.optInt("inboundMixedPort", 2080),
                mtu = settings.optInt("mtu", 1400),
            )
        }.getOrNull() ?: return

        AetherVpnService.start(
            this,
            profile.id,
            configJson,
            profile.name,
            settings.optInt("mtu", 1400),
        )
        syncTileState("connecting", profile.name)
    }

    private fun syncTileState(forcedState: String? = null, forcedNodeName: String? = null) {
        val tile = qsTile ?: return
        val connState = forcedState ?: AetherVpnService.connectionState
        val isActive = connState == "connected" || connState == "connecting"
        tile.state = if (isActive) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.label = if (isActive) {
            (forcedNodeName ?: AetherVpnService.activeNodeName).ifBlank { "Aether" }
        } else {
            "Aether"
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = when (connState) {
                "connected" -> "Connected"
                "connecting" -> "Connecting..."
                else -> "Standby"
            }
        }
        tile.updateTile()
    }
}
