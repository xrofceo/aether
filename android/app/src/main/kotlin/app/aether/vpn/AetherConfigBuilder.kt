package app.aether.vpn

import android.net.Uri
import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.net.URLDecoder

data class ParsedProfile(
    val name: String,
    val countryCode: String,
    val city: String,
    val protocol: String,
    val address: String,
    val port: Int,
    val uri: String,
)

object AetherConfigBuilder {

    fun parseUri(rawInput: String): ParsedProfile? {
        val raw = rawInput.trim()
        if (raw.isEmpty()) return null
        val lower = raw.lowercase()
        return when {
            lower.startsWith("vless://") -> parseStandardUri(raw, "VLESS")
            lower.startsWith("trojan://") -> parseStandardUri(raw, "TROJAN")
            lower.startsWith("hy2://") || lower.startsWith("hysteria2://") ->
                parseStandardUri(raw, "HYSTERIA2")
            lower.startsWith("tuic://") -> parseStandardUri(raw, "TUIC")
            lower.startsWith("wg://") || lower.startsWith("wireguard://") ->
                parseStandardUri(raw, "WIREGUARD")
            lower.startsWith("socks://") || lower.startsWith("socks5://") ->
                parseStandardUri(raw, "SOCKS")
            lower.startsWith("vmess://") -> parseVmessUri(raw)
            lower.startsWith("ss://") -> parseShadowsocksUri(raw)
            else -> null
        }
    }

    private fun parseStandardUri(raw: String, protocol: String): ParsedProfile? {
        val normalized = if (raw.startsWith("hy2://", ignoreCase = true)) {
            "hysteria2://" + raw.substring(6)
        } else {
            raw
        }
        val uri = runCatching { Uri.parse(normalized) }.getOrNull() ?: return null
        val host = uri.host?.trim().orEmpty()
        if (host.isEmpty()) return null
        val defaultPort = if (protocol == "WIREGUARD") 51820 else 443
        val port = if (uri.port > 0) uri.port else defaultPort
        val remark = uri.fragment?.let { safeUrlDecode(it) }?.trim().orEmpty()
        val displayName = remark.ifEmpty { "$host:$port" }
        val (cc, city) = extractCountryAndCity(displayName)
        val formatted = if (cc.isNotEmpty() && city != displayName) "$cc · $city" else displayName
        return ParsedProfile(formatted, cc, city, protocol, host, port, raw)
    }

    private fun parseVmessUri(raw: String): ParsedProfile? {
        val body = raw.substringAfter("://").trim()
        val jsonText = decodeBase64Flexible(body) ?: return null
        val obj = runCatching { JSONObject(jsonText) }.getOrNull() ?: return null
        val host = obj.optString("add").trim()
        if (host.isEmpty()) return null
        val port = obj.optString("port").toIntOrNull() ?: obj.optInt("port", 443)
        val remark = obj.optString("ps").trim().ifEmpty { "$host:$port" }
        val (cc, city) = extractCountryAndCity(remark)
        val formatted = if (cc.isNotEmpty() && city != remark) "$cc · $city" else remark
        return ParsedProfile(formatted, cc, city, "VMESS", host, port, raw)
    }

    private fun parseShadowsocksUri(raw: String): ParsedProfile? {
        val withoutScheme = raw.substring(5)
        val remark = if (withoutScheme.contains('#')) {
            safeUrlDecode(withoutScheme.substringAfter('#')).trim()
        } else {
            ""
        }
        val main = withoutScheme.substringBefore('#').substringBefore('?')
        val hostPort: String
        if (main.contains('@')) {
            hostPort = main.substringAfterLast('@')
        } else {
            val decoded = decodeBase64Flexible(main) ?: return null
            hostPort = decoded.substringAfterLast('@')
        }
        val (host, port) = splitHostPort(hostPort, 8388) ?: return null
        val displayName = remark.ifEmpty { "$host:$port" }
        val (cc, city) = extractCountryAndCity(displayName)
        val formatted = if (cc.isNotEmpty() && city != displayName) "$cc · $city" else displayName
        return ParsedProfile(formatted, cc, city, "SHADOWSOCKS", host, port, raw)
    }

