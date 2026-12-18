package io.github.triniwiz.plugins.pdf

import android.net.Uri
import android.os.Handler
import android.os.Looper
import java.nio.ByteBuffer
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

class Pdf {
  var scale: Float = 1F
  @JvmOverloads
  fun loadFromPath(path: String, password: String? = null): PdfDocument? {
    val document = nativeLoadFromPath(PDFInstance, path, password)
    if (document == 0L) {
      return null
    }
    return PdfDocument(document)
  }

  @JvmOverloads
  fun loadFromBuffer(buffer: ByteBuffer, password: String? = null): PdfDocument? {
    val document = nativeLoadFromBuffer(PDFInstance, buffer, password)
    if (document == 0L) {
      return null
    }
    return PdfDocument(document)
  }

  @JvmOverloads
  fun loadFromBytes(bytes: ByteArray, password: String? = null): PdfDocument? {
    val document = nativeLoadFromBytes(PDFInstance, bytes, password)
    if (document == 0L) {
      return null
    }
    return PdfDocument(document)
  }

  /** Streams the file from disk. */
  @Throws(PdfException::class)
  @JvmOverloads
  fun open(path: String, password: String? = null): PdfDocument {
    val clean = cleanPath(path)
    return opened(nativeOpenPath(PDFInstance, clean, password)).also {
      it.sourcePath = clean
      it.sourcePassword = password
    }
  }

  /** Copies the buffer's remaining bytes. */
  @Throws(PdfException::class)
  @JvmOverloads
  fun openBuffer(buffer: ByteBuffer, password: String? = null): PdfDocument {
    if (buffer.isDirect) {
      return opened(nativeOpenBuffer(PDFInstance, buffer.slice(), password))
    }
    val bytes = ByteArray(buffer.remaining())
    buffer.duplicate().get(bytes)
    return openBytes(bytes, password)
  }

  @Throws(PdfException::class)
  @JvmOverloads
  fun openBytes(bytes: ByteArray, password: String? = null): PdfDocument {
    return opened(nativeOpenBytes(PDFInstance, bytes, password))
  }

  fun openAsync(path: String, password: String?, callback: PdfDocumentCallback) {
    complete(callback) { open(path, password) }
  }

  fun openBufferAsync(buffer: ByteBuffer, password: String?, callback: PdfDocumentCallback) {
    complete(callback) { openBuffer(buffer, password) }
  }

  private inline fun complete(callback: PdfDocumentCallback, crossinline open: () -> PdfDocument) {
    backgroundExecutor.execute {
      var document: PdfDocument? = null
      val error = try {
        document = open()
        null
      } catch (e: Exception) {
        e
      }
      mainHandler.post { callback.onComplete(document, error) }
    }
  }

  /** Handles may be negative (tagged pointers); errors are -1..-5. */
  private fun opened(handle: Long): PdfDocument {
    if (handle == 0L) throw PdfException.fromCode(PdfException.OTHER)
    if (handle in -5L..-1L) throw PdfException.fromCode((-handle).toInt())
    return PdfDocument(handle)
  }

  companion object {
    internal var PDFInstance: Long = 0

    internal val mainHandler = Handler(Looper.getMainLooper())

    internal val backgroundExecutor: ExecutorService = Executors.newCachedThreadPool { runnable ->
      Thread(runnable, "PdfBackground").apply { isDaemon = true }
    }

    internal fun cleanPath(path: String): String {
      return if (path.startsWith("file://")) Uri.parse(path).path ?: path.substring(7) else path
    }

    val instance = Pdf()
    internal var isLibraryLoaded = false
    init {
      loadLib()
    }

    @JvmStatic
    fun loadLib() {
      if (!isLibraryLoaded) {
        try {
          System.loadLibrary("pdfium")
          System.loadLibrary("pdfnative")
          isLibraryLoaded = true
          PDFInstance = nativeInit()
        } catch (e: Exception) {
          e.printStackTrace()
        }
      }
    }


    @JvmStatic
    private external fun nativeInit(): Long

    @JvmStatic
    private external fun nativeRelease(instance: Long)

    @JvmStatic
    private external fun nativeLoadFromPath(instance: Long, path: String, password: String?): Long

    @JvmStatic
    private external fun nativeLoadFromBuffer(
      instance: Long,
      buffer: ByteBuffer,
      password: String?
    ): Long

    @JvmStatic
    private external fun nativeOpenPath(instance: Long, path: String, password: String?): Long

    @JvmStatic
    private external fun nativeOpenBuffer(instance: Long, buffer: ByteBuffer, password: String?): Long

    @JvmStatic
    private external fun nativeOpenBytes(instance: Long, bytes: ByteArray, password: String?): Long

    @JvmStatic
    private external fun nativeLoadFromBytes(
      instance: Long,
      bytes: ByteArray,
      password: String?
    ): Long

  }
}
