package com.sipindel.capture

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * Update dari dalam app: unduh APK rilis, cek kuncinya sama dengan app yang
 * terpasang, lalu buka layar "Pasang" Android. Karena paket & kuncinya sama,
 * Android memasang di atas versi lama dan data tetap ada.
 */
object Updater {
    fun canInstall(activity: Activity): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.O || activity.packageManager.canRequestPackageInstalls()

    fun openInstallPermission(activity: Activity) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val i = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + activity.packageName))
            i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            activity.startActivity(i)
        }
    }

    /** Unduh ke cache/updates. `progress(done, total)`; total = -1 kalau tidak diketahui. */
    fun download(activity: Activity, url: String, progress: (Long, Long) -> Unit): File {
        val dir = File(activity.cacheDir, "updates").apply { mkdirs() }
        dir.listFiles()?.forEach { it.delete() }
        val out = File(dir, "si-pindel-update.apk")
        var link = url
        var conn: HttpURLConnection
        var hops = 0
        while (true) {
            conn = (URL(link).openConnection() as HttpURLConnection).apply {
                instanceFollowRedirects = false
                connectTimeout = 20_000
                readTimeout = 60_000
                setRequestProperty("User-Agent", "Si-Pindel-app")
            }
            val code = conn.responseCode
            if (code in 300..399 && hops < 8) {
                link = URL(URL(link), conn.getHeaderField("Location")).toString()
                conn.disconnect()
                hops++
                continue
            }
            if (code != 200) throw Exception("Gagal mengunduh (HTTP $code)")
            break
        }
        val total = conn.contentLengthLong
        conn.inputStream.use { input ->
            out.outputStream().use { output ->
                val buf = ByteArray(64 * 1024)
                var done = 0L
                var lastReport = 0L
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    output.write(buf, 0, n)
                    done += n
                    if (done - lastReport > 256 * 1024) {
                        lastReport = done
                        progress(done, total)
                    }
                }
                progress(done, total)
            }
        }
        conn.disconnect()
        return out
    }

    @Suppress("DEPRECATION")
    private fun signatures(pm: PackageManager, info: android.content.pm.PackageInfo?): Set<String> =
        info?.signatures?.map { it.toCharsString() }?.toSet() ?: emptySet()

    /** null kalau aman dipasang di atas versi ini, atau pesan kenapa tidak. */
    @Suppress("DEPRECATION")
    fun check(activity: Activity, apk: File): String? {
        val pm = activity.packageManager
        val archive = pm.getPackageArchiveInfo(apk.path, PackageManager.GET_SIGNATURES)
            ?: return "File update rusak, coba unduh lagi."
        if (archive.packageName != activity.packageName) return "File ini bukan update Si Pindel."
        val installed = pm.getPackageInfo(activity.packageName, PackageManager.GET_SIGNATURES)
        val a = signatures(pm, archive)
        if (a.isNotEmpty() && a != signatures(pm, installed)) {
            return "Versi ini ditandatangani kunci lain, jadi tidak bisa dipasang di atas app sekarang. " +
                "Ekspor backup dulu, lalu uninstall dan pasang manual."
        }
        return null
    }

    fun install(activity: Activity, apk: File) {
        val uri = androidx.core.content.FileProvider.getUriForFile(activity, activity.packageName + ".sipindel.updates", apk)
        val i = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        activity.startActivity(i)
    }
}