    fun buildOutboundJson(rawInput: String, tag: String = "proxy"): JSONObject? {
        val raw = rawInput.trim()
        val lower = raw.lowercase()
        return when {
            lower.startsWith("vless://") -> buildVlessOutbound(raw, tag)
            lower.startsWith("vmess://") -> buildVmessOutbound(raw, tag)
            lower.startsWith("trojan://") -> buildTrojanOutbound(raw, tag)
            lower.startsWith("ss://") -> buildSsOutbound(raw, tag)
            lower.startsWith("hy2://") || lower.startsWith("hysteria2://") ->
                buildHysteria2Outbound(raw, tag)
            lower.startsWith("wg://") || lower.startsWith("wireguard://") ->
                buildWireGuardOutbound(raw, tag)
            lower.startsWith("socks://") || lower.startsWith("socks5://") ->
                buildSocksOutbound(raw, tag)
            else -> null
        }
    }

    private fun buildVlessOutbound(raw: String, tag: String): JSONObject? {
        val uri = runCatching { Uri.parse(raw) }.getOrNull() ?: return null
        val host = uri.host ?: return null
        val port = if (uri.port > 0) uri.port else 443
        val uuid = uri.userInfo.orEmpty()
        val qp = parseQueryMap(uri)
        val encryption = qp["encryption"].orEmpty().ifEmpty { "none" }
        val flow = qp["flow"].orEmpty()

        val user = JSONObject()
            .put("id", uuid)
            .put("encryption", encryption)
        if (flow.isNotEmpty()) user.put("flow", flow)

        val settings = JSONObject().put(
            "vnext",
            JSONArray().put(
                JSONObject()
                    .put("address", host)
                    .put("port", port)
                    .put("users", JSONArray().put(user)),
            ),
        )

        return JSONObject()
            .put("tag", tag)
            .put("protocol", "vless")
            .put("settings", settings)
            .put("streamSettings", buildStreamSettings(qp, host))
    }

    private fun buildVmessOutbound(raw: String, tag: String): JSONObject? {
        val body = raw.substringAfter("://").trim()
        val jsonText = decodeBase64Flexible(body) ?: return null
        val obj = runCatching { JSONObject(jsonText) }.getOrNull() ?: return null
        val host = obj.optString("add").trim()
        if (host.isEmpty()) return null
        val port = obj.optString("port").toIntOrNull() ?: obj.optInt("port", 443)
        val id = obj.optString("id")
        val aid = obj.optString("aid").toIntOrNull() ?: obj.optInt("aid", 0)
        val scy = obj.optString("scy").ifEmpty { "auto" }

        val user = JSONObject()
            .put("id", id)
            .put("alterId", aid)
            .put("security", scy)

        val qp = mutableMapOf<String, String>()
        qp["type"] = obj.optString("net").ifEmpty { "tcp" }
        qp["security"] = obj.optString("tls").ifEmpty { "none" }
        if (obj.optString("sni").isNotEmpty()) qp["sni"] = obj.optString("sni")
        if (obj.optString("host").isNotEmpty()) qp["host"] = obj.optString("host")
        if (obj.optString("path").isNotEmpty()) qp["path"] = obj.optString("path")
        if (obj.optString("fp").isNotEmpty()) qp["fp"] = obj.optString("fp")
        if (obj.optString("alpn").isNotEmpty()) qp["alpn"] = obj.optString("alpn")
        if (obj.optString("type").isNotEmpty()) qp["headerType"] = obj.optString("type")

        val settings = JSONObject().put(
            "vnext",
            JSONArray().put(
                JSONObject()
                    .put("address", host)
                    .put("port", port)
                    .put("users", JSONArray().put(user)),
            ),
        )

        return JSONObject()
            .put("tag", tag)
            .put("protocol", "vmess")
            .put("settings", settings)
            .put("streamSettings", buildStreamSettings(qp, host))
    }

