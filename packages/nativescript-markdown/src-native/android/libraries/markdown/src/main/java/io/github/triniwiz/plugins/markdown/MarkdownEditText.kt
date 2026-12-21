package io.github.triniwiz.plugins.markdown

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.text.Editable
import android.text.InputType
import android.text.Spanned
import android.text.TextWatcher
import android.text.TextPaint
import android.text.style.MetricAffectingSpan
import android.util.AttributeSet
import android.view.Gravity
import android.widget.EditText

class ComposerEdit(val start: Int, val end: Int, val text: String, val selStart: Int, val selEnd: Int)

/** Highlighting and editing commands for markdown source, independent of any view. */
class MarkdownComposer : AutoCloseable {
  private var handle = NativeComposer.nativeCreate()
  private val out = IntArray(4)

  /** Replaces the whole text; see [NativeComposer.nativeSet]. */
  fun set(text: String): IntArray = NativeComposer.nativeSet(handle, text)

  /** See [NativeComposer.nativeEdit]; resends [full] when the composer fell out of step. */
  fun edit(start: Int, oldEnd: Int, inserted: String, full: CharSequence): IntArray =
    NativeComposer.nativeEdit(handle, start, oldEnd, inserted, full.length) ?: set(full.toString())

  fun command(selStart: Int, selEnd: Int, command: Int, arg: Int = 0, url: String? = null): ComposerEdit? {
    val s = minOf(selStart, selEnd).coerceAtLeast(0)
    val e = maxOf(selStart, selEnd).coerceAtLeast(0)
    val t = NativeComposer.nativeCommand(handle, s, e, command, arg, url, out) ?: return null
    return ComposerEdit(out[0], out[1], t, out[2], out[3])
  }

  override fun close() {
    if (handle != 0L) {
      NativeComposer.nativeDestroy(handle)
      handle = 0
    }
  }

  protected fun finalize() = close()
}

class ComposerTheme(
  val syntax: Int = Color.argb(120, 127, 127, 127),
  val link: Int = Color.rgb(25, 118, 210),
  val quote: Int = Color.argb(200, 110, 110, 110),
  val html: Int = Color.rgb(173, 20, 87),
  val checked: Int = Color.rgb(46, 125, 50),
  val codeBackground: Int = Color.argb(28, 127, 127, 127),
  val headingScale: FloatArray = floatArrayOf(1.5f, 1.3f, 1.15f, 1.05f, 1f, 0.95f),
)

/**
 * A markdown source editor: syntax is styled as it is typed, lists and quotes continue on
 * Enter, and [run] applies toolbar commands such as [Command.STRONG].
 */
