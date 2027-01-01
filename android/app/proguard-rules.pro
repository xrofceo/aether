-keep class libv2ray.** { *; }
-keep class go.** { *; }
-keep class app.aether.vpn.AndroidBridge { *; }
-keepclassmembers class app.aether.vpn.AndroidBridge {
    @android.webkit.JavascriptInterface <methods>;
}