    private fun buildTrojanOutbound(raw: String, tag: String): JSONObject? {
        val uri = runCatching { Uri.parse(raw) }.getOrNull() ?: return null
        val host = uri.host ?: return null
        val port = if (uri.port > 0) uri.port else 443
        val password = safeUrlDecode(uri.userInfo.orEmpty())
        val qp = parseQueryMap(uri).toMutableMap()
        if (qp["security"].isNullOrEmpty()) qp["security"] = "tls"

        val settings = JSONObject().put(
            "servers",
            JSONArray().put(
                JSONObject()
                    .put("address", host)
                    .put("port", port)
                    .put("password", password),
            ),
        )

        return JSONObject()
            .put("tag", tag)
            .put("protocol", "trojan")
            .put("settings", settings)
            .put("streamSettings", buildStreamSettings(qp, host))
    }

    private fun buildSsOutbound(raw: String, tag: String): JSONObject? {
        val main = raw.substring(5).substringBefore('#').substringBefore('?')
        val method: String
        val password: String
        val host: String
        val port: Int
        if (main.contains('@')) {
            val userPart = main.substringBeforeLast('@')
            val hp = main.substringAfterLast('@')
            val creds = if (userPart.contains(':')) {
                safeUrlDecode(userPart)
            } else {
                decodeBase64Flexible(userPart) ?: return null
            }
            method = creds.substringBefore(':')
            password = creds.substringAfter(':', "")
            val parsed = splitHostPort(hp, 8388) ?: return null
            host = parsed.first
            port = parsed.second
        } else {
            val decoded = decodeBase64Flexible(main) ?: return null
            val creds = decoded.substringBeforeLast('@')
            val hp = decoded.substringAfterLast('@')
            method = creds.substringBefore(':')
            password = creds.substringAfter(':', "")
            val parsed = splitHostPort(hp, 8388) ?: return null
            host = parsed.first
            port = parsed.second
        }

        val settings = JSONObject().put(
            "servers",
            JSONArray().put(
                JSONObject()
                    .put("address", host)
                    .put("port", port)
                    .put("method", method)
                    .put("password", password),
            ),
        )

        return JSONObject()
            .put("tag", tag)
            .put("protocol", "shadowsocks")
            .put("settings", settings)
    }

    private fun buildHysteria2Outbound(raw: String, tag: String): JSONObject? {
        val normalized = if (raw.startsWith("hy2://", ignoreCase = true)) {
            "hysteria2://" + raw.substring(6)
        } else {
            raw
        }
        val uri = runCatching { Uri.parse(normalized) }.getOrNull() ?: return null
        val host = uri.host ?: return null
        val port = if (uri.port > 0) uri.port else 443
        val auth = safeUrlDecode(uri.userInfo.orEmpty())
        val qp = parseQueryMap(uri)
        val sni = qp["sni"].orEmpty().ifEmpty { host }
        val insecure = qp["insecure"] == "1" || qp["insecure"]?.equals("true", true) == true

        val settings = JSONObject()
            .put("version", 2)
            .put("address", host)
            .put("port", port)

        val hysteriaSettings = JSONObject()
            .put("version", 2)
            .put("auth", auth)

        val stream = JSONObject()
            .put("network", "hysteria")
            .put("security", "tls")
            .put("hysteriaSettings", hysteriaSettings)
            .put(
                "tlsSettings",
                JSONObject()
                    .put("serverName", sni)
                    .put("allowInsecure", insecure),
            )

        val obfs = qp["obfs"].orEmpty()
        val obfsPwd = qp["obfs-password"].orEmpty()
        if (obfs.isNotEmpty() && obfsPwd.isNotEmpty()) {
            val mask = JSONObject()
                .put("type", obfs)
                .put("settings", JSONObject().put("password", obfsPwd))
            stream.put(
                "finalmask",
                JSONObject().put("udp", JSONArray().put(mask)),
            )
        }

        return JSONObject()
            .put("tag", tag)
            .put("protocol", "hysteria")
            .put("settings", settings)
            .put("streamSettings", stream)
    }

