package io.github.triniwiz.plugins.markdown

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Typeface
import android.net.Uri
import android.util.AttributeSet
import android.util.TypedValue
import android.view.Choreographer
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.core.view.ViewCompat
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min

/** Renders a markdown document as a list of blocks, streaming appends once per frame. */
class MarkdownView @JvmOverloads constructor(context: Context, attrs: AttributeSet? = null) : FrameLayout(context, attrs) {
  interface Listener {
    /** Returns true when handled; otherwise the link opens with ACTION_VIEW. */
    fun onLinkTap(url: String): Boolean

    /** [handle] is the mention without its @. */
    fun onMentionTap(handle: String)
  }

  var document = MarkdownDocument()
    private set

  var theme = MarkdownTheme(context)
    set(value) {
      field = value
      restyle()
    }

  /** Keep the end in view while content arrives, as long as the user is at the bottom. */
  var followEnd = true
    set(value) {
      field = value
      pinned = value && !list.canScrollVertically(1)
    }

  var selectable = false
    set(value) {
      if (field == value) return
      field = value
      adapter.notifyDataSetChanged()
    }

  /** False wraps the content's height and leaves scrolling to the parent. */
  var scrollEnabled = true
    set(value) {
      if (field == value) return
      field = value
      list.isNestedScrollingEnabled = value
      list.overScrollMode = if (value) OVER_SCROLL_IF_CONTENT_SCROLLS else OVER_SCROLL_NEVER
      list.layoutParams.height = if (value) ViewGroup.LayoutParams.MATCH_PARENT else ViewGroup.LayoutParams.WRAP_CONTENT
      windowDirty = true
      schedule()
      list.requestLayout()
    }

  var listener: Listener? = null

  private val list = RecyclerView(context)
  private val manager = Manager(context)
  private val adapter = Adapter()
  private val decor = Decor()
  private val widths = HashMap<Int, TableWidths>()
  private var stamp = 0
  private var pinned = true
  private var dirty = false
  private var windowDirty = false
  private var scheduled = false

  /** True from a reset until the list lays out the new document. */
  private var fresh = true

  /** The core's window; [END] runs to the end of the document. */
  private var winFirst = 0
  private var winLast = END

  private val frame = Choreographer.FrameCallback {
    scheduled = false
    flushNow()
  }

