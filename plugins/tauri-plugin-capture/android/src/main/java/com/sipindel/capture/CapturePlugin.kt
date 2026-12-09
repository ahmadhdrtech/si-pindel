package com.sipindel.capture

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.webkit.WebView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@TauriPlugin
class CapturePlugin(private val activity: Activity) : Plugin(activity) {

    // Jarak aman (dp) yang tertutup status bar / notch / navigation bar.
    private var safeTop = 0f
    private var safeBottom = 0f

    override fun load(webView: WebView) {
        super.load(webView)
        watchInsets(webView)
        notifyIfPending()
    }

    /**
     * Android 15+ menggambar app sampai ke belakang status bar (edge-to-edge),
     * dan WebView tidak selalu mengisi env(safe-area-inset-*). Hitung sendiri
     * bagian WebView yang tertutup system bar, lalu kirim ke JS (event "insets").
     */
    private fun watchInsets(webView: WebView) {
        val update = update@{
            val insets = ViewCompat.getRootWindowInsets(webView) ?: return@update
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val loc = IntArray(2)
            webView.getLocationInWindow(loc)
            val rootH = webView.rootView.height
            val topOverlap = (bars.top - loc[1]).coerceAtLeast(0)
            val bottomOverlap = (loc[1] + webView.height - (rootH - bars.bottom)).coerceAtLeast(0)
            val d = webView.resources.displayMetrics.density
            val t = topOverlap / d
            val b = bottomOverlap / d
            if (t != safeTop || b != safeBottom) {
                safeTop = t
                safeBottom = b
                trigger("insets", safeAreaJson())
            }
        }
        webView.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> update() }
        webView.post { update() }
    }

    private fun safeAreaJson(): JSObject {
        val o = JSObject()
        o.put("top", safeTop.toDouble())
        o.put("bottom", safeBottom.toDouble())
        return o
    }

    /**
     * Unduh APK rilis (args.url) lalu buka layar pasang Android.
     * Hasil: status = "installing" | "needs_permission". Progres lewat event "update-progress".
     */
    @Command
    fun installUpdate(invoke: Invoke) {
        val url = invoke.getArgs().getString("url", "")
        if (url.isNullOrBlank()) {
            invoke.reject("Link update kosong")
            return
        }
        if (!Updater.canInstall(activity)) {
            Updater.openInstallPermission(activity)
            val r = JSObject()
            r.put("status", "needs_permission")
            invoke.resolve(r)
            return
        }
        Thread {
            try {
                val apk = Updater.download(activity, url) { done, total ->
                    val p = JSObject()
                    p.put("done", done)
                    p.put("total", total)
                    trigger("update-progress", p)
                }
                val problem = Updater.check(activity, apk)
                if (problem != null) {
                    invoke.reject(problem)
                    return@Thread
                }
                activity.runOnUiThread {
                    try {
                        Updater.install(activity, apk)
                        val r = JSObject()
                        r.put("status", "installing")
                        invoke.resolve(r)
                    } catch (e: Exception) {
                        invoke.reject(e.message ?: "Gagal membuka layar pasang")
                    }
                }
            } catch (e: Exception) {
                invoke.reject(e.message ?: "Gagal mengunduh update")
            }
        }.start()
    }

    @Command
    fun safeArea(invoke: Invoke) {
        invoke.resolve(safeAreaJson())
    }

    override fun onNewIntent(intent: Intent) {
        notifyIfPending()
    }

    override fun onResume() {
        notifyIfPending()
    }

    private fun notifyIfPending() {
        if (PendingStore.hasPending(activity)) trigger("share", JSObject())
    }

    @Command
    fun getPendingShares(invoke: Invoke) {
        val ret = JSObject()
        ret.put("shares", JSArray(PendingStore.drain(activity).toString()))
        invoke.resolve(ret)
    }

    @Command
    fun overlayStatus(invoke: Invoke) {
        val pm = activity.getSystemService(Context.POWER_SERVICE) as PowerManager
        val ret = JSObject()
        ret.put("supported", true)
        ret.put("granted", canDraw())
        ret.put("running", BubbleService.running)
        ret.put("powerSave", pm.isPowerSaveMode)
        invoke.resolve(ret)
    }

    @Command
    fun requestOverlayPermission(invoke: Invoke) {
        if (!canDraw() && Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            val intent = Intent(
                Settings.ACTION_MANAGE_OVERLAY_PERMISSION,
                Uri.parse("package:" + activity.packageName)
            )
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(intent)
        }
        invoke.resolve()
    }

    @Command
    fun startBubble(invoke: Invoke) {
        if (!canDraw()) {
            invoke.reject("Izin tampil di atas aplikasi lain belum diberikan")
            return
        }
        val intent = Intent(activity, BubbleService::class.java)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            activity.startForegroundService(intent)
        } else {
            activity.startService(intent)
        }
        invoke.resolve()
    }

    @Command
    fun stopBubble(invoke: Invoke) {
        activity.stopService(Intent(activity, BubbleService::class.java))
        invoke.resolve()
    }

    private fun canDraw(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.M || Settings.canDrawOverlays(activity)
}
