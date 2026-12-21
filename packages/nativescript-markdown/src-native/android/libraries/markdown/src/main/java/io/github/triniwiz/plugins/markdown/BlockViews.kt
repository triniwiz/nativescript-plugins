package io.github.triniwiz.plugins.markdown

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.text.Layout
import android.text.Selection
import android.text.Spannable
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.SpanWatcher
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextWatcher
import android.text.method.ArrowKeyMovementMethod
import android.text.method.LinkMovementMethod
import android.text.style.ClickableSpan
import android.text.style.StyleSpan
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min

/** Hands TextView the rendered Spannable itself instead of a copy. */
internal object SameSpannable : Spannable.Factory() {
  override fun newSpannable(source: CharSequence): Spannable = source as? Spannable ?: super.newSpannable(source)
}

/** [LinkMovementMethod] that drops the pressed-link highlight when the touch ends. */
internal object TapLinks : LinkMovementMethod() {
  override fun onTouchEvent(widget: TextView, buffer: Spannable, event: MotionEvent): Boolean {
    val handled = super.onTouchEvent(widget, buffer, event)
    val a = event.actionMasked
    if (a == MotionEvent.ACTION_UP || a == MotionEvent.ACTION_CANCEL) Selection.removeSelection(buffer)
    return handled
  }
}

/** Link taps on selectable text, which [LinkMovementMethod] doesn't cover. */
internal object SelectableLinks : ArrowKeyMovementMethod() {
  private var downX = 0f
  private var downY = 0f

  override fun onTouchEvent(widget: TextView, buffer: Spannable, event: MotionEvent): Boolean {
    when (event.actionMasked) {
      MotionEvent.ACTION_DOWN -> {
        downX = event.x
        downY = event.y
      }

      MotionEvent.ACTION_UP -> {
        val slop = ViewConfiguration.get(widget.context).scaledTouchSlop
        if (abs(event.x - downX) < slop && abs(event.y - downY) < slop && Selection.getSelectionStart(buffer) == Selection.getSelectionEnd(buffer)) {
          val link = linkAt(widget, buffer, event)
          if (link != null) {
            link.onClick(widget)
            return true
          }
        }
      }
    }
    return super.onTouchEvent(widget, buffer, event)
  }

  private fun linkAt(widget: TextView, buffer: Spannable, event: MotionEvent): ClickableSpan? {
    val layout = widget.layout ?: return null
    val x = event.x.toInt() - widget.totalPaddingLeft + widget.scrollX
    val y = event.y.toInt() - widget.totalPaddingTop + widget.scrollY
    val line = layout.getLineForVertical(y)
    if (x < layout.getLineLeft(line) || x > layout.getLineRight(line)) return null
    val off = layout.getOffsetForHorizontal(line, x.toFloat())
    return buffer.getSpans(off, off, ClickableSpan::class.java).firstOrNull()
  }
}

/** Text for one block; [a11yPrefix] is read before it (list markers, block roles). */
@SuppressLint("ViewConstructor")
internal class BlockText(context: Context) : TextView(context) {
  var a11yPrefix: String? = null
  var a11yState: String? = null
  private var mode = -1

  init {
    setSpannableFactory(SameSpannable)
    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
  }