open class MarkdownEditText @JvmOverloads constructor(
  context: Context,
  attrs: AttributeSet? = null,
) : EditText(context, attrs) {
  val composer = MarkdownComposer()

  var theme = ComposerTheme()
    set(value) {
      field = value
      restyleAll()
    }

  var editable = true
    set(value) {
      field = value
      isFocusable = value
      isFocusableInTouchMode = value
      isCursorVisible = value
    }

  /** Called with the style bits at the selection start when the selection or text changes. */
  var onStyleChanged: ((Int) -> Unit)? = null

  private val spans = ArrayList<Array<Any>>()
  /** style shl 32 or payload, per entry of [spans]. */
  private val keys = ArrayList<Long>()
  private var editStart = 0
  private var oldEnd = 0
  private var newEnd = 0
  private var newline = false
  private var lastStyle = -1

  /** False while the base class constructor runs, before these fields exist. */
  private var ready = false

  init {
    if (attrs == null) {
      inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
      gravity = Gravity.TOP or Gravity.START
    }
    addTextChangedListener(object : TextWatcher {
      override fun beforeTextChanged(s: CharSequence, start: Int, count: Int, after: Int) {}

      override fun onTextChanged(s: CharSequence, start: Int, before: Int, count: Int) {
        editStart = start
        oldEnd = start + before
        newEnd = start + count
        newline = before == 0 && count == 1 && s[start] == '\n'
      }

      override fun afterTextChanged(e: Editable) {
        restyle(e, editStart, oldEnd, newEnd)
        if (newline) {
          newline = false
          run(Command.NEWLINE)
        }
        notifyStyle()
      }
    })
    ready = true
    if (length() > 0) restyleAll()
  }

  /** The markdown source. */
  val markdown: String get() = text.toString()

  /** Applies a command at the selection; returns false when it did not apply. */
  @JvmOverloads
  fun run(command: Int, arg: Int = 0, url: String? = null): Boolean {
    val e = editableText ?: return false
    val ed = composer.command(selectionStart, selectionEnd, command, arg, url) ?: return false
    beginBatchEdit()
    try {
      e.replace(ed.start, ed.end, ed.text)
      setSelection(ed.selStart.coerceIn(0, e.length), ed.selEnd.coerceIn(0, e.length))
    } finally {
      endBatchEdit()
    }
    return true
  }

  /** Style bits of the text at [offset]. */
  fun styleAt(offset: Int): Int {
    val e = editableText ?: return 0
    var lo = 0
    var hi = spans.size - 1
    while (lo <= hi) {
      val mid = (lo + hi) ushr 1
      val first = spans[mid].firstOrNull()
      val s = if (first != null) e.getSpanStart(first) else -1
      val end = if (first != null) e.getSpanEnd(first) else -1
      when {
        s < 0 -> return 0
        offset < s -> hi = mid - 1
        offset >= end -> lo = mid + 1
        else -> return (keys[mid] ushr 32).toInt()
      }
    }
    return 0
  }

  override fun onSelectionChanged(selStart: Int, selEnd: Int) {
    super.onSelectionChanged(selStart, selEnd)
    if (ready) notifyStyle()
  }

  private fun notifyStyle() {
    val cb = onStyleChanged ?: return
    val at = selectionStart
    val style = if (at > 0) styleAt(at - 1) else styleAt(0)
    if (style != lastStyle) {
      lastStyle = style
      cb(style)
    }
  }

  private fun restyleAll() {
    val e = editableText ?: return
    for (a in spans) for (o in a) e.removeSpan(o)
    spans.clear()
    keys.clear()
    apply(e, composer.set(e.toString()))
  }

  private fun restyle(e: Editable, start: Int, oldEnd: Int, newEnd: Int) {
    apply(e, composer.edit(start, oldEnd, e.subSequence(start, newEnd.coerceAtMost(e.length)).toString(), e))
  }

  private fun apply(e: Editable, r: IntArray) {
    val prefix = r[1]
    val suffix = r[2]
    val oldEnd2 = (spans.size - suffix).coerceAtLeast(prefix)
    val n = (r.size - 3) / 4
    val len = e.length
    var k = 0
    while (k < n && prefix + k < oldEnd2) {
      val i = 3 + k * 4
      val key = (r[i + 2].toLong() shl 32) or (r[i + 3].toLong() and 0xFFFFFFFFL)
      if (keys[prefix + k] != key) break
      val s = r[i].coerceIn(0, len)
      val end = r[i + 1].coerceIn(s, len)
      val objs = spans[prefix + k]
      if (objs.isNotEmpty() && (e.getSpanStart(objs[0]) != s || e.getSpanEnd(objs[0]) != end)) {
        for (o in objs) e.setSpan(o, s, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
      }
      k++
    }
    val from = prefix + k
    for (i in from until oldEnd2) for (o in spans[i]) e.removeSpan(o)
    spans.subList(from, oldEnd2).clear()
    keys.subList(from, oldEnd2).clear()
    for (m in k until n) {
      val i = 3 + m * 4
      val s = r[i].coerceIn(0, len)
      val end = r[i + 1].coerceIn(s, len)
      val objs = make(r[i + 2], r[i + 3])
      for (o in objs) e.setSpan(o, s, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
      spans.add(prefix + m, objs)
      keys.add(prefix + m, (r[i + 2].toLong() shl 32) or (r[i + 3].toLong() and 0xFFFFFFFFL))
    }
  }

  private fun make(style: Int, payload: Int): Array<Any> = arrayOf(ComposerSpan(style, payload, theme))

}

/** Everything one highlight range needs in a single span, since an EditText pays per span on every edit. */
class ComposerSpan(val style: Int, val payload: Int, theme: ComposerTheme) : MetricAffectingSpan() {
  private val color: Int = when {
    style and ComposerMark.CHECKED != 0 -> theme.checked
    style and (ComposerMark.SYNTAX or ComposerMark.METADATA) != 0 -> theme.syntax
    style and (Style.LINK or Style.FOOTNOTE_REF) != 0 -> theme.link
    style and Style.HTML != 0 -> theme.html
    style and ComposerMark.QUOTE != 0 -> theme.quote
    else -> 0
  }
  private val mono = style and (Style.CODE or ComposerMark.CODE_BLOCK or Style.MATH or Style.MATH_DISPLAY) != 0
  private val background = if (mono) theme.codeBackground else 0
  private val scale = when {
    style and ComposerMark.HEADING != 0 -> theme.headingScale[((payload and 0xF) - 1).coerceIn(0, 5)]
    style and (Style.SUPERSCRIPT or Style.SUBSCRIPT) != 0 -> 0.85f
    else -> 1f
  }
  private val typeStyle = (if (style and (Style.STRONG or ComposerMark.HEADING) != 0) Typeface.BOLD else 0) or
    (if (style and Style.EMPHASIS != 0) Typeface.ITALIC else 0)
  private val strike = style and Style.STRIKE != 0 && style and ComposerMark.SYNTAX == 0

  override fun updateDrawState(tp: TextPaint) {
    apply(tp)
    if (color != 0) tp.color = color
    if (background != 0) tp.bgColor = background
    if (strike) tp.isStrikeThruText = true
  }

  override fun updateMeasureState(tp: TextPaint) = apply(tp)

  private fun apply(tp: TextPaint) {
    if (scale != 1f) tp.textSize *= scale
    if (!mono && typeStyle == 0) return
    val old = tp.typeface
    val base = if (mono) Typeface.MONOSPACE else old ?: Typeface.DEFAULT
    val want = (old?.style ?: 0) or typeStyle
    val tf = if (want == base.style) base else Typeface.create(base, want)
    val fake = want and tf.style.inv()
    if (fake and Typeface.BOLD != 0) tp.isFakeBoldText = true
    if (fake and Typeface.ITALIC != 0) tp.textSkewX = -0.25f
    tp.typeface = tf
  }
}
