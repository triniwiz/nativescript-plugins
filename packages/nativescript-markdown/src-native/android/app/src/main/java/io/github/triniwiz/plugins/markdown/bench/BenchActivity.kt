package io.github.triniwiz.plugins.markdown.bench

import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.text.Layout
import android.text.PrecomputedText
import android.text.StaticLayout
import android.text.TextPaint
import android.util.Log
import android.widget.ScrollView
import android.widget.TextView
import io.github.triniwiz.plugins.markdown.ComposerMark
import io.github.triniwiz.plugins.markdown.MarkdownDocument
import io.github.triniwiz.plugins.markdown.MarkdownEditText
import io.github.triniwiz.plugins.markdown.Command
import io.github.triniwiz.plugins.markdown.DocumentFlags
import io.github.triniwiz.plugins.markdown.NativeComposer
import io.github.triniwiz.plugins.markdown.Style
import io.github.triniwiz.plugins.markdown.MarkdownTheme
import io.github.triniwiz.plugins.markdown.NativeMarkdown
import io.github.triniwiz.plugins.markdown.OpsListener
import io.github.triniwiz.plugins.markdown.Spans
import java.io.File
import java.nio.charset.StandardCharsets
import kotlin.random.Random

class BenchActivity : Activity() {
  private val lines = StringBuilder()
  private lateinit var view: TextView

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    if (intent?.getStringExtra("mode") == "view") {
      ViewBench.start(this, intent?.getStringExtra("doc"))
      return
    }
    view = TextView(this).apply { textSize = 11f; setPadding(16, 16, 16, 16) }
    setContentView(ScrollView(this).apply { addView(view) })
    Thread({
      try {
        run()
      } catch (t: Throwable) {
        out("FAILED: ${Log.getStackTraceString(t)}")
      }
      File(filesDir, "bench.txt").writeText(lines.toString())
      out("MDBENCH_DONE")
    }, "md-bench").start()
  }

  private fun out(s: String) {
    Log.i("MDBENCH", s)
    lines.append(s).append('\n')
    runOnUiThread { view.text = lines }
  }

  private fun allocOrder() {
    out("\n== Streaming after a 50 MB load ==")
    out("baseline:          " + NativeBench.nativeBenchStream(5, 1 shl 20, true))
    val text = NativeBench.nativeCorpus(42, 50 shl 20, 0)
    for ((label, flags) in listOf("after 1-thread load" to DocumentFlags.SINGLE_THREAD, "after parallel load" to 0, "again" to 0)) {
      val doc = MarkdownDocument(-1, flags)
      doc.setWindow(0, 0)
      doc.setText(text, true)
      doc.flush()
      doc.close()
      out("%-18s ".format("$label:") + NativeBench.nativeBenchStream(5, 1 shl 20, true))
    }
  }

  private fun run() {
    if (intent?.getStringExtra("mode") == "cores") {
      out("== Core count APIs, µs per call ==")
      out(NativeBench.nativeBenchCores())
      val t = System.nanoTime()
      var n = 0
      for (i in 0 until 2000) n += Runtime.getRuntime().availableProcessors()
      out("Runtime.availableProcessors %7.2f µs -> %d".format((System.nanoTime() - t) / 2000.0 / 1000.0, n / 2000))
      return
    }
    if (intent?.getStringExtra("mode") == "gc") {
      load()
      stream("chat 1 MB right after load()", NativeBench.nativeCorpus(5, 1 shl 20, 0))
      Runtime.getRuntime().gc()
      Thread.sleep(1000)
      val rt = Runtime.getRuntime()
      out("heap used %d MB of %d MB".format((rt.totalMemory() - rt.freeMemory()) shr 20, rt.maxMemory() shr 20))
      stream("chat 1 MB after GC", NativeBench.nativeCorpus(5, 1 shl 20, 0))
      return
    }
    if (intent?.getStringExtra("mode") == "alloc") {
      allocOrder()
      return
    }
    if (intent?.getStringExtra("mode") == "composer") {
      composer()
      return
    }
    out("device ${Build.MANUFACTURER} ${Build.MODEL} api ${Build.VERSION.SDK_INT} abi ${Build.SUPPORTED_ABIS.joinToString()}")
    jniFloor()
    ingress()
    load()
    out("\n" + NativeBench.nativeBenchStream(5, 1 shl 20, true))
    out(NativeBench.nativeBenchStream(5, 1 shl 20, false) + " (incremental off)")
    stream("chat 1 MB", NativeBench.nativeCorpus(5, 1 shl 20, 0))
    stream("512 KB code block", NativeBench.nativeCorpus(0, 512 shl 10, 1))
    stream("50 KB emoji paragraph", NativeBench.nativeCorpus(0, 50 shl 10, 2))
    verifyUtf8("chat 256 KB", NativeBench.nativeCorpus(5, 256 shl 10, 0))
    verifyUtf8("50 KB emoji paragraph", NativeBench.nativeCorpus(0, 50 shl 10, 2))
    decodeEncodings()
    layout()
    composer()
  }

  private fun composer() {
    val latch = java.util.concurrent.CountDownLatch(1)
    runOnUiThread {
      try {
        composerChecks()
      } catch (t: Throwable) {
        out("composer FAILED: $t")
      }
      latch.countDown()
    }
    latch.await()
  }

  private fun composerChecks() {
    out("\n== Composer ==")
    val v = MarkdownEditText(this)
    var bad = 0
    fun expect(what: String, got: String, want: String) {
      if (got != want) {
        bad++
        out("composer $what: got ${got.replace("\n", "\\n")} want ${want.replace("\n", "\\n")}")
      }
    }
    v.setText("- a")
    v.setSelection(3)
    v.editableText.insert(3, "\n")
    expect("list continues", v.markdown, "- a\n- ")
    expect("caret after marker", v.selectionStart.toString(), "6")
    v.editableText.insert(6, "\n")
    expect("empty item ends list", v.markdown, "- a\n")
    v.setText("make 🚀 bold")
    v.setSelection(8, 12)
    v.run(Command.STRONG)
    expect("bold wraps", v.markdown, "make 🚀 **bold**")
    expect("selection kept", "${v.selectionStart}-${v.selectionEnd}", "10-14")
    expect("bold styled", (v.styleAt(11) and Style.STRONG != 0).toString(), "true")
    expect("markers dimmed", (v.styleAt(8) and ComposerMark.SYNTAX != 0).toString(), "true")
    v.run(Command.STRONG)
    expect("bold unwraps", v.markdown, "make 🚀 bold")
    expect("no stale spans", (v.styleAt(9) and Style.STRONG).toString(), "0")
    v.setSelection(0)
    v.run(Command.HEADING, 2)
    expect("heading", v.markdown, "## make 🚀 bold")

    for (kb in intArrayOf(1, 8)) {
      val text = NativeBench.nativeCorpus(3, kb shl 10, 0)
      val ed = MarkdownEditText(this)
      ed.setText(text)
      val plain = android.widget.EditText(this)
      plain.setText(text)
      val n = 300
      val times = LongArray(n)
      for (where in listOf("middle", "end")) {
        val copy = android.widget.EditText(this)
        copy.setText(android.text.SpannableStringBuilder(ed.editableText))
        for ((label, x) in listOf("composer" to ed, "plain EditText" to plain, "plain + spans" to copy)) {
          val e = x.editableText
          val at = if (where == "end") e.length else text.length / 2
          for (i in 0 until n) {
            val t = System.nanoTime()
            x.beginBatchEdit()
            e.insert(at + i, if (where == "end" && i % 12 == 11) " " else "x")
            x.endBatchEdit()
            times[i] = System.nanoTime() - t
          }
          out("keystroke in %d KB at the %-6s %-15s p50 %6.1f µs  p99 %7.1f µs".format(kb, where, label, pct(times, .5), pct(times, .99)))
        }
      }
      val fresh = MarkdownEditText(this)
      fresh.setText(ed.editableText.toString())
      val sig = { x: MarkdownEditText ->
        val e = x.editableText
        e.getSpans(0, e.length, io.github.triniwiz.plugins.markdown.ComposerSpan::class.java)
          .map { "${e.getSpanStart(it)}-${e.getSpanEnd(it)}-${it.style}-${it.payload}" }.sorted()
      }
      expect("$kb KB diffed spans match a fresh editor", (sig(ed) == sig(fresh)).toString(), "true")
    }
    out("composer: " + if (bad == 0) "ok" else "$bad checks failed")
  }

  private inline fun nsPer(n: Int, block: () -> Unit): Double {
    val t = System.nanoTime()
    block()
    return (System.nanoTime() - t).toDouble() / n
  }

  private fun jniFloor() {
    out("\n== JNI call floor (ns/call) ==")
    val doc = NativeMarkdown.nativeCreate(-1, 0)
    val s = "hello"
    var crit = Double.MAX_VALUE
    var fast = Double.MAX_VALUE
    repeat(5) {
      crit = minOf(crit, critLoop(doc, 2_000_000))
      fast = minOf(fast, fastLoop(doc, s, 2_000_000))
    }
    out("@CriticalNative (long)          %6.1f\n@FastNative (long, String)      %6.1f".format(crit, fast))
    NativeMarkdown.nativeDestroy(doc)
  }

  private fun critLoop(doc: Long, n: Int): Double {
    val t = System.nanoTime()
    for (i in 0 until n) NativeBench.nativeNoop(doc)
    return (System.nanoTime() - t).toDouble() / n
  }

  private fun fastLoop(doc: Long, s: String, n: Int): Double {
    val t = System.nanoTime()
    for (i in 0 until n) NativeBench.nativeNoopString(doc, s)
    return (System.nanoTime() - t).toDouble() / n
  }

  private fun ingress() {
    out("\n== String ingress, append only, no parse (ns/call) ==")
    val emojiLong = NativeBench.nativeCorpus(0, 4096, 2)
    val asciiLong = NativeBench.nativeCorpus(9, 4096, 0).filter { it.code < 128 }.take(4096)
    val inputs = listOf(
      "ascii 8" to "token xy",
      "emoji 8" to "ok 🚀✅ go",
      "ascii 64" to asciiLong.take(64),
      "ascii 512" to asciiLong.take(512),
      "ascii 4K" to asciiLong,
      "emoji 4K" to emojiLong.take(4096),
    )
    val doc = NativeMarkdown.nativeCreate(-1, 0)
    val staging = NativeMarkdown.nativeStaging(doc, 64 * 1024)
    val encoder = StandardCharsets.UTF_8.newEncoder()
    val variants = listOf<Pair<String, (String) -> Unit>>(
      "auto (default)" to { s -> NativeMarkdown.nativeAppend(doc, s, false) },
      "utf8-region+fix" to { s -> NativeBench.nativeAppendUtf8(doc, s, false) },
      "mason get_string_lossy" to { s -> NativeBench.nativeAppendMason(doc, s, false) },
      "utf16 GetStringCritical" to { s -> NativeBench.nativeAppendCritical(doc, s, false) },
      "java encode -> direct buf" to { s ->
        staging.clear()
        encoder.reset()
        encoder.encode(java.nio.CharBuffer.wrap(s), staging, true)
        NativeMarkdown.nativeCommitStaged(doc, staging.position(), false)
      },
    )
    out("%-24s".format("variant") + inputs.joinToString("") { "%10s".format(it.first) })
    for ((name, fn) in variants) {
      val cols = inputs.map { (_, s) ->
        val n = if (s.length > 100) 20_000 else 400_000
        var best = Double.MAX_VALUE
        repeat(4) {
          NativeMarkdown.nativeClear(doc)
          val v = nsPer(n) { for (i in 0 until n) fn(s) }
          if (v < best) best = v
        }
        NativeMarkdown.nativeClear(doc)
        best
      }
      out("%-24s".format(name) + cols.joinToString("") { "%10.1f".format(it) })
    }
    NativeMarkdown.nativeDestroy(doc)
  }

  private fun load() {
    out("\n== Full load (descriptors only) + 40-block window ==")
    val theme = MarkdownTheme()
    for (mb in intArrayOf(1, 10, 50)) {
      val text = NativeBench.nativeCorpus(42, mb shl 20, 0)
      val doc = MarkdownDocument()
      doc.setWindow(0, 0)
      var best = Long.MAX_VALUE
      repeat(3) {
        val t = System.nanoTime()
        doc.setText(text, true)
        best = minOf(best, System.nanoTime() - t)
      }
      val t0 = System.nanoTime()
      doc.flush()
      val headers = System.nanoTime() - t0
      val mid = doc.length / 2
      doc.setWindow(mid, mid + 40)
      val t1 = System.nanoTime()
      doc.flush()
      val t2 = System.nanoTime()
      for (i in mid until mid + 40) doc.blocks[i].rendered = Spans.build(doc.blocks[i], theme)
      val t3 = System.nanoTime()
      out(
        "%3d MB  load %7.1f ms (%5.0f MB/s, incl. JNI string)  %7d blocks  headers->kotlin %6.1f ms  window flush+decode %6.0f µs  spans %6.0f µs".format(
          mb, best / 1e6, text.length / 1e6 / (best / 1e9), doc.length, headers / 1e6, (t2 - t1) / 1e3, (t3 - t2) / 1e3,
        ),
      )
      doc.close()
    }
  }

  private fun tokens(text: String, seed: Int): List<String> {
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

  private fun pct(v: LongArray, p: Double): Double {
    val s = v.sortedArray()
    return s[((s.size - 1) * p).toInt()] / 1e3
  }

  private fun stream(name: String, text: String) {
    val theme = MarkdownTheme()
    val toks = tokens(text, 11)
    repeat(2) { pass ->
      val doc = MarkdownDocument()
      val frames = toks.size / 4 + 1
      val append = LongArray(frames)
      val flush = LongArray(frames)
      val decodeSpans = LongArray(frames)
      var frame = 0
      var frameAppend = 0L
      var spans = 0L
      val changed = HashSet<Int>()
      val listener = object : OpsListener {
        override fun onContent(at: Int) {
          changed.add(at)
        }
      }
      val start = System.nanoTime()
      for ((i, t) in toks.withIndex()) {
        val a = System.nanoTime()
        doc.append(t)
        frameAppend += System.nanoTime() - a
        if (i % 4 == 3 || i == toks.size - 1) {
          val f0 = System.nanoTime()
          val n = doc.length
          doc.setWindow(maxOf(0, n - 40), -1)
          val r = NativeMarkdown.nativeFlush(doc.handle)
          val f1 = System.nanoTime()
          changed.clear()
          doc.apply(r, listener)
          for (k in changed) {
            val b = doc.blocks[k]
            Spans.render(b, theme)
          }
          val f2 = System.nanoTime()
          append[frame] = frameAppend
          flush[frame] = f1 - f0
          decodeSpans[frame] = f2 - f1
          spans += f2 - f1
          frameAppend = 0
          frame++
        }
      }
      if (pass == 1) verify(name, doc, text)
      doc.finish()
      doc.flush()
      val total = System.nanoTime() - start
      if (pass == 1) {
        val a = append.copyOf(frame)
        val f = flush.copyOf(frame)
        val d = decodeSpans.copyOf(frame)
        val all = LongArray(frame) { a[it] + f[it] + d[it] }
        out("\n== Streaming: $name, ${toks.size} tokens, 4 tokens/frame, window = last 40 blocks ==")
        out("per frame (µs)        p50      p99      max")
        out("append x4 (JNI+parse) %7.1f  %7.1f  %7.1f".format(pct(a, .5), pct(a, .99), pct(a, 1.0)))
        out("native flush          %7.1f  %7.1f  %7.1f".format(pct(f, .5), pct(f, .99), pct(f, 1.0)))
        out("kotlin decode+spans   %7.1f  %7.1f  %7.1f".format(pct(d, .5), pct(d, .99), pct(d, 1.0)))
        out("frame total           %7.1f  %7.1f  %7.1f".format(pct(all, .5), pct(all, .99), pct(all, 1.0)))
        out("session %.0f ms, %d blocks".format(total / 1e6, doc.length))
      }
      doc.close()
    }
  }

  /** The streamed window must match a fresh parse of the same text, rendered from scratch. */
  private fun verify(name: String, doc: MarkdownDocument, text: String) {
    val theme = MarkdownTheme()
    val ref = MarkdownDocument()
    val n = doc.length
    ref.setWindow(maxOf(0, n - 40), -1)
    ref.setText(text, false)
    ref.flush()
    var bad = 0
    for (i in maxOf(0, n - 40) until n) {
      val ca = doc.blocks[i].content ?: continue
      val cb = ref.blocks[i].content ?: continue
      val streamed = Spans.render(doc.blocks[i], theme)
      val fresh = Spans.build(ref.blocks[i], theme)
      val same = ca.text.toString() == cb.text.toString() &&
        ca.runs.contentEquals(cb.runs) &&
        ca.urls.contentEquals(cb.urls) &&
        streamed.toString() == fresh.toString() &&
        spanSignature(streamed) == spanSignature(fresh)
      if (!same) bad++
    }
    out("verify $name: " + if (bad == 0) "ok" else "$bad blocks differ")
    ref.close()
  }

  /** Streams with UTF-8 wire text, then compares every block's content with a one-shot parse. */
  private fun verifyUtf8(name: String, text: String) {
    val doc = MarkdownDocument(flags = DocumentFlags.UTF8)
    for ((i, t) in tokens(text, 5).withIndex()) {
      doc.append(t)
      if (i % 3 == 0) doc.flush()
    }
    doc.finish()
    doc.flush()
    val ref = MarkdownDocument(flags = DocumentFlags.UTF8)
    ref.setText(text, true)
    ref.flush()
    var bad = if (doc.length == ref.length) 0 else 1
    for (i in 0 until minOf(doc.length, ref.length)) {
      val ca = doc.blocks[i].content ?: continue
      val cb = ref.blocks[i].content ?: continue
      if (ca.text.toString() != cb.text.toString() || !ca.runs.contentEquals(cb.runs) || !ca.urls.contentEquals(cb.urls)) bad++
    }
    out("verify utf8 $name: " + if (bad == 0) "ok" else "$bad blocks differ")
    doc.close()
    ref.close()
  }

  private fun spanSignature(s: CharSequence): List<String> {
    val sp = s as? android.text.Spanned ?: return emptyList()
    return sp.getSpans(0, sp.length, Any::class.java)
      .map { "${sp.getSpanStart(it)}-${sp.getSpanEnd(it)}-${it.javaClass.simpleName}" }
      .sorted()
  }

  private fun decodeEncodings() {
    out("\n== Decode 400 blocks of content: UTF-16 vs UTF-8 wire text ==")
    val text = NativeBench.nativeCorpus(42, 10 shl 20, 0)
    for ((label, flags) in listOf("utf16" to 0, "utf8" to DocumentFlags.UTF8)) {
      var best = Long.MAX_VALUE
      var bytes = 0
      repeat(5) {
        val doc = MarkdownDocument(-1, flags)
        doc.setWindow(0, 0)
        doc.setText(text, true)
        doc.flush()
        val mid = doc.length / 2
        doc.setWindow(mid, mid + 400)
        val r = NativeMarkdown.nativeFlush(doc.handle)
        val buf = NativeMarkdown.nativeBuffer(doc.handle)
        doc.reader.onNewBuffer(buf)
        val t = System.nanoTime()
        doc.reader.apply(buf, r.toInt())
        best = minOf(best, System.nanoTime() - t)
        bytes = r.toInt()
        doc.close()
      }
      out("%-6s decode %7.0f µs  (%d KB)".format(label, best / 1e3, bytes / 1024))
    }
  }

  private fun layout() {
    out("\n== Layout of 40 rendered blocks at 1080 px ==")
    val theme = MarkdownTheme()
    val doc = MarkdownDocument()
    doc.setWindow(0, 0)
    doc.setText(NativeBench.nativeCorpus(42, 1 shl 20, 0), true)
    doc.flush()
    doc.setWindow(200, 240)
    doc.flush()
    val texts = (200 until 240).map { Spans.build(doc.blocks[it], theme) }
    val paint = TextPaint().apply { textSize = 42f; isAntiAlias = true }
    repeat(3) { pass ->
      val t0 = System.nanoTime()
      for (t in texts) StaticLayout.Builder.obtain(t, 0, t.length, paint, 1080).setAlignment(Layout.Alignment.ALIGN_NORMAL).build()
      val t1 = System.nanoTime()
      var pre = 0L
      if (Build.VERSION.SDK_INT >= 28) {
        val params = PrecomputedText.Params.Builder(paint).build()
        val p0 = System.nanoTime()
        for (t in texts) PrecomputedText.create(t, params)
        pre = System.nanoTime() - p0
      }
      if (pass == 2) {
        out("StaticLayout     %7.0f µs total, %5.0f µs/block".format((t1 - t0) / 1e3, (t1 - t0) / 1e3 / texts.size))
        if (pre > 0) out("PrecomputedText  %7.0f µs total, %5.0f µs/block (off the UI thread in the view)".format(pre / 1e3, pre / 1e3 / texts.size))
      }
    }
    doc.close()
  }
}