    private fun buildWireGuardOutbound(raw: String, tag: String): JSONObject? {
        val uri = runCatching { Uri.parse(raw) }.getOrNull() ?: return null
        val host = uri.host ?: return null
        val port = if (uri.port > 0) uri.port else 51820
        val qp = parseQueryMap(uri)
        val secretKey = safeUrlDecode(uri.userInfo.orEmpty())
        val pubKey = qp["publickey"] ?: qp["pbk"] ?: return null
        val addressList = (qp["address"] ?: "172.16.0.2/32")
            .split(',')
            .map { it.trim() }
            .filter { it.isNotEmpty() }

        val peer = JSONObject()
            .put("endpoint", "$host:$port")
            .put("publicKey", pubKey)

        qp["reserved"]?.takeIf { it.isNotEmpty() }?.let { resStr ->
            val arr = JSONArray()
            resStr.split(',').mapNotNull { it.trim().toIntOrNull() }.forEach { arr.put(it) }
            if (arr.length() > 0) peer.put("reserved", arr)
        }

        val settings = JSONObject()
            .put("secretKey", secretKey)
            .put("address", JSONArray(addressList))
            .put("peers", JSONArray().put(peer))
            .put("mtu", qp["mtu"]?.toIntOrNull() ?: 1280)

        return JSONObject()
            .put("tag", tag)
            .put("protocol", "wireguard")
            .put("settings", settings)
    }

    private fun buildSocksOutbound(raw: String, tag: String): JSONObject? {
        val uri = runCatching { Uri.parse(raw) }.getOrNull() ?: return null
        val host = uri.host ?: return null
        val port = if (uri.port > 0) uri.port else 1080
        val server = JSONObject()
            .put("address", host)
            .put("port", port)
        val userInfo = uri.userInfo.orEmpty()
        if (userInfo.contains(':')) {
            server.put(
                "users",
                JSONArray().put(
                    JSONObject()
                        .put("user", safeUrlDecode(userInfo.substringBefore(':')))
                        .put("pass", safeUrlDecode(userInfo.substringAfter(':'))),
                ),
            )
        }
        return JSONObject()
            .put("tag", tag)
            .put("protocol", "socks")
            .put("settings", JSONObject().put("servers", JSONArray().put(server)))
    }

    private fun buildStreamSettings(qp: Map<String, String>, fallbackHost: String): JSONObject {
        val network = (qp["type"] ?: "tcp").lowercase()
        val security = (qp["security"] ?: "none").lowercase()
        val stream = JSONObject()
            .put("network", network)
            .put("security", security)

        when (security) {
            "tls" -> {
                val tls = JSONObject()
                    .put("serverName", qp["sni"].orEmpty().ifEmpty { qp["host"].orEmpty().ifEmpty { fallbackHost } })
                    .put("allowInsecure", qp["insecure"] == "1" || qp["allowInsecure"] == "1")
                qp["fp"]?.takeIf { it.isNotEmpty() }?.let { tls.put("fingerprint", it) }
                qp["alpn"]?.takeIf { it.isNotEmpty() }?.let { alpnStr ->
                    tls.put("alpn", JSONArray(alpnStr.split(',').map { it.trim() }.filter { it.isNotEmpty() }))
                }
                stream.put("tlsSettings", tls)
            }
            "reality" -> {
                val reality = JSONObject()
                    .put("serverName", qp["sni"].orEmpty().ifEmpty { fallbackHost })
                    .put("fingerprint", qp["fp"].orEmpty().ifEmpty { "chrome" })
                    .put("publicKey", qp["pbk"].orEmpty())
                    .put("shortId", qp["sid"].orEmpty())
                qp["spx"]?.takeIf { it.isNotEmpty() }?.let { reality.put("spiderX", it) }
                stream.put("realitySettings", reality)
            }
        }

        when (network) {
            "ws" -> {
                val ws = JSONObject()
                    .put("path", qp["path"].orEmpty().ifEmpty { "/" })
                qp["host"]?.takeIf { it.isNotEmpty() }?.let {
                    ws.put("headers", JSONObject().put("Host", it))
                }
                stream.put("wsSettings", ws)
            }
            "grpc" -> {
                val grpc = JSONObject()
                    .put("serviceName", qp["serviceName"].orEmpty().ifEmpty { qp["path"].orEmpty() })
                    .put("multiMode", qp["mode"] == "multi")
                qp["authority"]?.takeIf { it.isNotEmpty() }?.let { grpc.put("authority", it) }
                stream.put("grpcSettings", grpc)
            }
            "httpupgrade" -> {
                val hu = JSONObject()
                    .put("path", qp["path"].orEmpty().ifEmpty { "/" })
                qp["host"]?.takeIf { it.isNotEmpty() }?.let { hu.put("host", it) }
                stream.put("httpupgradeSettings", hu)
            }
            "xhttp", "splithttp" -> {
                val xh = JSONObject()
                    .put("path", qp["path"].orEmpty().ifEmpty { "/" })
                    .put("mode", qp["mode"].orEmpty().ifEmpty { "auto" })
                qp["host"]?.takeIf { it.isNotEmpty() }?.let { xh.put("host", it) }
                stream.put("network", "xhttp")
                stream.put("xhttpSettings", xh)
            }
            "tcp" -> {
                if (qp["headerType"] == "http") {
                    val req = JSONObject()
                    qp["path"]?.takeIf { it.isNotEmpty() }?.let {
                        req.put("path", JSONArray(it.split(',').map { p -> p.trim() }))
                    }
                    qp["host"]?.takeIf { it.isNotEmpty() }?.let {
                        req.put("headers", JSONObject().put("Host", JSONArray(it.split(',').map { h -> h.trim() })))
                    }
                    stream.put(
                        "tcpSettings",
                        JSONObject().put(
                            "header",
                            JSONObject().put("type", "http").put("request", req),
                        ),
                    )
                }
            }
        }

        return stream
    }