  init {
    list.layoutManager = manager
    list.adapter = adapter
    list.itemAnimator = null
    list.clipToPadding = false
    list.addItemDecoration(decor)
    list.addOnScrollListener(object : RecyclerView.OnScrollListener() {
      override fun onScrollStateChanged(rv: RecyclerView, newState: Int) {
        if (newState != RecyclerView.SCROLL_STATE_DRAGGING) pinned = followEnd && !rv.canScrollVertically(1)
        else pinned = false
      }

      override fun onScrolled(rv: RecyclerView, dx: Int, dy: Int) {
        if (!dirty) fresh = false
        if (rv.scrollState == RecyclerView.SCROLL_STATE_SETTLING) pinned = followEnd && !rv.canScrollVertically(1)
        if (scrollEnabled && window() != packed(winFirst, winLast)) {
          windowDirty = true
          schedule()
        }
      }
    })
    addView(list, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    showNothing()
  }

  /** Replaces the document; `extensions < 0` selects the defaults, `flags` combines NativeMarkdown.FLAG_*. */
  fun configure(extensions: Int, flags: Int) {
    val old = document
    document = MarkdownDocument(extensions, flags)
    old.close()
    widths.clear()
    winFirst = 0
    winLast = END
    showNothing()
    adapter.notifyDataSetChanged()
    pinned = followEnd
  }

  fun setMarkdown(text: String, finished: Boolean = true) {
    document.setText(text, finished)
    widths.clear()
    showNothing()
    pinned = followEnd && !finished
    if (!pinned) list.scrollToPosition(0)
    markDirty()
  }

  fun append(chunk: String) {
    document.append(chunk)
    markDirty()
  }

  fun finish() {
    document.finish()
    markDirty()
  }

  fun clear() {
    document.clear()
    widths.clear()
    showNothing()
    pinned = followEnd
    markDirty()
  }

  /** Theme fields laid out as [Layout.Theme]; write them, then call [syncTheme]. */
  val themeBuffer: ByteBuffer = ByteBuffer.allocateDirect(Layout.Theme.SIZE).order(ByteOrder.nativeOrder())

  /** Replaces the theme with the fields marked in [themeBuffer]; the rest keep the context defaults. */
  fun syncTheme(typeface: Typeface?) {
    val b = themeBuffer
    val set = b.getInt(Layout.Theme.SET)
    val t = MarkdownTheme(context)
    if (set and 1 != 0) t.textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, b.getFloat(Layout.Theme.TEXT_SIZE), resources.displayMetrics)
    if (set and 2 != 0) t.textColor = b.getInt(Layout.Theme.TEXT_COLOR)
    if (set and 4 != 0) t.linkColor = b.getInt(Layout.Theme.LINK_COLOR)
    if (set and 8 != 0) t.codeTextColor = b.getInt(Layout.Theme.CODE_TEXT_COLOR)
    if (set and 16 != 0) t.codeBackground = b.getInt(Layout.Theme.CODE_BACKGROUND)
    if (set and 32 != 0) t.quoteBarColor = b.getInt(Layout.Theme.QUOTE_BAR_COLOR)
    if (set and 64 != 0) t.blockSpacing = b.getFloat(Layout.Theme.BLOCK_SPACING)
    if (set and 128 != 0) t.mentionColor = b.getInt(Layout.Theme.MENTION_COLOR)
    if (set and 256 != 0) t.spoilerColor = b.getInt(Layout.Theme.SPOILER_COLOR)
    if (typeface != null) t.typeface = typeface
    theme = t
  }

  fun setContentPadding(left: Int, top: Int, right: Int, bottom: Int) {
    list.setPadding(left, top, right, bottom)
  }

  /** Frees the native document; the view is unusable afterwards. */
  fun destroy() {
    Choreographer.getInstance().removeFrameCallback(frame)
    scheduled = false
    document.close()
  }

  /** Applies pending content now instead of on the next frame. */
  fun flushNow() {
    if (!dirty && !windowDirty) return
    dirty = false
    windowDirty = false
    adapter.changed = false
    document.flush(adapter)
    val w = window()
    if (setWindow((w ushr 32).toInt(), w.toInt())) document.flush(adapter)
    if (pinned && scrollEnabled && adapter.changed && adapter.itemCount > 0) list.scrollToPosition(adapter.itemCount - 1)
  }

  internal fun dispatchMention(handle: String) {
    listener?.onMentionTap(handle)
  }