  override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
    val s = text
    if (s is Spanned && s.nextSpanTransition(0, s.length, MathSpan::class.java) < s.length && View.MeasureSpec.getMode(widthMeasureSpec) != View.MeasureSpec.UNSPECIFIED) {
      val max = View.MeasureSpec.getSize(widthMeasureSpec) - totalPaddingLeft - totalPaddingRight
      for (m in s.getSpans(0, s.length, MathSpan::class.java)) m.maxWidth = max
    }
    super.onMeasure(widthMeasureSpec, heightMeasureSpec)
  }

  fun style(theme: MarkdownTheme, mono: Boolean) {
    setTextSize(TypedValue.COMPLEX_UNIT_PX, theme.textSize)
    setTextColor(if (mono && theme.codeTextColor != 0) theme.codeTextColor else theme.textColor)
    if (theme.linkColor != 0) setLinkTextColor(theme.linkColor)
    typeface = if (mono) theme.monoTypeface ?: Typeface.MONOSPACE else theme.typeface
  }

  /** Shows [s]; a Spannable patched in place since the last call is already on screen. */
  fun show(s: CharSequence, selectable: Boolean) {
    val links = s is Spanned && s.nextSpanTransition(0, s.length, ClickableSpan::class.java) < s.length
    mode(if (selectable) 2 else if (links) 1 else 0)
    if (s === text) return
    detach()
    setText(s, BufferType.SPANNABLE)
  }

  /** Lets go of the shown text, which may keep changing after this view moves on. */
  fun release() {
    detach()
    setText("", BufferType.SPANNABLE)
  }

  private fun detach() {
    val old = text as? Spannable ?: return
    for (w in old.getSpans(0, old.length, SpanWatcher::class.java)) old.removeSpan(w)
    for (w in old.getSpans(0, old.length, TextWatcher::class.java)) old.removeSpan(w)
  }

  private fun mode(m: Int) {
    if (m == mode) return
    mode = m
    when (m) {
      2 -> {
        setTextIsSelectable(true)
        movementMethod = SelectableLinks
      }

      1 -> {
        setTextIsSelectable(false)
        movementMethod = TapLinks
        isFocusable = false
        isLongClickable = false
      }

      else -> {
        setTextIsSelectable(false)
        movementMethod = null
        isFocusable = false
        isClickable = false
        isLongClickable = false
      }
    }
  }

  override fun onInitializeAccessibilityNodeInfo(info: AccessibilityNodeInfo) {
    super.onInitializeAccessibilityNodeInfo(info)
    val prefix = a11yPrefix
    if (prefix != null) info.text = SpannableStringBuilder(prefix).append(' ').append(info.text ?: text)
    if (a11yState != null && Build.VERSION.SDK_INT >= 30) info.stateDescription = a11yState
  }
}

/** A code block chunk: language label and copy action on the first chunk, text scrolling sideways. */
@SuppressLint("ViewConstructor")
internal class CodeBlock(context: Context, onCopy: (CodeBlock) -> Unit) : LinearLayout(context) {
  val header = LinearLayout(context)
  val lang = TextView(context)
  val copy = TextView(context)
  val text = BlockText(context)
  private val scroller = HorizontalScrollView(context)
  private val bg = GradientDrawable()
  private val pad: Int

