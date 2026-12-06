package com.sipindel.capture

import android.app.Activity
import android.content.Intent
import android.os.Bundle

/** Menerima "Bagikan" dari aplikasi lain, simpan ke antrean, lalu buka Si Pindel. */
class ShareActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        handle(intent)
        finish()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
        finish()
    }

    private fun handle(intent: Intent?) {
        if (intent?.action != Intent.ACTION_SEND) return
        val text = intent.getStringExtra(Intent.EXTRA_TEXT)
            ?: intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()
        val subject = intent.getStringExtra(Intent.EXTRA_SUBJECT)
        if (text.isNullOrBlank() && subject.isNullOrBlank()) return
        // Banyak aplikasi mengisi subject = judul dan text = link; jangan dobel kalau sama.
        val cleanSubject = if (subject != null && text != null && text.contains(subject)) null else subject
        PendingStore.add(this, "share", text, cleanSubject)
        PendingStore.openApp(this)
    }
}
