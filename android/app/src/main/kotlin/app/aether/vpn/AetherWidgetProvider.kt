package app.aether.vpn

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.net.VpnService
import android.widget.RemoteViews

class AetherWidgetProvider : AppWidgetProvider() {

    companion object {
        const val ACTION_TOGGLE = "app.aether.vpn.ACTION_WIDGET_TOGGLE"

        private val COLOR_TEXT_ACTIVE = Color.parseColor("#BFE6F2")
        private val COLOR_TEXT_MUTED = Color.parseColor("#9898A2")

        fun refreshAll(
            context: Context,
            forcedState: String? = null,
            forcedNodeName: String? = null,
        ) {
            val appContext = context.applicationContext
            val manager = AppWidgetManager.getInstance(appContext) ?: return
            val component = ComponentName(appContext, AetherWidgetProvider::class.java)
            val ids = manager.getAppWidgetIds(component)
            if (ids.isEmpty()) return
            val views = buildRemoteViews(appContext, forcedState, forcedNodeName)
            manager.updateAppWidget(ids, views)
        }

        private fun buildRemoteViews(
            context: Context,
            forcedState: String? = null,
            forcedNodeName: String? = null,
        ): RemoteViews {
            val connState = forcedState ?: AetherVpnService.connectionState
            val isActive = connState == "connected" || connState == "connecting"

            val nodeLabel = when {
                isActive -> (forcedNodeName ?: AetherVpnService.activeNodeName).ifBlank { "Aether" }
                else -> runCatching {
                    AetherStore(context).getLastActiveOrFirstProfile()?.name
                }.getOrNull().takeIf { !it.isNullOrBlank() } ?: "Standby"
            }

            val toggleIntent = Intent(context, AetherWidgetProvider::class.java).apply {
                action = ACTION_TOGGLE
            }
            val togglePending = PendingIntent.getBroadcast(
                context,
                200,
                toggleIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )

            val openIntent = Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            }
            val openPending = PendingIntent.getActivity(
                context,
                201,
                openIntent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )

            return RemoteViews(context.packageName, R.layout.widget_aether).apply {
                setTextViewText(R.id.widget_title, "Aether")
                setTextViewText(R.id.widget_node, nodeLabel)
                setImageViewResource(
                    R.id.widget_status_dot,
                    if (isActive) R.drawable.widget_dot_on else R.drawable.widget_dot_off,
                )
                setTextViewText(R.id.widget_toggle_btn, if (isActive) "ON" else "OFF")
                setTextColor(
                    R.id.widget_toggle_btn,
                    if (isActive) COLOR_TEXT_ACTIVE else COLOR_TEXT_MUTED,
                )
                setContentDescription(
                    R.id.widget_toggle_btn,
                    if (isActive) "Disconnect Aether VPN" else "Connect Aether VPN",
                )
                setOnClickPendingIntent(R.id.widget_root, openPending)
                setOnClickPendingIntent(R.id.widget_toggle_btn, togglePending)
            }
        }
    }

    override fun onUpdate(
        context: Context,
        appWidgetManager: AppWidgetManager,
        appWidgetIds: IntArray,
    ) {
        val views = buildRemoteViews(context.applicationContext)
        appWidgetManager.updateAppWidget(appWidgetIds, views)
    }

    override fun onReceive(context: Context, intent: Intent) {
        super.onReceive(context, intent)
        if (intent.action == ACTION_TOGGLE) {
            handleToggle(context.applicationContext)
        }
    }

    private fun handleToggle(context: Context) {
        if (AetherVpnService.connectionState == "connected" ||
            AetherVpnService.connectionState == "connecting"
        ) {
            AetherVpnService.stop(context)
            refreshAll(context, forcedState = "disconnecting")
            return
        }

        val prepare = VpnService.prepare(context)
        val store = AetherStore(context)
        val profile = store.getLastActiveOrFirstProfile()
        if (prepare != null || profile == null) {
            openMainActivity(context)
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
        }.getOrNull()

        if (configJson == null) {
            openMainActivity(context)
            return
        }

        AetherVpnService.start(
            context,
            profile.id,
            configJson,
            profile.name,
            settings.optInt("mtu", 1400),
        )
        refreshAll(context, forcedState = "connecting", forcedNodeName = profile.name)
    }

    private fun openMainActivity(context: Context) {
        val open = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        runCatching { context.startActivity(open) }
    }
}
