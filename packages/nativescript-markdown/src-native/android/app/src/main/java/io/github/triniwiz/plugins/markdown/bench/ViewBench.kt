package io.github.triniwiz.plugins.markdown.bench

import android.app.Activity
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.view.Choreographer
import android.view.FrameMetrics
import android.view.ViewGroup
import android.widget.ScrollView
import android.widget.TextView
import androidx.recyclerview.widget.RecyclerView
import io.github.triniwiz.plugins.markdown.MarkdownDocument
import io.github.triniwiz.plugins.markdown.MarkdownView
import io.github.triniwiz.plugins.markdown.Spans
import java.util.Random

val SAMPLE = """
# Release notes

Streaming **markdown** with *emphasis*, ~~strike~~, `inline code`, a [link](https://example.com) and an image ![diagram alt text](https://example.com/a.png).

## Lists

- First bullet
- Second bullet with **bold**
  - Nested bullet
    - Third level
1. One
2. Two
3. Three

- [ ] Write the view
- [x] Parse the stream

> A quote that wraps across more than one line so the bar runs the full height of the block.
> > And a nested quote.

> [!WARNING]
> Alerts get a colored bar.

```kotlin
fun main() {
    val greeting = "hello, a fairly long line that should scroll sideways rather than wrap in the block"
    println(greeting)
}
```

| Name | Count | Notes |
|:-----|------:|:-----:|
| apples | 3 | **fresh** |
| pears | 12 | [see](https://example.com/pears) |
| a much longer name | 7 | ok |

---

$$
E = mc^2
$$

Footnote reference[^1] and emoji 🚀✅.

[^1]: The footnote text.
""".trimIndent()

object ViewBench {
  private fun out(s: String) = Log.i("MDBENCH", s)

  private fun tokens(text: String, seed: Long): List<String> {
    val r = Random(seed)
    val out = ArrayList<String>(text.length / 5)
    var i = 0
    while (i < text.length) {
      var e = minOf(text.length, i + 2 + r.nextInt(11))
      if (e < text.length && Character.isLowSurrogate(text[e])) e++
      out.add(text.substring(i, e))
      i = e
    }
    return out
  }

  private fun pct(v: LongArray, n: Int, p: Double): Double {
    if (n == 0) return 0.0
    val s = v.copyOf(n).sortedArray()
    return s[((n - 1) * p).toInt()] / 1e3
  }

