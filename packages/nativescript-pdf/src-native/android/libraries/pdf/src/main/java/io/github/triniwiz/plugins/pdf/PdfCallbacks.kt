package io.github.triniwiz.plugins.pdf

import android.graphics.Bitmap
import java.nio.ByteBuffer

fun interface PdfDocumentCallback {
  fun onComplete(document: PdfDocument?, error: Exception?)
}

fun interface PdfBitmapCallback {
  fun onComplete(bitmap: Bitmap?, error: Exception?)
}

fun interface PdfBufferCallback {
  fun onComplete(buffer: ByteBuffer?, error: Exception?)
}

fun interface PdfErrorCallback {
  fun onComplete(error: Exception?)
}

/** [code]: 1 file, 2 format, 3 password, 4 security handler, 5 other. */
class PdfException(val code: Int, message: String) : Exception(message) {
  companion object {
    const val FILE = 1
    const val FORMAT = 2
    const val PASSWORD = 3
    const val SECURITY = 4
    const val OTHER = 5

    internal fun fromCode(code: Int): PdfException = PdfException(
      code, when (code) {
        FILE -> "Unable to read the file"
        FORMAT -> "Invalid or corrupt PDF"
        PASSWORD -> "Incorrect password"
        SECURITY -> "Unsupported security handler"
        else -> "Unable to open the PDF"
      }
    )
  }
}

class PdfSaveOptions {
  var incremental = false
  var removeSecurity = false
  var encrypt = false
  var userPassword: String? = null
  var ownerPassword: String? = null

  /** PDF permission bits (ISO 32000 table 22). */
  var permissions = -1

  /** 0 AES-256, 1 AES-128, 2 RC4. */
  var algorithm = 0

  companion object {
    internal val DEFAULT = PdfSaveOptions()
  }
}