    fun buildFullConfigJson(
        profileUri: String,
        routeSimpleDirect: String,
        routeSimpleProxy: String,
        routeSimpleBlock: String,
        defaultOutbound: Int,
        remoteDns: String,
        directDns: String,
        logLevel: String,
        mixedPort: Int,
        mtu: Int,
    ): String {
        val proxyOutbound = buildOutboundJson(profileUri, "proxy")
            ?: throw IllegalArgumentException("Unsupported profile URI")

        val safeRemoteDns = remoteDns.trim().ifEmpty { "1.1.1.1" }
        val safeDirectDns = directDns.trim().ifEmpty { "77.88.8.8" }
        val safeMixedPort = if (mixedPort in 1024..65535) mixedPort else 2080
        val safeMtu = if (mtu in 1200..9000) mtu else 1400
        val safeLogLevel = when (logLevel.lowercase()) {
            "debug", "info", "warning", "error", "none" -> logLevel.lowercase()
            else -> "warning"
        }

        val root = JSONObject()
        root.put("log", JSONObject().put("loglevel", safeLogLevel))
        root.put("stats", JSONObject())
        root.put(
            "policy",
            JSONObject()
                .put("levels", JSONObject().put("0", JSONObject().put("statsUserUplink", false)))
                .put(
                    "system",
                    JSONObject()
                        .put("statsOutboundUplink", true)
                        .put("statsOutboundDownlink", true),
                ),
        )

        val dnsServers = JSONArray()
            .put(safeRemoteDns)
            .put(
                JSONObject()
                    .put("address", safeDirectDns)
                    .put("domains", JSONArray().put("domain:ru").put("domain:xn--p1ai").put("domain:su")),
            )
        root.put("dns", JSONObject().put("servers", dnsServers))

        val sniffing = JSONObject()
            .put("enabled", true)
            .put("destOverride", JSONArray().put("http").put("tls").put("quic"))
            .put("routeOnly", true)

        val inbounds = JSONArray()
            .put(
                JSONObject()
                    .put("tag", "tun-in")
                    .put("protocol", "tun")
                    .put("settings", JSONObject().put("name", "tun0").put("MTU", safeMtu).put("userLevel", 0))
                    .put("sniffing", sniffing),
            )
            .put(
                JSONObject()
                    .put("tag", "socks-in")
                    .put("listen", "127.0.0.1")
                    .put("port", safeMixedPort)
                    .put("protocol", "mixed")
                    .put("sniffing", sniffing),
            )
        root.put("inbounds", inbounds)

        val outbounds = JSONArray()
            .put(proxyOutbound)
            .put(JSONObject().put("tag", "direct").put("protocol", "freedom"))
            .put(JSONObject().put("tag", "block").put("protocol", "blackhole"))
        if (defaultOutbound == -2) {
            // Reorder so direct is default when user picked Direct as default outbound.
            val directFirst = JSONArray()
                .put(JSONObject().put("tag", "direct").put("protocol", "freedom"))
                .put(proxyOutbound)
                .put(JSONObject().put("tag", "block").put("protocol", "blackhole"))
            root.put("outbounds", directFirst)
        } else if (defaultOutbound == -3) {
            val blockFirst = JSONArray()
                .put(JSONObject().put("tag", "block").put("protocol", "blackhole"))
                .put(proxyOutbound)
                .put(JSONObject().put("tag", "direct").put("protocol", "freedom"))
            root.put("outbounds", blockFirst)
        } else {
            root.put("outbounds", outbounds)
        }

        val rules = JSONArray()
        rules.put(
            JSONObject()
                .put("type", "field")
                .put("ip", JSONArray().put("geoip:private"))
                .put("outboundTag", "direct"),
        )
        appendBucketRules(rules, routeSimpleBlock, "block")
        appendBucketRules(rules, routeSimpleProxy, "proxy")
        appendBucketRules(rules, routeSimpleDirect, "direct")

        val defaultTag = when (defaultOutbound) {
            -2 -> "direct"
            -3 -> "block"
            else -> "proxy"
        }
        rules.put(
            JSONObject()
                .put("type", "field")
                .put("network", "tcp,udp")
                .put("outboundTag", defaultTag),
        )

        root.put(
            "routing",
            JSONObject()
                .put("domainStrategy", "IPIfNonMatch")
                .put("rules", rules),
        )

        return root.toString()
    }

