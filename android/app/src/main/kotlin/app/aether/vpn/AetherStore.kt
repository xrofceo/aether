package app.aether.vpn

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

data class StoredProfile(
    val id: Long,
    val groupId: Long,
    val name: String,
    val countryCode: String,
    val city: String,
    val protocol: String,
    val address: String,
    val port: Int,
    val latencyMs: Long?,
    val uploadBytes: Long,
    val downloadBytes: Long,
    val uri: String,
) {
    fun toDto(): JSONObject = JSONObject()
        .put("id", id)
        .put("groupId", groupId)
        .put("name", name)
        .put("countryCode", countryCode)
        .put("city", city)
        .put("protocol", protocol)
        .put("address", address)
        .put("port", port)
        .put("latencyMs", latencyMs ?: JSONObject.NULL)
        .put("uploadBytes", uploadBytes)
        .put("downloadBytes", downloadBytes)
        .put("shareLink", uri)
}

class AetherStore(context: Context) {
    private val file = File(context.filesDir, "aether_store.json")
    private val lock = Any()
    private var root: JSONObject = loadLocked()

    private fun loadLocked(): JSONObject {
        if (file.exists()) {
            val loaded = runCatching { JSONObject(file.readText(Charsets.UTF_8)) }.getOrNull()
            if (loaded != null) return loaded
        }
        return defaultRoot()
    }

    private fun defaultRoot(): JSONObject {
        val defaultGroup = JSONObject()
            .put("id", 1L)
            .put("name", "Default")
            .put("url", JSONObject.NULL)
            .put("lastUpdatedAt", JSONObject.NULL)
            .put("isSubscription", false)

        val defaultRoute = JSONObject()
            .put("id", 1L)
            .put("name", "Default")
            .put("description", "Default routing profile")
            .put("isActive", true)
            .put("rules", JSONArray())
            .put(
                "simple",
                JSONObject()
                    .put("proxy", "")
                    .put("direct", "")
                    .put("block", "")
                    .put("warpBypass", ""),
            )
            .put("defaultOutbound", -1)
            .put("kind", "simple")

        val settings = JSONObject()
            .put("inboundMixedPort", 2080)
            .put("remoteDns", "1.1.1.1")
            .put("directDns", "77.88.8.8")
            .put("mtu", 1400)
            .put("strictRoute", false)
            .put("logLevel", "warning")
            .put("autoConnect", false)
            .put("startMinimized", false)
            .put("testUrl", "https://www.gstatic.com/generate_204")
            .put("killSwitch", false)
            .put("warpEnabled", false)
            .put("warpRegistered", false)

        return JSONObject()
            .put("nextGroupId", 2L)
            .put("nextProfileId", 1L)
            .put("nextRouteId", 2L)
            .put("nextLogId", 1L)
            .put("activeProfileId", JSONObject.NULL)
            .put("activeRouteProfileId", 1L)
            .put("groups", JSONArray().put(defaultGroup))
            .put("profiles", JSONArray())
            .put("routes", JSONArray().put(defaultRoute))
            .put("settings", settings)
            .put("logs", JSONArray())
    }

    private fun saveLocked() {
        runCatching {
            file.writeText(root.toString(), Charsets.UTF_8)
        }
    }

    fun getActiveProfileId(): Long? = synchronized(lock) {
        if (root.isNull("activeProfileId")) null else root.optLong("activeProfileId")
    }

    fun setActiveProfileId(id: Long?) = synchronized(lock) {
        root.put("activeProfileId", id ?: JSONObject.NULL)
        saveLocked()
    }

    fun getActiveRouteProfileId(): Long = synchronized(lock) {
        root.optLong("activeRouteProfileId", 1L)
    }

    fun getSettingsObj(): JSONObject = synchronized(lock) {
        JSONObject(root.optJSONObject("settings")?.toString() ?: "{}")
    }

    fun updateSettings(patch: JSONObject): JSONObject = synchronized(lock) {
        val current = root.optJSONObject("settings") ?: JSONObject()
        val keys = patch.keys()
        while (keys.hasNext()) {
            val k = keys.next()
            current.put(k, patch.get(k))
        }
        root.put("settings", current)
        saveLocked()
        JSONObject(current.toString())
    }

