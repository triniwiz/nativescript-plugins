package io.github.triniwiz.plugins.markdown

import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.CharBuffer

class TableData(
  val aligns: ByteArray,
  val headRows: Int,
  val rows: Int,
  /** row, col, start, end per cell. */
  val cells: IntArray,
)

class Content(
  val text: StringBuilder,
  /** start, end, style, payload per run, in UTF-16 units. */
  var runs: IntArray,
  var urls: Array<String>,
  var titles: Array<String>,
  val lang: String?,
  val table: TableData?,
) {
  /** Length of `text` in the stream's units: UTF-8 bytes or UTF-16 units. */
  internal var units = 0
}

class Block(
  var id: Int,
  var kind: Int,
  var level: Int,
  var flags: Int,
  var size: Int,
  var lines: Int,
) {
  /** kind | flags << 8 | depth << 16, then number, per container. */
  var containers: IntArray = EMPTY
  var content: Content? = null
  var rendered: CharSequence? = null

  /** Text and run index from which [rendered] no longer matches [content]; 0 means all of it. */
  var staleText = 0
  var staleRuns = 0
  internal var blockSpans: Array<Any>? = null
  internal val runSpans = ArrayList<Any>()
  internal var runSpanStart = IntArray(1)

  /** Starts of the spoilers shown so far. */
  var revealed: MutableSet<Int>? = null

  companion object {
    val EMPTY = IntArray(0)
  }
}

interface OpsListener {
  fun onReset() {}
  fun onInserted(at: Int, count: Int) {}
  fun onRemoved(at: Int, count: Int) {}
  fun onHeaderChanged(at: Int) {}
  fun onContent(at: Int) {}

  /** Content kept its first [keep] units and changed after them. */
  fun onAppended(at: Int, keep: Int) = onContent(at)
}

class OpsReader(private val utf8: Boolean = false) {
  val blocks = ArrayList<Block>()
  private var chars: CharBuffer? = null
  private var scratch = CharArray(256)
  private var bytes = ByteArray(256)

  fun onNewBuffer(buffer: ByteBuffer) {
    buffer.order(ByteOrder.LITTLE_ENDIAN)
    chars = if (utf8) null else buffer.duplicate().order(ByteOrder.LITTLE_ENDIAN).asCharBuffer()
  }

  fun apply(b: ByteBuffer, length: Int, listener: OpsListener? = null) {
    var p = 0
    while (p < length) {
      val op = b.get(p).toInt()
      p += 4
      when (op) {
        OpCode.RESET -> {
          blocks.clear()
          listener?.onReset()
        }

        OpCode.INSERT -> {
          val at = b.getInt(p)
          val n = b.getInt(p + 4)
          p += 8
          val items = ArrayList<Block>(n)
          repeat(n) {
            items.add(header(b, p))
            p += 16
          }
          blocks.addAll(at, items)
          listener?.onInserted(at, n)
        }

        OpCode.REMOVE -> {
          val at = b.getInt(p)
          val n = b.getInt(p + 4)
          p += 8
          blocks.subList(at, at + n).clear()
          listener?.onRemoved(at, n)
        }

        OpCode.UPDATE -> {
          val at = b.getInt(p)
          val h = header(b, p + 4)
          p += 20
          val old = blocks[at]
          if (old.id != h.id) {
            blocks[at] = h
          } else {
            old.kind = h.kind
            old.level = h.level
            old.flags = h.flags
            old.size = h.size
            old.lines = h.lines
          }
          listener?.onHeaderChanged(at)
        }

        OpCode.CONTENT -> {
          val at = b.getInt(p)
          p += 8
          val nc = b.getInt(p)
          p += 4
          val containers = if (nc == 0) Block.EMPTY else IntArray(nc * 2).also {
            for (i in 0 until nc) {
              it[i * 2] = b.getInt(p)
              it[i * 2 + 1] = b.getInt(p + 4)
              p += 8
            }
          }
          p = content(b, p) { c ->
            val block = blocks[at]
            block.containers = containers
            block.content = c
            block.staleText = 0
            block.staleRuns = 0
          }
          listener?.onContent(at)
        }

        OpCode.APPEND -> {
          val at = b.getInt(p)
          val block = blocks[at]
          val c = block.content ?: throw IllegalStateException("append without content at $at")
          val keepUnits = b.getInt(p + 8)
          val keepRuns = b.getInt(p + 12)
          val keepLinks = b.getInt(p + 16)
          cursor = p + 20
          val keep = if (utf8) charIndex(c.text, c.units, keepUnits) else keepUnits
          c.text.setLength(keep)
          c.units = keepUnits + b.getInt(cursor)
          text(b, c.text)
          val nr = b.getInt(cursor)
          cursor += 4
          val runs = c.runs.copyOf((keepRuns + nr) * 4)
          for (i in keepRuns * 4 until runs.size) {
            runs[i] = b.getInt(cursor)
            cursor += 4
          }
          c.runs = runs
          val nl = b.getInt(cursor)
          cursor += 4
          if (nl > 0 || keepLinks < c.urls.size) {
            val urls = Array(keepLinks + nl) { if (it < keepLinks) c.urls[it] else "" }
            val titles = Array(keepLinks + nl) { if (it < keepLinks) c.titles[it] else "" }
            for (i in keepLinks until keepLinks + nl) {
              urls[i] = text(b)
              titles[i] = text(b)
            }
            c.urls = urls
            c.titles = titles
          }
          p = cursor
          block.staleText = minOf(block.staleText, keep)
          block.staleRuns = minOf(block.staleRuns, keepRuns)
          listener?.onAppended(at, keep)
        }

        else -> throw IllegalStateException("bad op $op at ${p - 4}")
      }
    }
  }

