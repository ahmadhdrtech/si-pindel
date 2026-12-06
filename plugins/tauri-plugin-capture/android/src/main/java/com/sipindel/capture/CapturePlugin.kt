package com.sipindel.capture

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@TauriPlugin
class CapturePlugin(private val activity: Activity) : Plugin(activity) {

    override fun load(webView: WebView) {
        super.load(webView)
        notifyIfPending()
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
