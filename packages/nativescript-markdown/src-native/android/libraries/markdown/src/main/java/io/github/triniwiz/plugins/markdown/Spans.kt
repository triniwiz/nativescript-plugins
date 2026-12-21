package io.github.triniwiz.plugins.markdown

import android.content.Context
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.os.Build
import android.util.TypedValue
import android.view.View
import android.widget.TextView
import android.text.Spannable
import android.text.SpannableString
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextPaint
import android.text.style.AlignmentSpan
import android.text.style.BackgroundColorSpan
import android.text.style.ClickableSpan
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.text.style.StrikethroughSpan
import android.text.style.StyleSpan
import android.text.style.SubscriptSpan
import android.text.style.SuperscriptSpan
import android.text.style.TtsSpan
import android.text.style.TypefaceSpan
import android.text.style.URLSpan
import android.text.style.UnderlineSpan

class MarkdownTheme(
  var codeBackground: Int = Color.argb(28, 127, 127, 127),
  var markBackground: Int = Color.argb(90, 255, 214, 0),
  var headingScale: FloatArray = floatArrayOf(1.75f, 1.5f, 1.25f, 1.1f, 1f, 0.9f),
) {
  /** Pixels. */
  var textSize = 16f
  var textColor = Color.BLACK

  /** 0 keeps the platform link color. */
  var linkColor = 0

  /** 0 keeps [textColor]. */
  var codeTextColor = 0
  var quoteBarColor = Color.argb(70, 127, 127, 127)
  var ruleColor = Color.argb(60, 127, 127, 127)
  var tableBorderColor = Color.argb(60, 127, 127, 127)

  /** Pixels. */
  var blockSpacing = 12f

  /** Pixels per level of quote, list or footnote nesting. */
  var indent = 24f
  var typeface: Typeface? = null
  var monoTypeface: Typeface? = null

  /** Fill over hidden spoiler text. */
  var spoilerColor = Color.rgb(140, 149, 159)

  /** 0 uses the link color. */
  var mentionColor = 0

  /** Code token colors indexed by [SyntaxToken]; index 0 is unused. */
  var syntaxColors: IntArray = opaque(Palette.SYNTAX_LIGHT)

  /** Defaults scaled for [context]: 16sp text, its primary text and link colors. */
  constructor(context: Context) : this() {
    val dm = context.resources.displayMetrics
    textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 16f, dm)
    blockSpacing = 12f * dm.density
    indent = 24f * dm.density
    val a = context.obtainStyledAttributes(intArrayOf(android.R.attr.textColorPrimary, android.R.attr.textColorLink))
    textColor = a.getColor(0, textColor)
    linkColor = a.getColor(1, 0)
    a.recycle()
    val night = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
    if (night == Configuration.UI_MODE_NIGHT_YES) syntaxColors = opaque(Palette.SYNTAX_DARK)
  }

  private fun opaque(rgb: IntArray) = IntArray(rgb.size) { rgb[it] or 0xFF000000.toInt() }

  internal fun monoSpan(): Any =
    if (Build.VERSION.SDK_INT >= 28 && monoTypeface != null) TypefaceSpan(monoTypeface!!) else TypefaceSpan("monospace")
}

/** A link that reports taps to the enclosing [MarkdownView], or opens itself outside one. */
class LinkSpan(url: String) : URLSpan(url) {
  override fun onClick(widget: View) {
    var p: Any? = widget
    while (p is View) {
      if (p is MarkdownView) {
        p.dispatchLink(url)
        return
      }
      p = p.parent
    }
    super.onClick(widget)
  }
}

private fun owner(widget: View): MarkdownView? {
  var p: Any? = widget
  while (p is View) {
    if (p is MarkdownView) return p
    p = p.parent
  }
  return null
}

/** Hidden text in [block] starting at [start], shown once tapped. */
class SpoilerSpan(private val block: Block, private val start: Int, private val color: Int) : ClickableSpan() {
  val revealed get() = block.revealed?.contains(start) == true

  override fun onClick(widget: View) {
    if (revealed) return
    (block.revealed ?: HashSet<Int>().also { block.revealed = it }).add(start)
    val text = (widget as? TextView)?.text as? Spannable
    if (text != null) {
      val s = text.getSpanStart(this)
      val e = text.getSpanEnd(this)
      text.getSpans(s, e, TtsSpan::class.java).forEach { text.removeSpan(it) }
      widget.announceForAccessibility(text.subSequence(s, e))
    }
    widget.invalidate()
  }

  override fun updateDrawState(ds: TextPaint) {
    if (revealed) return
    ds.color = color
    ds.bgColor = color
  }
}

/** An @handle that reports taps to the enclosing [MarkdownView]. */
class MentionSpan(val handle: String, private val color: Int) : ClickableSpan() {
  override fun onClick(widget: View) {
    owner(widget)?.dispatchMention(handle)
  }

  override fun updateDrawState(ds: TextPaint) {
    ds.color = if (color != 0) color else ds.linkColor
    ds.isUnderlineText = false
  }
}

object Spans {
  private const val EX = Spanned.SPAN_EXCLUSIVE_EXCLUSIVE

  /** Smaller blocks are rebuilt; larger ones keep a builder that appends patch in place. */
  private const val PATCH_MIN = 1024

