package app.aether.vpn

import android.content.Intent
import android.net.VpnService
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

class AetherTileService : TileService() {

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
            syncTileState(Tile.STATE_INACTIVE)
            return
        }

        val prepare = VpnService.prepare(this)
        val store = AetherStore(this)
        val profile = store.getLastActiveOrFirstProfile()
        if (prepare != null || profile == null) {
            val open = Intent(this, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            }
            startActivityAndCollapse(open)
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
        syncTileState(Tile.STATE_ACTIVE)
    }

    private fun syncTileState(forced: Int? = null) {
        val tile = qsTile ?: return
        val state = forced ?: when (AetherVpnService.connectionState) {
            "connected", "connecting" -> Tile.STATE_ACTIVE
            else -> Tile.STATE_INACTIVE
        }
        tile.state = state
        tile.label = if (state == Tile.STATE_ACTIVE) AetherVpnService.activeNodeName else "Aether"
        tile.updateTile()
    }
}
