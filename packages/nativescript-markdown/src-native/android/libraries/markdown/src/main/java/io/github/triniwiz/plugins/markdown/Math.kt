package io.github.triniwiz.plugins.markdown

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.text.style.ReplacementSpan
import android.util.LruCache
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.ceil
import kotlin.math.roundToInt

/** TeX laid out by the core as paths, in em with y down from the top. */
class MathLayout private constructor(b: ByteBuffer) {
  val width = b.getFloat(Layout.Math.WIDTH)
  val height = b.getFloat(Layout.Math.HEIGHT)
  val depth = b.getFloat(Layout.Math.DEPTH)
  private val paths: Array<Path>

  /** 0 draws in the text color. */
  private val colors: IntArray

  /** 0 fills. */
  private val strokes: FloatArray

  init {
    val n = b.getInt(Layout.Math.ITEMS)
    val paths = ArrayList<Path>(n)
    colors = IntArray(n)
    strokes = FloatArray(n)
    var at = Layout.Math.SIZE
    for (i in 0 until n) {
      colors[i] = b.getInt(at + Layout.MathItem.COLOR)
      if (b.getInt(at + Layout.MathItem.KIND) == MathPaint.STROKE) strokes[i] = b.getFloat(at + Layout.MathItem.STROKE)
      val verbs = b.getInt(at + Layout.MathItem.VERBS)
      val points = b.getInt(at + Layout.MathItem.POINTS)
      val v = at + Layout.MathItem.SIZE
      var p = v + (verbs + 3) / 4 * 4
      val path = Path()
      for (k in 0 until verbs) {
        when (b.get(v + k).toInt()) {
          MathVerb.MOVE -> path.moveTo(b.getFloat(p), b.getFloat(p + 4)).also { p += 8 }
          MathVerb.LINE -> path.lineTo(b.getFloat(p), b.getFloat(p + 4)).also { p += 8 }
          MathVerb.QUAD -> path.quadTo(b.getFloat(p), b.getFloat(p + 4), b.getFloat(p + 8), b.getFloat(p + 12)).also { p += 16 }
          MathVerb.CUBIC -> path.cubicTo(
            b.getFloat(p), b.getFloat(p + 4), b.getFloat(p + 8), b.getFloat(p + 12), b.getFloat(p + 16), b.getFloat(p + 20),
          ).also { p += 24 }
          else -> path.close()
        }
      }
      paths.add(path)
      at = v + (verbs + 3) / 4 * 4 + points * 8
    }
    this.paths = paths.toTypedArray()
  }

  /** Draws with the top-left corner at [x], [y], [scale] pixels per em. */
  fun draw(canvas: Canvas, x: Float, y: Float, scale: Float, paint: Paint) {
    val color = paint.color
    val style = paint.style
    val width = paint.strokeWidth
    canvas.save()
    canvas.translate(x, y)
    canvas.scale(scale, scale)
    for (i in paths.indices) {
      paint.color = if (colors[i] != 0) colors[i] else color
      if (strokes[i] > 0) {
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = strokes[i]
      } else {
        paint.style = Paint.Style.FILL
      }
      canvas.drawPath(paths[i], paint)
    }
    canvas.restore()
    paint.color = color
    paint.style = style
    paint.strokeWidth = width
  }

  companion object {
    private val NONE = Any()
    private val cache = LruCache<String, Any>(256)

    /** Null when the TeX doesn't parse. */
    @JvmStatic
    fun of(tex: String, display: Boolean): MathLayout? {
      val key = (if (display) "d" else "i") + tex
      cache.get(key)?.let { return it as? MathLayout }
      val m = NativeMarkdown.nativeMath(tex, display)?.let { MathLayout(ByteBuffer.wrap(it).order(ByteOrder.LITTLE_ENDIAN)) }
      cache.put(key, m ?: NONE)
      return m
    }
  }
}

/** Draws math in place of its TeX, at the surrounding text size (display math a little larger). */
class MathSpan(val math: MathLayout, val tex: String, private val display: Boolean) : ReplacementSpan() {
  /** Pixels available on the line; wider math shrinks to fit. */
  var maxWidth = Int.MAX_VALUE

  private fun scale(paint: Paint): Float {
    val s = paint.textSize * if (display) 1.21f else 1f
    return if (math.width * s > maxWidth && math.width > 0) maxWidth / math.width else s
  }

  override fun getSize(paint: Paint, text: CharSequence?, start: Int, end: Int, fm: Paint.FontMetricsInt?): Int {
    val s = scale(paint)
    if (fm != null) {
      paint.getFontMetricsInt(fm)
      val up = -(math.height * s).roundToInt()
      val down = (math.depth * s).roundToInt()
      fm.ascent = minOf(fm.ascent, up)
      fm.top = minOf(fm.top, up)
      fm.descent = maxOf(fm.descent, down)
      fm.bottom = maxOf(fm.bottom, down)
    }
    return ceil(math.width * s).toInt()
  }

  override fun draw(canvas: Canvas, text: CharSequence?, start: Int, end: Int, x: Float, top: Int, y: Int, bottom: Int, paint: Paint) {
    val s = scale(paint)
    math.draw(canvas, x, y - math.height * s, s, paint)
  }
}