  init {
    orientation = VERTICAL
    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
    val d = resources.displayMetrics.density
    pad = (12 * d).toInt()
    background = bg
    header.orientation = HORIZONTAL
    header.gravity = Gravity.CENTER_VERTICAL
    header.setPadding(pad, (6 * d).toInt(), (4 * d).toInt(), 0)
    lang.alpha = 0.6f
    header.addView(lang, LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
    copy.text = "Copy"
    copy.alpha = 0.75f
    copy.setPadding(pad, (4 * d).toInt(), pad, (4 * d).toInt())
    copy.isClickable = true
    copy.isFocusable = true
    copy.contentDescription = "Copy code"
    copy.setOnClickListener { onCopy(this) }
    header.addView(copy)
    addView(header, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
    text.layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT)
    text.setHorizontallyScrolling(false)
    scroller.isHorizontalScrollBarEnabled = false
    scroller.isFillViewport = true
    scroller.addView(text)
    addView(scroller, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
  }

  fun bind(theme: MarkdownTheme, first: Boolean, last: Boolean, language: String?, code: CharSequence, selectable: Boolean) {
    bg.setColor(theme.codeBackground)
    val r = 8 * resources.displayMetrics.density
    val top = if (first) r else 0f
    val bottom = if (last) r else 0f
    bg.cornerRadii = floatArrayOf(top, top, top, top, bottom, bottom, bottom, bottom)
    header.visibility = if (first) VISIBLE else GONE
    lang.text = language ?: ""
    lang.setTextSize(TypedValue.COMPLEX_UNIT_PX, theme.textSize * 0.8f)
    lang.setTextColor(theme.textColor)
    copy.setTextSize(TypedValue.COMPLEX_UNIT_PX, theme.textSize * 0.8f)
    copy.setTextColor(theme.textColor)
    text.style(theme, true)
    text.setTextSize(TypedValue.COMPLEX_UNIT_PX, theme.textSize * 0.9f)
    text.setPadding(pad, if (first) pad / 2 else 0, pad, if (last) pad else 0)
    text.a11yPrefix = if (first) (if (language.isNullOrEmpty()) "Code block." else "Code block, $language.") else null
    text.show(code, selectable)
  }
}

internal class RuleView(context: Context) : View(context) {
  private val paint = Paint()
  private val h = (1 * resources.displayMetrics.density).coerceAtLeast(1f)

  init {
    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, (16 * resources.displayMetrics.density).toInt())
    importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
  }

  fun bind(theme: MarkdownTheme) {
    paint.color = theme.ruleColor
    invalidate()
  }

  override fun onDraw(canvas: Canvas) {
    val y = height / 2f
    canvas.drawRect(paddingLeft.toFloat(), y - h / 2, (width - paddingRight).toFloat(), y + h / 2, paint)
  }
}

/** Column widths shared by the chunks of one table so their columns line up. */
internal class TableWidths(var cols: IntArray)

/** A table chunk drawn from StaticLayouts, one per cell. */
@SuppressLint("ViewConstructor")
internal class TableGrid(context: Context) : View(context) {
  private val paint = TextPaint(Paint.ANTI_ALIAS_FLAG)
  private val headPaint = Paint()
  private val line = Paint()
  private val pad = (8 * resources.displayMetrics.density).toInt()
  private val maxCol = (280 * resources.displayMetrics.density).toInt()
  private var cells: Array<CharSequence> = emptyArray()
  private var cellRows = IntArray(0)
  private var cellCols = IntArray(0)
  private var aligns = ByteArray(0)
  private var headRows = 0
  private var rows = 0
  private var layouts: Array<Layout?> = emptyArray()
  private var colX = IntArray(1)
  private var rowY = IntArray(1)
  var widths: TableWidths? = null

  /** Set when this chunk widened a shared column. */
  var widened = false

  fun bind(theme: MarkdownTheme, text: CharSequence, table: TableData, shared: TableWidths) {
    paint.textSize = theme.textSize
    paint.color = theme.textColor
    paint.typeface = theme.typeface
    paint.linkColor = if (theme.linkColor != 0) theme.linkColor else paint.linkColor
    headPaint.color = theme.codeBackground
    line.color = theme.tableBorderColor
    line.strokeWidth = max(1f, resources.displayMetrics.density)
    aligns = table.aligns
    headRows = table.headRows
    rows = table.rows
    val n = table.cells.size / 4
    cellRows = IntArray(n) { table.cells[it * 4] }
    cellCols = IntArray(n) { table.cells[it * 4 + 1] }
    cells = Array(n) {
      val s = table.cells[it * 4 + 2].coerceIn(0, text.length)
      val e = table.cells[it * 4 + 3].coerceIn(s, text.length)
      val sub = text.subSequence(s, e)
      if (cellRows[it] < headRows) SpannableStringBuilder(sub).apply { setSpan(StyleSpan(Typeface.BOLD), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE) } else sub
    }
    val cols = max(aligns.size, (cellCols.maxOrNull() ?: -1) + 1)
    if (shared.cols.size < cols) shared.cols = shared.cols.copyOf(cols)
    widened = false
    for (i in 0 until n) {
      val w = min(maxCol, ceil(Layout.getDesiredWidth(cells[i], paint)).toInt()) + 2 * pad
      if (w > shared.cols[cellCols[i]]) {
        shared.cols[cellCols[i]] = w
        widened = true
      }
    }
    widths = shared
    layouts = arrayOfNulls(n)
    contentDescription = describe()
    requestLayout()
    invalidate()
  }

  private fun describe(): String {
    val sb = StringBuilder()
    if (headRows > 0) sb.append("Table. ")
    var row = -1
    for (i in cells.indices) {
      if (cellRows[i] != row) {
        row = cellRows[i]
        if (sb.isNotEmpty()) sb.append(". ")
        sb.append(if (row < headRows) "Header: " else "Row: ")
      } else {
        sb.append(", ")
      }
      sb.append(cells[i])
    }
    return sb.toString()
  }