  internal fun dispatchLink(url: String) {
    if (listener?.onLinkTap(url) == true) return
    val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url))
    if (context !is Activity) intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
      context.startActivity(intent)
    } catch (_: ActivityNotFoundException) {
    } catch (_: SecurityException) {
    }
  }

  override fun onAttachedToWindow() {
    super.onAttachedToWindow()
    if (dirty || windowDirty) schedule()
  }

  override fun onDetachedFromWindow() {
    Choreographer.getInstance().removeFrameCallback(frame)
    scheduled = false
    super.onDetachedFromWindow()
  }

  override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
    if (!scrollEnabled) flushNow()
    super.onMeasure(widthMeasureSpec, heightMeasureSpec)
  }

  private fun markDirty() {
    dirty = true
    schedule()
  }

  private fun schedule() {
    if (scheduled || !isAttachedToWindow) return
    scheduled = true
    Choreographer.getInstance().postFrameCallback(frame)
  }

  /** Ships no content until the next flush picks a window, so a large text isn't sent whole. */
  private fun showNothing() {
    setWindow(0, 0)
    fresh = true
  }

  private fun packed(first: Int, last: Int) = (first.toLong() shl 32) or (last.toLong() and 0xFFFFFFFFL)

  private fun window(): Long {
    val n = document.blocks.size
    if (!scrollEnabled) return packed(0, END)
    val first = manager.findFirstVisibleItemPosition()
    val last = manager.findLastVisibleItemPosition()
    if (fresh || first == RecyclerView.NO_POSITION) {
      return if (pinned) packed(max(0, n - INITIAL), END) else packed(0, INITIAL)
    }
    val a = max(0, first - MARGIN)
    return if (pinned && last >= n - 1 - MARGIN) packed(a, END) else packed(a, last + 1 + MARGIN)
  }

  /** Drops content that leaves the window, as the core will resend it on return. */
  private fun setWindow(first: Int, last: Int): Boolean {
    if (first == winFirst && last == winLast) return false
    val blocks = document.blocks
    for (i in winFirst until min(winLast, blocks.size)) {
      if (i < first || i >= last) {
        val b = blocks[i]
        b.content = null
        b.rendered = null
      }
    }
    document.setWindow(first, if (last == END) -1 else last)
    winFirst = first
    winLast = last
    return true
  }

  private fun restyle() {
    stamp++
    for (b in document.blocks) b.rendered = null
    widths.clear()
    adapter.notifyDataSetChanged()
  }

  private fun copyCode(view: CodeBlock) {
    val pos = list.getChildAdapterPosition(viewOf(view))
    if (pos == RecyclerView.NO_POSITION) return
    val blocks = document.blocks
    var a = pos
    while (a > 0 && blocks[a].flags and BlockFlags.FIRST_CHUNK == 0 && blocks[a - 1].kind == Kind.CODE) a--
    var b = pos
    while (b < blocks.size - 1 && blocks[b].flags and BlockFlags.LAST_CHUNK == 0 && blocks[b + 1].kind == Kind.CODE) b++
    if ((a..b).any { blocks[it].content == null }) {
      document.flush(adapter)
      setWindow(min(winFirst, a), if (winLast == END) END else max(winLast, b + 1))
      document.flush(adapter)
      windowDirty = true
      schedule()
    }
    val sb = StringBuilder()
    for (i in a..b) sb.append(document.blocks[i].content?.text ?: "")
    if (sb.endsWith("\n")) sb.setLength(sb.length - 1)
    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    cm.setPrimaryClip(ClipData.newPlainText("code", sb))
    view.copy.text = "Copied"
    view.copy.postDelayed({ view.copy.text = "Copy" }, 1500)
  }

  private fun viewOf(child: View): View {
    var v = child
    while (v.parent !== list) v = v.parent as View
    return v
  }

  private fun tableWidths(pos: Int): Pair<TableWidths, Int> {
    val blocks = document.blocks
    var a = pos
    while (a > 0 && blocks[a].flags and BlockFlags.FIRST_CHUNK == 0 && blocks[a - 1].kind == Kind.TABLE) a--
    return widths.getOrPut(blocks[a].id) { TableWidths(IntArray(0)) } to a
  }

  private fun estimate(b: Block): Int {
    val t = theme
    val line = t.textSize * 1.35f
    var w = list.width - list.paddingLeft - list.paddingRight - (b.containers.size / 2) * t.indent
    if (w <= 0) w = resources.displayMetrics.widthPixels.toFloat()
    val h = when (b.kind) {
      Kind.CODE -> (b.lines + 2) * line
      Kind.TABLE -> max(2, b.size / 40) * (line + 16 * resources.displayMetrics.density)
      Kind.HEADING -> {
        val s = t.headingScale[(b.level - 1).coerceIn(0, 5)]
        line * s * max(1f, ceil(b.size * t.textSize * 0.5f * s / w))
      }

      else -> line * max(1f, ceil(b.size * t.textSize * 0.5f / w))
    }
    return max(1, h.toInt())
  }

  private fun listMarker(b: Block): Pair<String?, String?> {
    val c = b.containers
    for (i in c.size / 2 - 1 downTo 0) {
      val packed = c[i * 2]
      if (packed and 0xFF != ContainerKind.LIST_ITEM) continue
      val flags = (packed shr 8) and 0xFF
      if (flags and ContainerFlags.FIRST == 0) return null to null
      if (flags and ContainerFlags.TASK != 0) {
        val done = flags and ContainerFlags.CHECKED != 0
        return (if (done) "Checked." else "Not checked.") to (if (done) "checked" else "not checked")
      }
      return (if (flags and ContainerFlags.ORDERED != 0) "${c[i * 2 + 1]}." else "Bullet.") to null
    }
    return null to null
  }

  private fun bind(h: Holder, b: Block, pos: Int) {
    val t = theme
    val restyle = h.stamp != stamp
    h.stamp = stamp
    when (h.type) {
      T_PLACEHOLDER -> {
        val lp = h.itemView.layoutParams
        val e = estimate(b)
        if (lp.height != e) {
          lp.height = e
          h.itemView.layoutParams = lp
        }
      }

      T_RULE -> if (restyle) (h.itemView as RuleView).bind(t)

      T_CODE -> {
        val c = b.content!!
        val text = c.text
        val end = if (text.isNotEmpty() && text[text.length - 1] == '\n') text.length - 1 else text.length
        (h.itemView as CodeBlock).bind(
          t,
          b.flags and BlockFlags.FIRST_CHUNK != 0 || b.flags and (BlockFlags.FIRST_CHUNK or BlockFlags.LAST_CHUNK) == 0,
          b.flags and BlockFlags.LAST_CHUNK != 0 || b.flags and (BlockFlags.FIRST_CHUNK or BlockFlags.LAST_CHUNK) == 0,
          c.lang,
          if (c.runs.isEmpty()) text.substring(0, end) else Spans.render(b, t).let { if (end < it.length) it.subSequence(0, end) else it },
          selectable,
        )
      }

      T_TABLE -> {
        val grid = (h.itemView as TableBlock).grid
        val (shared, first) = tableWidths(pos)
        grid.bind(t, Spans.render(b, t), b.content!!.table!!, shared)
        if (grid.widened) {
          var last = first
          val blocks = document.blocks
          while (last < blocks.size - 1 && blocks[last].flags and BlockFlags.LAST_CHUNK == 0 && blocks[last + 1].kind == Kind.TABLE) last++
          if (last > first) list.post { for (p in first..last) if (p != pos && p < adapter.itemCount) adapter.notifyItemChanged(p, PAYLOAD) }
        }
      }

      else -> {
        val v = h.itemView as BlockText
        val mono = b.kind == Kind.HTML
        if (restyle || h.kind != b.kind) {
          v.style(t, mono)
          if (b.kind == Kind.MATH) v.typeface = Typeface.create(Typeface.SERIF, Typeface.ITALIC)
          v.gravity = if (b.kind == Kind.MATH) Gravity.CENTER_HORIZONTAL else Gravity.START
          ViewCompat.setAccessibilityHeading(v, b.kind == Kind.HEADING)
          h.kind = b.kind
        }
        val (prefix, state) = listMarker(b)
        v.a11yPrefix = prefix
        v.a11yState = state
        val r = Spans.render(b, t)
        v.show(if ((b.kind == Kind.MATH || b.kind == Kind.HTML) && r.isNotEmpty()) trimNewlines(r) else r, selectable)
      }
    }
  }

  private fun trimNewlines(s: CharSequence): CharSequence {
    var a = 0
    var e = s.length
    while (a < e && s[a] == '\n') a++
    while (e > a && s[e - 1] == '\n') e--
    return if (a == 0 && e == s.length) s else s.subSequence(a, e)
  }

  private class Holder(view: View, val type: Int) : RecyclerView.ViewHolder(view) {
    var stamp = -1
    var kind = -1
  }

  private inner class Adapter : RecyclerView.Adapter<Holder>(), OpsListener {
    var changed = false

    override fun getItemCount() = document.blocks.size

    override fun getItemViewType(position: Int): Int {
      val b = document.blocks[position]
      if (b.kind == Kind.RULE) return T_RULE
      val c = b.content ?: return T_PLACEHOLDER
      return when (b.kind) {
        Kind.CODE -> T_CODE
        Kind.TABLE -> if (c.table != null) T_TABLE else T_TEXT
        else -> T_TEXT
      }
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
      val v: View = when (viewType) {
        T_PLACEHOLDER -> Placeholder(context)
        T_RULE -> RuleView(context)
        T_CODE -> CodeBlock(context) { copyCode(it) }
        T_TABLE -> TableBlock(context)
        else -> BlockText(context)
      }
      return Holder(v, viewType)
    }

    override fun onBindViewHolder(holder: Holder, position: Int) = bind(holder, document.blocks[position], position)

    override fun onBindViewHolder(holder: Holder, position: Int, payloads: MutableList<Any>) = bind(holder, document.blocks[position], position)

    override fun onViewRecycled(holder: Holder) {
      when (val v = holder.itemView) {
        is BlockText -> v.release()
        is CodeBlock -> v.text.release()
      }
    }

    override fun onReset() {
      changed = true
      notifyDataSetChanged()
    }

    override fun onInserted(at: Int, count: Int) {
      changed = true
      notifyItemRangeInserted(at, count)
    }

    override fun onRemoved(at: Int, count: Int) {
      changed = true
      notifyItemRangeRemoved(at, count)
    }

    override fun onHeaderChanged(at: Int) {
      changed = true
      notifyItemChanged(at, PAYLOAD)
    }

    override fun onContent(at: Int) {
      changed = true
      notifyItemChanged(at, PAYLOAD)
    }
  }

  private inner class Manager(context: Context) : LinearLayoutManager(context) {
    override fun canScrollVertically() = scrollEnabled && super.canScrollVertically()
  }

  /** Indents nested blocks and draws quote bars and list markers beside them. */
  private inner class Decor : RecyclerView.ItemDecoration() {
    private val bar = Paint()
    private val marker = Paint(Paint.ANTI_ALIAS_FLAG)
    private val box = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rect = RectF()
    private val density = resources.displayMetrics.density

    override fun getItemOffsets(outRect: Rect, view: View, parent: RecyclerView, state: RecyclerView.State) {
      val pos = parent.getChildAdapterPosition(view)
      if (pos == RecyclerView.NO_POSITION || pos >= document.blocks.size) return
      val b = document.blocks[pos]
      outRect.left = ((b.containers.size / 2) * theme.indent).toInt()
      outRect.bottom = spacingAfter(pos)
    }

    private fun spacingAfter(pos: Int): Int {
      val blocks = document.blocks
      if (pos + 1 >= blocks.size) return 0
      val b = blocks[pos]
      val next = blocks[pos + 1]
      if ((b.kind == Kind.CODE || b.kind == Kind.TABLE) && next.kind == b.kind && b.flags and BlockFlags.LAST_CHUNK == 0 && next.flags and BlockFlags.FIRST_CHUNK == 0) return 0
      if (b.flags and BlockFlags.TIGHT != 0 && inList(next)) return (theme.blockSpacing * 0.35f).toInt()
      return theme.blockSpacing.toInt()
    }

    private fun inList(b: Block): Boolean {
      val c = b.containers
      for (i in 0 until c.size / 2) if (c[i * 2] and 0xFF == ContainerKind.LIST_ITEM) return true
      return false
    }

    override fun onDraw(c: Canvas, parent: RecyclerView, state: RecyclerView.State) {
      val t = theme
      val blocks = document.blocks
      marker.textSize = t.textSize
      marker.color = t.textColor
      marker.typeface = t.typeface
      marker.textAlign = Paint.Align.RIGHT
      for (k in 0 until parent.childCount) {
        val child = parent.getChildAt(k)
        val pos = parent.getChildAdapterPosition(child)
        if (pos == RecyclerView.NO_POSITION || pos >= blocks.size) continue
        val b = blocks[pos]
        val cs = b.containers
        val depth = cs.size / 2
        if (depth == 0) continue
        val left = child.left - depth * t.indent
        val next = if (pos + 1 < blocks.size) blocks[pos + 1].containers else null
        var bullets = 0
        for (i in 0 until depth) {
          val packed = cs[i * 2]
          val kind = packed and 0xFF
          val flags = (packed shr 8) and 0xFF
          val x = left + i * t.indent
          when (kind) {
            ContainerKind.QUOTE -> {
              bar.color = alertColor(flags shr 4) ?: t.quoteBarColor
              val w = 3 * density
              val x0 = x + t.indent * 0.3f
              val joined = next != null && next.size > i * 2 && next[i * 2] and 0xFF == ContainerKind.QUOTE
              val bottom = child.bottom + if (joined) spacingAfter(pos) else 0
              c.drawRect(x0, child.top.toFloat(), x0 + w, bottom.toFloat(), bar)
            }

            ContainerKind.LIST_ITEM -> {
              val level = bullets++
              if (flags and ContainerFlags.FIRST == 0) continue
              val base = child.top + if (child.baseline > 0) child.baseline else (t.textSize * 1.1f).toInt()
              val right = x + t.indent - 6 * density
              if (flags and ContainerFlags.TASK != 0) {
                val s = t.textSize * 0.8f
                rect.set(right - s, base - s * 0.95f, right, base + s * 0.05f)
                box.color = t.textColor
                box.strokeWidth = 1.5f * density
                if (flags and ContainerFlags.CHECKED != 0) {
                  box.style = Paint.Style.FILL
                  box.color = if (t.linkColor != 0) t.linkColor else t.textColor
                  c.drawRoundRect(rect, 3 * density, 3 * density, box)
                  box.style = Paint.Style.STROKE
                  box.color = Color.WHITE
                  c.drawLine(rect.left + s * 0.22f, rect.top + s * 0.52f, rect.left + s * 0.42f, rect.top + s * 0.72f, box)
                  c.drawLine(rect.left + s * 0.42f, rect.top + s * 0.72f, rect.left + s * 0.8f, rect.top + s * 0.28f, box)
                } else {
                  box.style = Paint.Style.STROKE
                  c.drawRoundRect(rect, 3 * density, 3 * density, box)
                }
              } else {
                val text = if (flags and ContainerFlags.ORDERED != 0) "${cs[i * 2 + 1]}." else BULLETS[level % BULLETS.size]
                c.drawText(text, right, base.toFloat(), marker)
              }
            }
          }
        }
      }
    }

    private fun alertColor(kind: Int): Int? = when (kind) {
      1 -> Color.rgb(9, 105, 218)
      2 -> Color.rgb(26, 127, 55)
      3 -> Color.rgb(130, 80, 223)
      4 -> Color.rgb(154, 103, 0)
      5 -> Color.rgb(209, 36, 47)
      else -> null
    }
  }

  private companion object {
    const val END = Int.MAX_VALUE
    const val INITIAL = 48
    const val MARGIN = 24
    const val T_PLACEHOLDER = 0
    const val T_TEXT = 1
    const val T_CODE = 2
    const val T_RULE = 3
    const val T_TABLE = 4
    val PAYLOAD = Any()
    val BULLETS = arrayOf("•", "◦", "▪")
  }
}