    fun listGroupsDto(): JSONArray = synchronized(lock) {
        val groups = root.optJSONArray("groups") ?: JSONArray()
        val profiles = root.optJSONArray("profiles") ?: JSONArray()
        val counts = mutableMapOf<Long, Int>()
        for (i in 0 until profiles.length()) {
            val p = profiles.optJSONObject(i) ?: continue
            val gid = p.optLong("groupId", 1L)
            counts[gid] = (counts[gid] ?: 0) + 1
        }
        val out = JSONArray()
        for (i in 0 until groups.length()) {
            val g = groups.optJSONObject(i) ?: continue
            val gid = g.optLong("id")
            val copy = JSONObject(g.toString())
            copy.put("profileCount", counts[gid] ?: 0)
            out.put(copy)
        }
        out
    }

    fun addGroup(name: String, url: String?): JSONObject = synchronized(lock) {
        val gid = root.optLong("nextGroupId", 2L)
        root.put("nextGroupId", gid + 1)
        val cleanUrl = url?.trim()?.takeIf { it.isNotEmpty() }
        val g = JSONObject()
            .put("id", gid)
            .put("name", name.trim().ifEmpty { "Group $gid" })
            .put("url", cleanUrl ?: JSONObject.NULL)
            .put("lastUpdatedAt", if (cleanUrl != null) isoNow() else JSONObject.NULL)
            .put("isSubscription", cleanUrl != null)
        val groups = root.optJSONArray("groups") ?: JSONArray()
        groups.put(g)
        root.put("groups", groups)
        saveLocked()
        JSONObject(g.toString()).put("profileCount", 0)
    }

    fun getGroupUrl(groupId: Long): String? = synchronized(lock) {
        val groups = root.optJSONArray("groups") ?: return null
        for (i in 0 until groups.length()) {
            val g = groups.optJSONObject(i) ?: continue
            if (g.optLong("id") == groupId && !g.isNull("url")) {
                return g.optString("url").takeIf { it.isNotBlank() }
            }
        }
        null
    }

    fun replaceGroupProfiles(groupId: Long, uris: List<String>): JSONObject = synchronized(lock) {
        val profiles = root.optJSONArray("profiles") ?: JSONArray()
        val kept = JSONArray()
        for (i in 0 until profiles.length()) {
            val p = profiles.optJSONObject(i) ?: continue
            if (p.optLong("groupId") != groupId) kept.put(p)
        }
        var added = 0
        for (raw in uris) {
            val parsed = AetherConfigBuilder.parseUri(raw) ?: continue
            val pid = root.optLong("nextProfileId", 1L)
            root.put("nextProfileId", pid + 1)
            kept.put(
                JSONObject()
                    .put("id", pid)
                    .put("groupId", groupId)
                    .put("name", parsed.name)
                    .put("countryCode", parsed.countryCode)
                    .put("city", parsed.city)
                    .put("protocol", parsed.protocol)
                    .put("address", parsed.address)
                    .put("port", parsed.port)
                    .put("latencyMs", JSONObject.NULL)
                    .put("uploadBytes", 0L)
                    .put("downloadBytes", 0L)
                    .put("uri", parsed.uri),
            )
            added += 1
        }
        root.put("profiles", kept)

        val groups = root.optJSONArray("groups") ?: JSONArray()
        var targetGroup = JSONObject()
        for (i in 0 until groups.length()) {
            val g = groups.optJSONObject(i) ?: continue
            if (g.optLong("id") == groupId) {
                g.put("lastUpdatedAt", isoNow())
                targetGroup = JSONObject(g.toString()).put("profileCount", added)
                break
            }
        }
        saveLocked()
        targetGroup
    }

    fun deleteGroup(groupId: Long) = synchronized(lock) {
        val groups = root.optJSONArray("groups") ?: JSONArray()
        val nextGroups = JSONArray()
        for (i in 0 until groups.length()) {
            val g = groups.optJSONObject(i) ?: continue
            if (g.optLong("id") != groupId) nextGroups.put(g)
        }
        root.put("groups", nextGroups)

        val profiles = root.optJSONArray("profiles") ?: JSONArray()
        val nextProfiles = JSONArray()
        for (i in 0 until profiles.length()) {
            val p = profiles.optJSONObject(i) ?: continue
            if (p.optLong("groupId") != groupId) nextProfiles.put(p)
        }
        root.put("profiles", nextProfiles)
        saveLocked()
    }

