package com.sipindel.capture

import androidx.core.content.FileProvider

/** FileProvider sendiri supaya tidak bentrok dengan FileProvider lain di manifest. */
class UpdateFileProvider : FileProvider()
