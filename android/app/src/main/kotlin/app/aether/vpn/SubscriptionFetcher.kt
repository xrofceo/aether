package app.aether.vpn

import android.util.Base64
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

data class SubscriptionFetchResult(
    val uris: List<String>,
    val uploadBytes: Long,
    val downloadBytes: Long,
    val totalBytes: Long,
    val expireUnix: Long?,
)

object SubscriptionFetcher {
    private const val USER_AGENT = "Aether-VPN/0.4.0"

    fun fetch(urlStr: String): SubscriptionFetchResult {
        val (body, userInfo) = executeGet(urlStr, readBody = true)
        val decoded = maybeDecodeBase64Subscription(body)
        val uris = decoded.split('\n', '\r')
            .map { it.trim() }
            .filter { line ->
                val l = line.lowercase()
                l.startsWith("vless://") ||
                    l.startsWith("vmess://") ||
                    l.startsWith("trojan://") ||
                    l.startsWith("ss://") ||
                    l.startsWith("hy2://") ||
                    l.startsWith("hysteria2://") ||
                    l.startsWith("tuic://") ||
                    l.startsWith("wg://") ||
                    l.startsWith("wireguard://") ||
                    l.startsWith("socks://") ||
                    l.startsWith("socks5://")
            }
        return SubscriptionFetchResult(
            uris = uris,
            uploadBytes = userInfo?.optLong("uploadBytes", 0L) ?: 0L,
            downloadBytes = userInfo?.optLong("downloadBytes", 0L) ?: 0L,
            totalBytes = userInfo?.optLong("totalBytes", 0L) ?: 0L,
            expireUnix = if (userInfo != null && !userInfo.isNull("expireUnix")) {
                userInfo.optLong("expireUnix")
            } else {
                null
            },
        )
    }

    fun fetchUserInfoOnly(urlStr: String): JSONObject? {
        return runCatching {
            val (_, userInfo) = executeGet(urlStr, readBody = false)
            userInfo
        }.getOrNull()
    }

    private fun executeGet(initialUrl: String, readBody: Boolean): Pair<String, JSONObject?> {
        var currentUrl = initialUrl.trim()
        var redirects = 0
        while (redirects < 5) {
            val conn = (URL(currentUrl).openConnection() as HttpURLConnection).apply {
                requestMethod = "GET"
                connectTimeout = 12_000
                readTimeout = 12_000
                instanceFollowRedirects = false
                setRequestProperty("User-Agent", USER_AGENT)
                setRequestProperty("Accept", "*/*")
            }
            try {
                val code = conn.responseCode
                if (code in listOf(301, 302, 303, 307, 308)) {
                    val loc = conn.getHeaderField("Location") ?: break
                    currentUrl = URL(URL(currentUrl), loc).toString()
                    redirects += 1
                    continue
                }
                val header = conn.getHeaderField("subscription-userinfo")
                    ?: conn.getHeaderField("Subscription-Userinfo")
                val userInfo = header?.let { parseUserInfo(it) }
                val body = if (readBody && code in 200..299) {
                    conn.inputStream.bufferedReader(Charsets.UTF_8).use { it.readText() }
                } else {
                    ""
                }
                if (readBody && code !in 200..299) {
                    throw IllegalStateException("HTTP $code fetching subscription")
                }
                return body to userInfo
            } finally {
                conn.disconnect()
            }
        }
        throw IllegalStateException("Too many redirects fetching subscription")
    }

    private fun parseUserInfo(header: String): JSONObject {
        var upload = 0L
        var download = 0L
        var total = 0L
        var expire: Long? = null
        for (part in header.split(';')) {
            val kv = part.trim().split('=', limit = 2)
            if (kv.size != 2) continue
            val value = kv[1].trim().toLongOrNull() ?: continue
            when (kv[0].trim().lowercase()) {
                "upload" -> upload = value
                "download" -> download = value
                "total" -> total = value
                "expire" -> if (value > 0) expire = value
            }
        }
        return JSONObject()
            .put("uploadBytes", upload)
            .put("downloadBytes", download)
            .put("totalBytes", total)
            .put("expireUnix", expire ?: JSONObject.NULL)
    }

    private fun maybeDecodeBase64Subscription(raw: String): String {
        val trimmed = raw.trim()
        if (trimmed.contains("://")) return trimmed
        val clean = trimmed.replace("\\s".toRegex(), "")
            .replace('-', '+')
            .replace('_', '/')
        val padded = when (clean.length % 4) {
            2 -> "$clean=="
            3 -> "$clean="
            else -> clean
        }
        return runCatching {
            val decoded = String(Base64.decode(padded, Base64.DEFAULT), Charsets.UTF_8)
            if (decoded.contains("://")) decoded else trimmed
        }.getOrDefault(trimmed)
    }
}