  private fun header(b: ByteBuffer, p: Int): Block {
    return Block(
      b.getInt(p),
      b.get(p + 4).toInt() and 0xFF,
      b.get(p + 5).toInt() and 0xFF,
      b.getShort(p + 6).toInt() and 0xFFFF,
      b.getInt(p + 8),
      b.getInt(p + 12),
    )
  }

  private var cursor = 0

  /** UTF-8 byte offset -> UTF-16 index in [s]. */
  /** The UTF-16 index of UTF-8 offset `bytes` in `s`, which is `total` bytes long; walks back from the end. */
  private fun charIndex(s: CharSequence, total: Int, bytes: Int): Int {
    var n = total
    var i = s.length
    while (i > 0 && n > bytes) {
      val ch = s[--i]
      n -= when {
        ch.code < 0x80 -> 1
        ch.code < 0x800 -> 2
        Character.isLowSurrogate(ch) -> { i--; 4 }
        else -> 3
      }
    }
    return i
  }

  private fun text(b: ByteBuffer, into: StringBuilder) {
    val n = b.getInt(cursor)
    cursor += 4
    if (n == 0) return
    if (utf8) {
      if (bytes.size < n) bytes = ByteArray(Integer.highestOneBit(n) shl 1)
      b.position(cursor)
      b.get(bytes, 0, n)
      b.position(0)
      into.append(String(bytes, 0, n, Charsets.UTF_8))
      cursor += n
    } else {
      val cb = chars!!
      if (scratch.size < n) scratch = CharArray(Integer.highestOneBit(n) shl 1)
      cb.position(cursor shr 1)
      cb.get(scratch, 0, n)
      into.append(scratch, 0, n)
      cursor += n * 2
    }
    cursor = (cursor + 3) and 3.inv()
  }

  private fun text(b: ByteBuffer): String {
    val n = b.getInt(cursor)
    cursor += 4
    if (n == 0) return ""
    val s: String
    if (utf8) {
      if (bytes.size < n) bytes = ByteArray(Integer.highestOneBit(n) shl 1)
      b.position(cursor)
      b.get(bytes, 0, n)
      b.position(0)
      s = String(bytes, 0, n, Charsets.UTF_8)
      cursor += n
    } else {
      val cb = chars!!
      if (scratch.size < n) scratch = CharArray(Integer.highestOneBit(n) shl 1)
      cb.position(cursor shr 1)
      cb.get(scratch, 0, n)
      s = String(scratch, 0, n)
      cursor += n * 2
    }
    cursor = (cursor + 3) and 3.inv()
    return s
  }

  private inline fun content(b: ByteBuffer, start: Int, sink: (Content) -> Unit): Int {
    cursor = start
    val units = b.getInt(cursor)
    val text = StringBuilder(units)
    text(b, text)
    val nr = b.getInt(cursor)
    cursor += 4
    val runs = IntArray(nr * 4)
    for (i in 0 until nr * 4) {
      runs[i] = b.getInt(cursor)
      cursor += 4
    }
    val nl = b.getInt(cursor)
    cursor += 4
    val urls = Array(nl) { "" }
    val titles = Array(nl) { "" }
    for (i in 0 until nl) {
      urls[i] = text(b)
      titles[i] = text(b)
    }
    val lang = text(b).ifEmpty { null }
    val cols = b.getInt(cursor)
    cursor += 4
    var table: TableData? = null
    if (cols > 0) {
      val head = b.getInt(cursor)
      val rows = b.getInt(cursor + 4)
      cursor += 8
      val aligns = ByteArray(cols) { b.get(cursor + it) }
      cursor = (cursor + cols + 3) and 3.inv()
      val n = b.getInt(cursor)
      cursor += 4
      val cells = IntArray(n * 4)
      for (i in 0 until n * 4) {
        cells[i] = b.getInt(cursor)
        cursor += 4
      }
      table = TableData(aligns, head, rows, cells)
    }
    sink(Content(text, runs, urls, titles, lang, table).also { it.units = units })
    return cursor
  }
}