  fun start(activity: Activity, which: String?) {
    val mv = MarkdownView(activity)
    val d = activity.resources.displayMetrics.density
    mv.setContentPadding((16 * d).toInt(), (16 * d).toInt(), (16 * d).toInt(), (16 * d).toInt())
    mv.listener = object : MarkdownView.Listener {
      override fun onLinkTap(url: String): Boolean {
        out("link tapped: $url")
        return true
      }

      override fun onMentionTap(handle: String) {
        out("mention tapped: $handle")
      }
    }
    if (which == "bubble") {
      val sv = ScrollView(activity)
      mv.scrollEnabled = false
      sv.addView(mv, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
      activity.setContentView(sv)
      mv.setMarkdown(SAMPLE)
      return
    }
    activity.setContentView(mv)
    val text = if (which == "sample") SAMPLE else NativeBench.nativeCorpus(7, 96 shl 10, 0)
    val toks = tokens(text, 11)
    val n = toks.size / 4 + 2
    val ours = LongArray(n)
    val ui = LongArray(n)
    val layout = LongArray(n)
    val cpu = LongArray(n)
    var frames = 0
    var metrics = 0
    var streaming = true
    val ht = HandlerThread("metrics").apply { start() }
    val metricsListener = android.view.Window.OnFrameMetricsAvailableListener { _, m, _ ->
      if (streaming && metrics < n && Build.VERSION.SDK_INT >= 24) {
        layout[metrics] = m.getMetric(FrameMetrics.LAYOUT_MEASURE_DURATION)
        ui[metrics] = m.getMetric(FrameMetrics.ANIMATION_DURATION) + m.getMetric(FrameMetrics.LAYOUT_MEASURE_DURATION) +
          m.getMetric(FrameMetrics.DRAW_DURATION) + m.getMetric(FrameMetrics.INPUT_HANDLING_DURATION)
        metrics++
      }
    }
    if (Build.VERSION.SDK_INT >= 24) activity.window.addOnFrameMetricsAvailableListener(metricsListener, Handler(ht.looper))
    var i = 0
    val ch = Choreographer.getInstance()
    ch.postFrameCallback(object : Choreographer.FrameCallback {
      override fun doFrame(frameTimeNanos: Long) {
        val c0 = android.os.Debug.threadCpuTimeNanos()
        val t0 = System.nanoTime()
        repeat(4) { if (i < toks.size) mv.append(toks[i++]) }
        mv.flushNow()
        cpu[frames] = android.os.Debug.threadCpuTimeNanos() - c0
        ours[frames++] = System.nanoTime() - t0
        if (i < toks.size) {
          ch.postFrameCallback(this)
          return
        }
        streaming = false
        mv.finish()
        mv.flushNow()
        mv.postDelayed({
          if (Build.VERSION.SDK_INT >= 24) activity.window.removeOnFrameMetricsAvailableListener(metricsListener)
          ht.quitSafely()
          out("== MarkdownView: ${if (which == "sample") "sample" else "chat 96 KB"}, ${toks.size} tokens, 4 per frame, $frames frames ==")
          out("per frame (µs)              p50      p99      max")
          out("append x4 + flush + notify %7.1f  %7.1f  %7.1f".format(pct(ours, frames, .5), pct(ours, frames, .99), pct(ours, frames, 1.0)))
          out("  same, thread CPU time    %7.1f  %7.1f  %7.1f".format(pct(cpu, frames, .5), pct(cpu, frames, .99), pct(cpu, frames, 1.0)))
          out("layout+measure (binds)     %7.1f  %7.1f  %7.1f".format(pct(layout, metrics, .5), pct(layout, metrics, .99), pct(layout, metrics, 1.0)))
          out("UI thread total            %7.1f  %7.1f  %7.1f".format(pct(ui, metrics, .5), pct(ui, metrics, .99), pct(ui, metrics, 1.0)))
          verify(mv, text)
          if (which != "sample") load(activity)
        }, 500)
      }
    })
  }

  private fun verify(mv: MarkdownView, text: String) {
    val ref = MarkdownDocument()
    ref.setText(text, true)
    ref.flush()
    val a = mv.document.blocks
    val b = ref.blocks
    var bad = 0
    var compared = 0
    if (a.size != b.size) {
      out("block count ${a.size} != ${b.size}")
      bad++
    }
    for (k in 0 until minOf(a.size, b.size)) {
      val x = a[k]
      val y = b[k]
      if (x.kind != y.kind || x.level != y.level || x.flags != y.flags) {
        bad++
        continue
      }
      val cx = x.content ?: continue
      val cy = y.content ?: continue
      compared++
      if (cx.text.toString() != cy.text.toString() || !cx.runs.contentEquals(cy.runs) || !cx.urls.contentEquals(cy.urls) || !x.containers.contentEquals(y.containers)) {
        bad++
        if (bad < 4) out("block $k differs: '${cx.text}' vs '${cy.text}'")
      }
    }
    val rv = mv.getChildAt(0) as RecyclerView
    val theme = mv.theme
    var views = 0
    for (k in 0 until rv.childCount) {
      val child = rv.getChildAt(k)
      val pos = rv.getChildAdapterPosition(child)
      if (child !is TextView || pos < 0) continue
      val y = b[pos]
      if (y.kind == 6 || y.kind == 7) continue
      views++
      val want = Spans.build(y, theme).toString()
      if (child.text.toString() != want) {
        bad++
        out("view $pos shows '${child.text}' not '$want'")
      }
    }
    out("view: compared $compared blocks with content and $views bound text views against a one-shot parse: " + if (bad == 0) "ok" else "$bad mismatches")
    ref.close()
  }

  private fun load(activity: Activity) {
    val big = NativeBench.nativeCorpus(9, 8 shl 20, 0)
    val mv = MarkdownView(activity)
    activity.setContentView(mv)
    val t0 = System.nanoTime()
    mv.setMarkdown(big)
    mv.flushNow()
    val t1 = System.nanoTime()
    mv.post {
      val t2 = System.nanoTime()
      out("8 MB setMarkdown + flush %.1f ms (%d blocks), to first layout %.1f ms".format((t1 - t0) / 1e6, mv.document.blocks.size, (t2 - t0) / 1e6))
      val rv = mv.getChildAt(0) as RecyclerView
      val times = LongArray(120)
      var k = 0
      val ch = Choreographer.getInstance()
      ch.postFrameCallback(object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
          val s = System.nanoTime()
          rv.scrollBy(0, (600 * activity.resources.displayMetrics.density).toInt())
          mv.flushNow()
          times[k++] = System.nanoTime() - s
          if (k < times.size) ch.postFrameCallback(this) else {
            out("scroll 600dp per frame through 8 MB: scrollBy + flush p50 %.1f µs p99 %.1f µs, at block %d".format(pct(times, k, .5), pct(times, k, .99), (rv.layoutManager as androidx.recyclerview.widget.LinearLayoutManager).findFirstVisibleItemPosition()))
            out("view bench done")
          }
        }
      })
    }
  }
}