    fun listProfilesDto(groupId: Long? = null): JSONArray = synchronized(lock) {
        val profiles = root.optJSONArray("profiles") ?: JSONArray()
        val out = JSONArray()
        for (i in 0 until profiles.length()) {
            val p = profiles.optJSONObject(i) ?: continue
            if (groupId != null && p.optLong("groupId") != groupId) continue
            val copy = JSONObject(p.toString())
            copy.put("shareLink", p.optString("uri"))
            copy.remove("uri")
            out.put(copy)
        }
        out
    }

    fun getStoredProfiles(): List<StoredProfile> = synchronized(lock) {
        val profiles = root.optJSONArray("profiles") ?: JSONArray()
        val out = mutableListOf<StoredProfile>()
        for (i in 0 until profiles.length()) {
            val p = profiles.optJSONObject(i) ?: continue
            out.add(
                StoredProfile(
                    id = p.optLong("id"),
                    groupId = p.optLong("groupId", 1L),
                    name = p.optString("name"),
                    countryCode = p.optString("countryCode"),
                    city = p.optString("city"),
                    protocol = p.optString("protocol"),
                    address = p.optString("address"),
                    port = p.optInt("port", 443),
                    latencyMs = if (p.isNull("latencyMs")) null else p.optLong("latencyMs"),
                    uploadBytes = p.optLong("uploadBytes", 0L),
                    downloadBytes = p.optLong("downloadBytes", 0L),
                    uri = p.optString("uri"),
                ),
            )
        }
        out
    }

    fun getProfile(profileId: Long): StoredProfile? = getStoredProfiles().firstOrNull { it.id == profileId }

    fun getLastActiveOrFirstProfile(): StoredProfile? {
        val list = getStoredProfiles()
        val activeId = getActiveProfileId()
        return list.firstOrNull { it.id == activeId } ?: list.firstOrNull()
    }

    fun importProfile(rawUri: String, groupId: Long? = null): StoredProfile = synchronized(lock) {
        val parsed = AetherConfigBuilder.parseUri(rawUri)
            ?: throw IllegalArgumentException("Unsupported profile URI")
        val targetGroup = groupId ?: 1L
        val pid = root.optLong("nextProfileId", 1L)
        root.put("nextProfileId", pid + 1)
        val obj = JSONObject()
            .put("id", pid)
            .put("groupId", targetGroup)
            .put("name", parsed.name)
            .put("countryCode", parsed.countryCode)
            .put("city", parsed.city)
            .put("protocol", parsed.protocol)
            .put("address", parsed.address)
            .put("port", parsed.port)
            .put("latencyMs", JSONObject.NULL)
            .put("uploadBytes", 0L)
            .put("downloadBytes", 0L)
            .put("uri", parsed.uri)
        val profiles = root.optJSONArray("profiles") ?: JSONArray()
        profiles.put(obj)
        root.put("profiles", profiles)
        if (root.isNull("activeProfileId")) root.put("activeProfileId", pid)
        saveLocked()
        StoredProfile(
            pid,
            targetGroup,
            parsed.name,
            parsed.countryCode,
            parsed.city,
            parsed.protocol,
            parsed.address,
            parsed.port,
            null,
            0L,
            0L,
            parsed.uri,
        )
    }

    fun updateProfileLatency(profileId: Long, latencyMs: Long?) = synchronized(lock) {
        val profiles = root.optJSONArray("profiles") ?: return
        for (i in 0 until profiles.length()) {
            val p = profiles.optJSONObject(i) ?: continue
            if (p.optLong("id") == profileId) {
                p.put("latencyMs", latencyMs ?: JSONObject.NULL)
                break
            }
        }
        saveLocked()
    }

