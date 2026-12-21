package io.github.triniwiz.plugins.markdown

import java.nio.ByteBuffer

class MarkdownDocument(extensions: Int = -1, flags: Int = 0) : AutoCloseable {
  val handle: Long = NativeMarkdown.nativeCreate(extensions, flags)
  val reader = OpsReader(flags and DocumentFlags.UTF8 != 0)
  private var generation = -1
  private var buffer: ByteBuffer? = null

  val blocks: List<Block> get() = reader.blocks

  fun append(chunk: String) = NativeMarkdown.nativeAppend(handle, chunk, true)

  fun finish() = NativeMarkdown.nativeFinish(handle)

  fun clear() = NativeMarkdown.nativeClear(handle)

  fun setText(text: String, finished: Boolean = true) = NativeMarkdown.nativeSetText(handle, text, finished)

  /** `last < 0` follows the end of the document. */
  fun setWindow(first: Int, last: Int) = NativeMarkdown.nativeSetWindow(handle, first, last)

  val length: Int get() = NativeMarkdown.nativeLength(handle)

  /** Pulls pending ops into [blocks]; returns the number of bytes read. */
  fun flush(listener: OpsListener? = null): Int = apply(NativeMarkdown.nativeFlush(handle), listener)

  /** Applies the result of [NativeMarkdown.nativeFlush]. */
  fun apply(r: Long, listener: OpsListener? = null): Int {
    val gen = (r ushr 32).toInt()
    val len = r.toInt()
    if (len == 0) return 0
    var b = buffer
    if (gen != generation || b == null) {
      b = NativeMarkdown.nativeBuffer(handle)
      reader.onNewBuffer(b)
      buffer = b
      generation = gen
    }
    reader.apply(b, len, listener)
    return len
  }

  override fun close() = NativeMarkdown.nativeDestroy(handle)
}