  /** Brings [Block.rendered] up to date, patching it in place after an append when it can. */
  fun render(block: Block, theme: MarkdownTheme): CharSequence {
    val c = block.content ?: return ""
    val s = block.rendered as? SpannableStringBuilder
    if (block.staleText == Int.MAX_VALUE) return block.rendered ?: build(block, theme)
    if (s == null || block.staleText == 0 || block.staleRuns > c.runs.size / 4) return build(block, theme)
    block.blockSpans?.forEach { s.removeSpan(it) }
    val from = block.runSpanStart[minOf(block.staleRuns, block.runSpanStart.size - 1)]
    val spans = block.runSpans
    for (j in from until spans.size) s.removeSpan(spans[j])
    spans.subList(from, spans.size).clear()
    s.replace(block.staleText, s.length, c.text, block.staleText, c.text.length)
    addSpans(block, s, theme, block.staleRuns, true)
    return s
  }

  fun build(block: Block, theme: MarkdownTheme): CharSequence {
    val c = block.content ?: return ""
    block.runSpans.clear()
    if (c.text.length < PATCH_MIN) {
      val plain = c.runs.isEmpty() && block.kind == Kind.PARAGRAPH
      val s: CharSequence = if (plain) c.text.toString() else SpannableString(c.text).also { addSpans(block, it, theme, 0, false) }
      block.rendered = s
      block.staleText = Int.MAX_VALUE
      block.staleRuns = Int.MAX_VALUE
      return s
    }
    val s = SpannableStringBuilder(c.text)
    block.rendered = s
    addSpans(block, s, theme, 0, true)
    return s
  }

  private fun addSpans(block: Block, s: Spannable, theme: MarkdownTheme, fromRun: Int, track: Boolean) {
    val c = block.content!!
    val len = s.length
    block.blockSpans = when (block.kind) {
      Kind.HEADING -> {
        val scale = theme.headingScale[(block.level - 1).coerceIn(0, 5)]
        arrayOf(RelativeSizeSpan(scale), StyleSpan(Typeface.BOLD))
      }

      Kind.CODE, Kind.HTML -> arrayOf(theme.monoSpan())
      Kind.MATH -> arrayOf(AlignmentSpan.Standard(android.text.Layout.Alignment.ALIGN_CENTER))
      else -> null
    }
    block.blockSpans?.forEach { s.setSpan(it, 0, len, EX) }
    val r = c.runs
    val runs = r.size / 4
    val spans = block.runSpans
    val starts = when {
      !track -> null
      block.runSpanStart.size == runs + 1 -> block.runSpanStart
      else -> block.runSpanStart.copyOf(runs + 1)
    }
    for (k in fromRun until runs) {
      starts?.set(k, spans.size)
      val i = k * 4
      val start = r[i]
      val end = r[i + 1]
      val style = r[i + 2]
      val payload = r[i + 3]
      if (end <= start) continue
      fun put(span: Any) {
        s.setSpan(span, start, end, EX)
        if (track) spans.add(span)
      }
      val bold = style and Style.STRONG != 0
      val italic = style and (Style.EMPHASIS or Style.MATH) != 0
      if (bold || italic) {
        put(StyleSpan(if (bold && italic) Typeface.BOLD_ITALIC else if (bold) Typeface.BOLD else Typeface.ITALIC))
      }
      if (style and Style.STRIKE != 0) put(StrikethroughSpan())
      if (style and Style.UNDERLINE != 0) put(UnderlineSpan())
      if (style and Style.CODE != 0) {
        put(theme.monoSpan())
        put(BackgroundColorSpan(theme.codeBackground))
        if (theme.codeTextColor != 0) put(ForegroundColorSpan(theme.codeTextColor))
      }
      if (style and Style.MARK != 0) put(BackgroundColorSpan(theme.markBackground))
      if (style and Style.TOKEN != 0 && payload > 0 && payload < theme.syntaxColors.size) {
        put(ForegroundColorSpan(theme.syntaxColors[payload]))
      }
      if (style and (Style.LINK or Style.IMAGE) != 0 && payload < c.urls.size) put(LinkSpan(c.urls[payload]))
      if (style and Style.MENTION != 0 && payload < c.urls.size) {
        put(MentionSpan(c.urls[payload], if (theme.mentionColor != 0) theme.mentionColor else theme.linkColor))
      }
      if (style and Style.SPOILER != 0) {
        var first = k
        while (first > 0 && r[(first - 1) * 4 + 2] and Style.SPOILER != 0 && r[(first - 1) * 4 + 1] == r[first * 4]) first--
        val spoiler = SpoilerSpan(block, r[first * 4], theme.spoilerColor)
        put(spoiler)
        if (!spoiler.revealed) put(TtsSpan.TextBuilder("spoiler").build())
      }
      if (style and (Style.SUPERSCRIPT or Style.FOOTNOTE_REF) != 0) {
        put(SuperscriptSpan())
        put(RelativeSizeSpan(0.75f))
      }
      if (style and Style.SUBSCRIPT != 0) {
        put(SubscriptSpan())
        put(RelativeSizeSpan(0.75f))
      }
      if (style and (Style.MATH or Style.MATH_DISPLAY) != 0) {
        val tex = c.text.subSequence(start, end).toString()
        val display = style and Style.MATH_DISPLAY != 0 || block.kind == Kind.MATH
        MathLayout.of(tex, display)?.let { put(MathSpan(it, tex, display)) }
      }
    }
    if (starts != null) {
      starts[runs] = spans.size
      block.runSpanStart = starts
    }
    block.staleText = Int.MAX_VALUE
    block.staleRuns = Int.MAX_VALUE
  }
}