    fun deleteProfile(profileId: Long) = synchronized(lock) {
        val profiles = root.optJSONArray("profiles") ?: JSONArray()
        val next = JSONArray()
        for (i in 0 until profiles.length()) {
            val p = profiles.optJSONObject(i) ?: continue
            if (p.optLong("id") != profileId) next.put(p)
        }
        root.put("profiles", next)
        if (!root.isNull("activeProfileId") && root.optLong("activeProfileId") == profileId) {
            root.put("activeProfileId", JSONObject.NULL)
        }
        saveLocked()
    }

    fun listRoutesDto(): JSONArray = synchronized(lock) {
        val activeId = root.optLong("activeRouteProfileId", 1L)
        val routes = root.optJSONArray("routes") ?: JSONArray()
        val out = JSONArray()
        for (i in 0 until routes.length()) {
            val r = routes.optJSONObject(i) ?: continue
            val copy = JSONObject(r.toString())
            copy.put("isActive", r.optLong("id") == activeId)
            out.put(copy)
        }
        out
    }

    fun getActiveRoute(): JSONObject = synchronized(lock) {
        val activeId = root.optLong("activeRouteProfileId", 1L)
        val routes = root.optJSONArray("routes") ?: JSONArray()
        for (i in 0 until routes.length()) {
            val r = routes.optJSONObject(i) ?: continue
            if (r.optLong("id") == activeId) {
                return JSONObject(r.toString()).put("isActive", true)
            }
        }
        routes.optJSONObject(0)?.let { JSONObject(it.toString()).put("isActive", true) }
            ?: defaultRoot().getJSONArray("routes").getJSONObject(0)
    }

    fun setActiveRoute(routeId: Long): JSONObject = synchronized(lock) {
        root.put("activeRouteProfileId", routeId)
        saveLocked()
        val routes = root.optJSONArray("routes") ?: JSONArray()
        for (i in 0 until routes.length()) {
            val r = routes.optJSONObject(i) ?: continue
            if (r.optLong("id") == routeId) return JSONObject(r.toString()).put("isActive", true)
        }
        JSONObject()
    }

    fun createRouteProfile(name: String, defaultOutbound: Int): JSONObject = synchronized(lock) {
        val rid = root.optLong("nextRouteId", 2L)
        root.put("nextRouteId", rid + 1)
        val r = JSONObject()
            .put("id", rid)
            .put("name", name.trim().ifEmpty { "Profile $rid" })
            .put("description", "Custom routing profile")
            .put("isActive", false)
            .put("rules", JSONArray())
            .put(
                "simple",
                JSONObject()
                    .put("proxy", "")
                    .put("direct", "")
                    .put("block", "")
                    .put("warpBypass", ""),
            )
            .put("defaultOutbound", defaultOutbound)
            .put("kind", "simple")
        val routes = root.optJSONArray("routes") ?: JSONArray()
        routes.put(r)
        root.put("routes", routes)
        saveLocked()
        r
    }

    fun updateRouteSimple(routeId: Long, simplePatch: JSONObject, defaultOutbound: Int?): JSONObject =
        synchronized(lock) {
            val routes = root.optJSONArray("routes") ?: JSONArray()
            for (i in 0 until routes.length()) {
                val r = routes.optJSONObject(i) ?: continue
                if (r.optLong("id") == routeId) {
                    val simple = r.optJSONObject("simple") ?: JSONObject()
                    for (k in listOf("proxy", "direct", "block", "warpBypass")) {
                        if (simplePatch.has(k) && !simplePatch.isNull(k)) {
                            simple.put(k, simplePatch.optString(k))
                        }
                    }
                    r.put("simple", simple)
                    if (defaultOutbound != null) r.put("defaultOutbound", defaultOutbound)
                    saveLocked()
                    return JSONObject(r.toString()).put(
                        "isActive",
                        routeId == root.optLong("activeRouteProfileId", 1L),
                    )
                }
            }
            throw IllegalArgumentException("Route profile not found")
        }

    fun deleteRouteProfile(routeId: Long) = synchronized(lock) {
        val routes = root.optJSONArray("routes") ?: JSONArray()
        if (routes.length() <= 1) return
        val next = JSONArray()
        for (i in 0 until routes.length()) {
            val r = routes.optJSONObject(i) ?: continue
            if (r.optLong("id") != routeId) next.put(r)
        }
        root.put("routes", next)
        if (root.optLong("activeRouteProfileId", 1L) == routeId) {
            root.put("activeRouteProfileId", next.optJSONObject(0)?.optLong("id") ?: 1L)
        }
        saveLocked()
    }

