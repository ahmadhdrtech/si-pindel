package com.sipindel.capture

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

/**
 * Antrean kecil untuk teks yang dibagikan sebelum WebView siap.
 * Disimpan di SharedPreferences supaya tidak hilang kalau proses app dimulai ulang.
 */
object PendingStore {
    private const val PREFS = "sipindel_capture"
    private const val KEY = "pending"
    private const val MAX = 20

    @Synchronized
    fun add(context: Context, type: String, text: String? = null, subject: String? = null) {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val arr = JSONArray(prefs.getString(KEY, "[]"))
        val obj = JSONObject().put("type", type)
        if (!text.isNullOrBlank()) obj.put("text", text.take(10_000))
        if (!subject.isNullOrBlank()) obj.put("subject", subject.take(500))
        arr.put(obj)
        val trimmed = JSONArray()
        val start = maxOf(0, arr.length() - MAX)
        for (i in start until arr.length()) trimmed.put(arr.get(i))
        prefs.edit().putString(KEY, trimmed.toString()).apply()
    }

    @Synchronized
    fun hasPending(context: Context): Boolean {
        val raw = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, "[]")
        return raw != null && raw != "[]"
    }

    @Synchronized
    fun drain(context: Context): JSONArray {
        val prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val arr = JSONArray(prefs.getString(KEY, "[]"))
        prefs.edit().putString(KEY, "[]").apply()
        return arr
    }

    fun openApp(context: Context) {
        val launch = context.packageManager.getLaunchIntentForPackage(context.packageName) ?: return
        launch.addFlags(
            android.content.Intent.FLAG_ACTIVITY_NEW_TASK or
                android.content.Intent.FLAG_ACTIVITY_REORDER_TO_FRONT or
                android.content.Intent.FLAG_ACTIVITY_SINGLE_TOP
        )
        launch.putExtra("sipindel_capture", true)
        context.startActivity(launch)
    }
}