  private fun align(col: Int): Layout.Alignment = when (if (col < aligns.size) aligns[col].toInt() else 0) {
    2 -> Layout.Alignment.ALIGN_CENTER
    3 -> Layout.Alignment.ALIGN_OPPOSITE
    else -> Layout.Alignment.ALIGN_NORMAL
  }

  @Suppress("DEPRECATION")
  private fun build(text: CharSequence, width: Int, col: Int): Layout =
    if (Build.VERSION.SDK_INT >= 23) {
      StaticLayout.Builder.obtain(text, 0, text.length, paint, width).setAlignment(align(col)).setIncludePad(false).build()
    } else {
      StaticLayout(text, paint, width, align(col), 1f, 0f, false)
    }

  override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
    val shared = widths?.cols ?: IntArray(0)
    val cols = shared.size
    colX = IntArray(cols + 1)
    for (c in 0 until cols) colX[c + 1] = colX[c] + shared[c]
    val rowH = IntArray(rows)
    for (i in cells.indices) {
      val c = cellCols[i]
      val l = build(cells[i], max(1, shared[c] - 2 * pad), c)
      layouts[i] = l
      val r = cellRows[i]
      if (r < rows) rowH[r] = max(rowH[r], l.height + 2 * pad)
    }
    rowY = IntArray(rows + 1)
    for (r in 0 until rows) rowY[r + 1] = rowY[r] + max(rowH[r], (paint.textSize + 2 * pad).toInt())
    setMeasuredDimension(max(colX[cols], suggestedMinimumWidth), rowY[rows])
  }

  override fun onDraw(canvas: Canvas) {
    if (headRows > 0 && rows > 0) canvas.drawRect(0f, 0f, colX.last().toFloat(), rowY[min(headRows, rows)].toFloat(), headPaint)
    for (i in cells.indices) {
      val l = layouts[i] ?: continue
      val r = cellRows[i]
      if (r >= rows) continue
      canvas.save()
      canvas.translate((colX[cellCols[i]] + pad).toFloat(), (rowY[r] + pad).toFloat())
      l.draw(canvas)
      canvas.restore()
    }
    val right = colX.last().toFloat()
    val bottom = rowY.last().toFloat()
    for (y in rowY) canvas.drawLine(0f, y.toFloat(), right, y.toFloat(), line)
    for (x in colX) canvas.drawLine(x.toFloat(), 0f, x.toFloat(), bottom, line)
  }

  private var downX = 0f
  private var downY = 0f

  @SuppressLint("ClickableViewAccessibility")
  override fun onTouchEvent(event: MotionEvent): Boolean {
    when (event.actionMasked) {
      MotionEvent.ACTION_DOWN -> {
        downX = event.x
        downY = event.y
        return linkAt(event.x, event.y) != null
      }

      MotionEvent.ACTION_UP -> {
        val slop = ViewConfiguration.get(context).scaledTouchSlop
        if (abs(event.x - downX) < slop && abs(event.y - downY) < slop) {
          val link = linkAt(event.x, event.y) ?: return false
          link.onClick(this)
          return true
        }
      }
    }
    return false
  }

  private fun linkAt(x: Float, y: Float): ClickableSpan? {
    for (i in cells.indices) {
      val l = layouts[i] ?: continue
      val r = cellRows[i]
      if (r >= rows) continue
      val lx = x - colX[cellCols[i]] - pad
      val ly = y - rowY[r] - pad
      if (lx < 0 || ly < 0 || lx > l.width || ly > l.height) continue
      val s = cells[i] as? Spanned ?: return null
      val line = l.getLineForVertical(ly.toInt())
      val off = l.getOffsetForHorizontal(line, lx)
      return s.getSpans(off, off, ClickableSpan::class.java).firstOrNull()
    }
    return null
  }
}

@SuppressLint("ViewConstructor")
internal class TableBlock(context: Context) : HorizontalScrollView(context) {
  val grid = TableGrid(context)

  init {
    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
    isHorizontalScrollBarEnabled = false
    addView(grid, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT))
  }
}

internal class Placeholder(context: Context) : View(context) {
  init {
    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1)
    importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
  }
}
