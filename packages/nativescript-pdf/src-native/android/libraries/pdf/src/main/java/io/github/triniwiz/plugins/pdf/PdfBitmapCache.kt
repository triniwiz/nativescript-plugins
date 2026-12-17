package io.github.triniwiz.plugins.pdf

import android.graphics.Bitmap

/**
 * Fixed-budget bitmap store shared by the UI and render threads. Lookups scan a small slot
 * array, so drawing allocates nothing; evicted bitmaps are reconfigured and reused.
 * Bitmaps are never recycled explicitly because the last frame may still reference them.
 */
internal class PdfBitmapCache(@Volatile var budgetBytes: Long) {
  private var capacity = 16
  private var keys = LongArray(capacity)
  private var bitmaps = arrayOfNulls<Bitmap>(capacity)
  private var ready = BooleanArray(capacity)
  private var lastUse = LongArray(capacity)
  private var size = 0
  private var bytes = 0L

  @Synchronized
  fun get(key: Long, frame: Long): Bitmap? {
    for (i in 0 until size) {
      if (keys[i] == key && ready[i]) {
        lastUse[i] = frame
        return bitmaps[i]
      }
    }
    return null
  }

  @Synchronized
  fun contains(key: Long): Boolean {
    for (i in 0 until size) {
      if (keys[i] == key) return true
    }
    return false
  }

  /**
   * Returns a bitmap reserved for [key], or null when the budget is spent on bitmaps drawn
   * in the last two frames.
   */
  @Synchronized
  fun acquire(key: Long, width: Int, height: Int, frame: Long): Bitmap? {
    val need = width.toLong() * height * 4
    while (true) {
      if (bytes + need <= budgetBytes || size == 0) {
        val bitmap = try {
          Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        } catch (_: OutOfMemoryError) {
          return null
        }
        add(key, bitmap)
        bytes += bitmap.allocationByteCount
        return bitmap
      }
      val victim = victim(frame)
      if (victim < 0) return null
      val bitmap = bitmaps[victim]!!
      if (bitmap.allocationByteCount >= need) {
        bitmap.reconfigure(width, height, Bitmap.Config.ARGB_8888)
        keys[victim] = key
        ready[victim] = false
        lastUse[victim] = frame
        return bitmap
      }
      bytes -= bitmap.allocationByteCount
      removeAt(victim)
    }
  }

  @Synchronized
  fun publish(key: Long, frame: Long) {
    for (i in 0 until size) {
      if (keys[i] == key) {
        ready[i] = true
        lastUse[i] = frame
        return
      }
    }
  }

  @Synchronized
  fun abandon(key: Long) {
    for (i in 0 until size) {
      if (keys[i] == key) {
        keys[i] = EMPTY
        ready[i] = false
        lastUse[i] = 0
        return
      }
    }
  }

  /** Forgets every key but keeps the bitmaps for reuse. */
  @Synchronized
  fun invalidate() {
    for (i in 0 until size) {
      keys[i] = EMPTY
      ready[i] = false
    }
  }

  /** Drops bitmaps not drawn in the last two frames. */
  @Synchronized
  fun trim(frame: Long) {
    var i = size - 1
    while (i >= 0) {
      if (lastUse[i] < frame - 2) {
        bytes -= bitmaps[i]?.allocationByteCount ?: 0
        removeAt(i)
      }
      i--
    }
  }

  @Synchronized
  fun clear() {
    for (i in 0 until size) bitmaps[i] = null
    size = 0
    bytes = 0
  }

  private fun victim(frame: Long): Int {
    var best = -1
    var bestUse = Long.MAX_VALUE
    for (i in 0 until size) {
      val evictable = (keys[i] == EMPTY || ready[i]) && lastUse[i] < frame - 2
      if (evictable && lastUse[i] < bestUse) {
        bestUse = lastUse[i]
        best = i
      }
    }
    return best
  }

  private fun add(key: Long, bitmap: Bitmap) {
    if (size == capacity) {
      capacity *= 2
      keys = keys.copyOf(capacity)
      bitmaps = bitmaps.copyOf(capacity)
      ready = ready.copyOf(capacity)
      lastUse = lastUse.copyOf(capacity)
    }
    keys[size] = key
    bitmaps[size] = bitmap
    ready[size] = false
    lastUse[size] = 0
    size++
  }

  private fun removeAt(index: Int) {
    val last = size - 1
    if (index != last) {
      keys[index] = keys[last]
      bitmaps[index] = bitmaps[last]
      ready[index] = ready[last]
      lastUse[index] = lastUse[last]
    }
    bitmaps[last] = null
    size--
  }

  companion object {
    const val EMPTY = Long.MIN_VALUE
  }
}