    private fun appendBucketRules(target: JSONArray, rawLines: String, outboundTag: String) {
        val domains = linkedSetOf<String>()
        val ips = linkedSetOf<String>()

        for (rawLine in rawLines.split('\n', '\r')) {
            val line = rawLine.trim()
            if (line.isEmpty() || line.startsWith('#')) continue
            val lower = line.lowercase()

            when {
                lower.startsWith("suffix:") -> {
                    val v = line.substring(7).trim().trimStart('.')
                    if (v.isNotEmpty()) {
                        if (v == "рф") {
                            domains.add("domain:xn--p1ai")
                        } else {
                            domains.add("domain:$v")
                        }
                    }
                }
                lower.startsWith("domain:") -> {
                    val v = line.substring(7).trim()
                    if (v.isNotEmpty()) domains.add("full:$v")
                }
                lower.startsWith("keyword:") -> {
                    val v = line.substring(8).trim()
                    if (v.isNotEmpty()) domains.add("keyword:$v")
                }
                lower.startsWith("regex:") -> {
                    val v = line.substring(6).trim()
                    if (v.isNotEmpty()) domains.add("regexp:$v")
                }
                lower.startsWith("ip:") -> {
                    val v = line.substring(3).trim()
                    if (v.isNotEmpty()) ips.add(v)
                }
                lower.startsWith("ruleset:") -> {
                    val rs = line.substring(8).trim().lowercase()
                    when {
                        rs == "geoip-ru" -> ips.add("geoip:ru")
                        rs == "geosite-ru" || rs == "geosite-category-ru" || rs == "geosite-ru-available-only-inside" -> {
                            domains.add("domain:ru")
                            domains.add("domain:xn--p1ai")
                            domains.add("domain:su")
                            domains.add("geosite:category-ru")
                        }
                        rs == "geosite-category-ads-all" -> domains.add("geosite:category-ads-all")
                        rs.startsWith("geoip-") -> ips.add("geoip:" + rs.removePrefix("geoip-"))
                        rs.startsWith("geosite-") -> domains.add("geosite:" + rs.removePrefix("geosite-"))
                    }
                }
                lower.startsWith("process:") -> {
                    // Android per-app routing is handled via VpnService Builder if needed.
                }
                else -> {
                    if (line.contains('/') && line.first().isDigit()) {
                        ips.add(line)
                    } else if (line.contains('.')) {
                        domains.add("domain:${line.trimStart('.')}")
                    }
                }
            }
        }

        if (domains.isNotEmpty()) {
            target.put(
                JSONObject()
                    .put("type", "field")
                    .put("domain", JSONArray(domains.toList()))
                    .put("outboundTag", outboundTag),
            )
        }
        if (ips.isNotEmpty()) {
            target.put(
                JSONObject()
                    .put("type", "field")
                    .put("ip", JSONArray(ips.toList()))
                    .put("outboundTag", outboundTag),
            )
        }
    }