    fun saveRouteRule(routeId: Long, rule: JSONObject): JSONObject = synchronized(lock) {
        val routes = root.optJSONArray("routes") ?: JSONArray()
        val ruleId = rule.optString("id")
        for (i in 0 until routes.length()) {
            val r = routes.optJSONObject(i) ?: continue
            if (r.optLong("id") == routeId) {
                val rules = r.optJSONArray("rules") ?: JSONArray()
                var replaced = false
                for (j in 0 until rules.length()) {
                    val existing = rules.optJSONObject(j) ?: continue
                    if (existing.optString("id") == ruleId) {
                        rules.put(j, rule)
                        replaced = true
                        break
                    }
                }
                if (!replaced) rules.put(rule)
                r.put("rules", rules)
                saveLocked()
                return JSONObject(r.toString()).put(
                    "isActive",
                    routeId == root.optLong("activeRouteProfileId", 1L),
                )
            }
        }
        throw IllegalArgumentException("Route profile not found")
    }

    fun addLog(level: String, source: String, message: String): JSONObject = synchronized(lock) {
        val lid = root.optLong("nextLogId", 1L)
        root.put("nextLogId", lid + 1)
        val entry = JSONObject()
            .put("id", lid)
            .put("timestamp", hmsNow())
            .put("level", level)
            .put("source", source)
            .put("message", message)
        val logs = root.optJSONArray("logs") ?: JSONArray()
        logs.put(entry)
        val trimmed = JSONArray()
        val start = (logs.length() - 300).coerceAtLeast(0)
        for (i in start until logs.length()) trimmed.put(logs.get(i))
        root.put("logs", trimmed)
        saveLocked()
        entry
    }

    fun getLogs(limit: Int? = null): JSONArray = synchronized(lock) {
        val logs = root.optJSONArray("logs") ?: JSONArray()
        if (limit == null || limit >= logs.length()) return JSONArray(logs.toString())
        val out = JSONArray()
        val start = (logs.length() - limit.coerceAtLeast(1)).coerceAtLeast(0)
        for (i in start until logs.length()) out.put(logs.get(i))
        out
    }

    fun getAppRouting(): JSONObject = synchronized(lock) {
        val existing = root.optJSONObject("appRouting")
        if (existing != null) {
            return JSONObject(existing.toString())
        }
        JSONObject()
            .put("mode", "bypass")
            .put("packages", JSONArray())
            .put("hideSystem", true)
    }

    fun setAppRouting(mode: String, packages: List<String>, hideSystem: Boolean): JSONObject =
        synchronized(lock) {
            val safeMode = when (mode.lowercase()) {
                "proxy", "bypass", "all" -> mode.lowercase()
                else -> "bypass"
            }
            val arr = JSONArray()
            packages.map { it.trim() }.filter { it.isNotEmpty() }.distinct().forEach { arr.put(it) }
            val obj = JSONObject()
                .put("mode", safeMode)
                .put("packages", arr)
                .put("hideSystem", hideSystem)
            root.put("appRouting", obj)
            saveLocked()
            JSONObject(obj.toString())
        }

    fun clearLogs() = synchronized(lock) {
        root.put("logs", JSONArray())
        saveLocked()
    }

    fun exportBackup(): String = synchronized(lock) {
        root.toString(2)
    }

    fun restoreBackup(json: String) = synchronized(lock) {
        val parsed = JSONObject(json)
        if (!parsed.has("profiles") || !parsed.has("groups")) {
            throw IllegalArgumentException("Invalid backup snapshot")
        }
        root = parsed
        saveLocked()
    }

    private fun isoNow(): String {
        val fmt = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.US)
        fmt.timeZone = TimeZone.getTimeZone("UTC")
        return fmt.format(Date())
    }

    private fun hmsNow(): String {
        val fmt = SimpleDateFormat("HH:mm:ss", Locale.US)
        return fmt.format(Date())
    }
}
