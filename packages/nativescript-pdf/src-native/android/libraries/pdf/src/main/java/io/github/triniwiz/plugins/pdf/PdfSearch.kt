package io.github.triniwiz.plugins.pdf

import java.nio.ByteBuffer
import java.nio.ByteOrder

fun interface PdfSearchCallback {
  /** [data] holds `(start, count, rectCount, (x, y, width, height)...)` per match, null without matches. */
  fun onPage(page: Int, data: FloatArray?, pagesSearched: Int, pageCount: Int): Boolean
}

interface PdfSearchListener {
  fun onBatch(data: ByteBuffer, pagesSearched: Int, pageCount: Int, matchCount: Int)
  fun onDone(matchCount: Int, cancelled: Boolean)
}

class PdfSearchTask {
  @Volatile
  var isCancelled = false
    private set
  private var handle = 0L

  fun cancel() {
    synchronized(this) {
      isCancelled = true
      if (handle != 0L) PdfDocument.cancelSearch(handle)
    }
  }

  internal fun attach(search: Long): Boolean = synchronized(this) {
    if (isCancelled) return false
    handle = search
    true
  }

  internal fun detach() {
    synchronized(this) { handle = 0L }
  }
}

/** Accumulates `[page, pagesSearched, matchCount, matches...]` records. */
internal class PdfSearchBatch {
  private var data = FloatArray(1024)
  private var size = 0

  private fun ensure(extra: Int) {
    if (size + extra > data.size) data = data.copyOf(maxOf(data.size * 2, size + extra))
  }

  /** Returns the number of matches in [matches]. */
  fun add(page: Int, matches: FloatArray?, pagesSearched: Int): Int {
    val length = matches?.size ?: 0
    ensure(3 + length)
    val count = if (matches == null) 0 else countMatches(matches)
    data[size] = page.toFloat()
    data[size + 1] = pagesSearched.toFloat()
    data[size + 2] = count.toFloat()
    if (matches != null) System.arraycopy(matches, 0, data, size + 3, length)
    size += 3 + length
    return count
  }

  fun drain(): ByteBuffer {
    val buffer = ByteBuffer.allocateDirect(size * 4).order(ByteOrder.nativeOrder())
    buffer.asFloatBuffer().put(data, 0, size)
    size = 0
    return buffer
  }

  companion object {
    fun countMatches(matches: FloatArray): Int {
      var count = 0
      var offset = 0
      while (offset + 3 <= matches.size) {
        offset += 3 + matches[offset + 2].toInt() * 4
        count++
      }
      return count
    }
  }
}