    fun buildTestConfigJson(profileUri: String): String {
        val outbound = buildOutboundJson(profileUri, "proxy")
            ?: throw IllegalArgumentException("Unsupported profile URI")
        return JSONObject()
            .put("log", JSONObject().put("loglevel", "none"))
            .put("outbounds", JSONArray().put(outbound))
            .toString()
    }

    private fun parseQueryMap(uri: Uri): Map<String, String> {
        val out = mutableMapOf<String, String>()
        val rawQuery = uri.encodedQuery ?: return out
        for (pair in rawQuery.split('&')) {
            if (pair.isEmpty()) continue
            val k = safeUrlDecode(pair.substringBefore('='))
            val v = if (pair.contains('=')) safeUrlDecode(pair.substringAfter('=')) else ""
            if (k.isNotEmpty()) out[k] = v
        }
        return out
    }

    private fun safeUrlDecode(s: String): String {
        return runCatching { URLDecoder.decode(s, "UTF-8") }.getOrDefault(s)
    }

    private fun decodeBase64Flexible(input: String): String? {
        val clean = input.replace("\\s".toRegex(), "")
            .replace('-', '+')
            .replace('_', '/')
        if (clean.isEmpty()) return null
        val padded = when (clean.length % 4) {
            2 -> "$clean=="
            3 -> "$clean="
            else -> clean
        }
        return runCatching {
            String(Base64.decode(padded, Base64.DEFAULT), Charsets.UTF_8)
        }.getOrNull()
    }

    private fun splitHostPort(hp: String, defaultPort: Int): Pair<String, Int>? {
        val trimmed = hp.trim()
        if (trimmed.isEmpty()) return null
        return if (trimmed.startsWith('[')) {
            val host = trimmed.substring(1).substringBefore(']')
            val after = trimmed.substringAfter("]:", "")
            val port = after.toIntOrNull() ?: defaultPort
            host to port
        } else if (trimmed.contains(':')) {
            val host = trimmed.substringBeforeLast(':')
            val port = trimmed.substringAfterLast(':').toIntOrNull() ?: defaultPort
            host to port
        } else {
            trimmed to defaultPort
        }
    }

    private fun extractCountryAndCity(name: String): Pair<String, String> {
        val trimmed = name.trim()
        val cps = trimmed.codePoints().toArray()
        if (cps.size >= 2 && cps[0] in 0x1F1E6..0x1F1FF && cps[1] in 0x1F1E6..0x1F1FF) {
            val c1 = ('A'.code + (cps[0] - 0x1F1E6)).toChar()
            val c2 = ('A'.code + (cps[1] - 0x1F1E6)).toChar()
            val code = "$c1$c2"
            val rest = String(cps, 2, cps.size - 2)
                .trimStart { it.isWhitespace() || it == '·' || it == '-' || it == '—' || it == '|' }
                .trim()
            return code to rest.ifEmpty { code }
        }
        for (sep in listOf(" · ", "·", " - ", " — ", ": ")) {
            if (trimmed.contains(sep)) {
                val left = trimmed.substringBefore(sep).trim()
                val right = trimmed.substringAfter(sep).trim()
                if (left.length == 2 && left.all { it.isLetter() && it.code < 128 } && right.isNotEmpty()) {
                    return left.uppercase() to right
                }
            }
        }
        return "" to trimmed
    }
}
