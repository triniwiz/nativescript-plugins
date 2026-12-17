package io.github.triniwiz.plugins.pdf

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.animation.ValueAnimator
import android.app.ActivityManager
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.util.AttributeSet
import android.view.GestureDetector
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import android.widget.OverScroller
import java.io.Closeable
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Scrolls and zooms a [PdfDocument]. Page geometry lives in primitive arrays; only visible
 * pages are drawn. Each page shows a low-res preview, then a screen-resolution bitmap, and
 * at high zoom fixed-size tiles of the visible region. All bitmap memory is budgeted.
 */
class PdfView @JvmOverloads constructor(
  context: Context, attrs: AttributeSet? = null
) : View(context, attrs), ScaleGestureDetector.OnScaleGestureListener {

  interface Listener {
    fun onError(error: Exception)
    fun onLoad(document: PdfDocument)

    /** 1-based page that fills most of the viewport. */
    fun onPageChange(currentPage: Int)
    fun onZoomChange(scale: Float) {}

    /** [total] is -1 when the server sends no length. */
    fun onLoadProgress(loaded: Long, total: Long) {}
  }

  private class Layout(
    val count: Int,
    val pdfWidth: FloatArray,
    val left: FloatArray,
    val top: FloatArray,
    val width: FloatArray,
    val height: FloatArray,
    val docWidth: Float,
    val docHeight: Float,
    val vertical: Boolean,
    val generation: Int,
  )

  private val density = resources.displayMetrics.density
  private val mainHandler = Handler(Looper.getMainLooper())

  var listener: Listener? = null

  @Volatile
  private var layout = Layout(0, FloatArray(0), FloatArray(0), FloatArray(0), FloatArray(0), FloatArray(0), 0f, 0f, true, 0)
  private var pdfWidths = FloatArray(0)
  private var pdfHeights = FloatArray(0)
  private var layoutGeneration = 0
  private var docGeneration = 0

  @Volatile
  private var renderDocument: PdfDocument? = null
  private var backingFile: File? = null
  private var ownsBackingFile = false

  @Volatile
  private var tileFile: File? = null

  @Volatile
  private var tilesUnavailable = false

  private var currentDocument: PdfDocument? = null

  /** Setting a document cancels any pending load. */
  var document: PdfDocument?
    get() = currentDocument
    set(value) {
      if (Looper.myLooper() != Looper.getMainLooper()) {
        mainHandler.post { document = value }
        return
      }
      cancelLoad()
      applyDocument(value, null, false)
    }

  var pageSpacing = 16f * density
    set(value) {
      val v = max(0f, value)
      if (v != field) {
        field = v
        relayout(true)
      }
    }

  var pageBackgroundColor = Color.WHITE
    set(value) {
      field = value
      pagePaint.color = value
      invalidate()
    }

  /** [FIT_WIDTH] or [FIT_PAGE]. */
  var fitMode = FIT_WIDTH
    set(value) {
      if (value != field) {
        field = value
        relayout(true)
      }
    }

  /** [SCROLL_VERTICAL] or [SCROLL_HORIZONTAL]. */
  var scrollDirection = SCROLL_VERTICAL
    set(value) {
      if (value != field) {
        field = value
        relayout(true)
      }
    }

  /** Snaps scrolling to page boundaries. */
  var pagingEnabled = false

  var canSnap: Boolean
    get() = pagingEnabled
    set(value) {
      pagingEnabled = value
    }

  var showsPageIndicator = true

  var minZoom = 1f
    set(value) {
      field = max(0.1f, value)
      if (maxZoom < field) maxZoom = field
      if (zoomScale < field) zoomTo(field, animated = false)
    }

  var maxZoom = 5f
    set(value) {
      field = max(minZoom, value)
      if (zoomScale > field) zoomTo(field, animated = false)
    }

  private var zoomScale = 1f

  var zoom: Float
    get() = zoomScale
    set(value) {
      zoomTo(value, animated = false)
    }

  /** 1-based page that fills most of the viewport, 0 without a document. */
  var currentPage = 0
    private set

  val pageCount: Int
    get() = layout.count

  private var scrollPosX = 0f
  private var scrollPosY = 0f

  @Volatile
  private var tileScale = 1f
  private var reportedZoom = 1f

  private val frameCounter = AtomicLong()

  private val previewCache: PdfBitmapCache
  private val pageCache: PdfBitmapCache
  private val tileCache: PdfBitmapCache
  private val baseBudget: Long

  @Volatile
  private var snapFirst = -1

  @Volatile
  private var snapLast = -1

  @Volatile
  private var snapFast = false

  @Volatile
  private var snapTilesActive = false

  @Volatile
  private var snapTileScale = 1f

  @Volatile
  private var snapTilePageCount = 0
  private val snapTilePages = IntArray(MAX_TILE_PAGES)
  private val snapTileRanges = IntArray(MAX_TILE_PAGES * 4)

  private val renderScheduled = AtomicBoolean(false)

  @Volatile
  private var renderRequested = false
  private var frameworkTiles: FrameworkTiles? = null
  private var frameworkTilesFile: File? = null
  private val job = Job()

  private val renderTask = Runnable { renderPass() }

  private val pagePaint = Paint().apply { color = Color.WHITE }
  private val shadowPaint = Paint().apply { color = 0x22000000 }
  private val bitmapPaint = Paint(Paint.FILTER_BITMAP_FLAG)
  private val dest = RectF()
  private val tileDest = RectF()

  private val scroller = OverScroller(context)
  private var scrollerActive = false
  private var flinging = false
  private var isScaling = false
  private var zoomAnimator: ValueAnimator? = null
  private val minFlingVelocity = 50 * density

  private var fastScrolling = false
  private var lastDrawTime = 0L
  private var lastDrawMain = 0f
  private val idleCheck = Runnable {
    if (fastScrolling) {
      setFastScrolling(false)
      invalidate()
    }
  }

  private val indicatorTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    color = Color.WHITE
    textSize = 13f * resources.displayMetrics.scaledDensity
    isFakeBoldText = true
  }
  private val indicatorPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xB3000000.toInt() }
  private val thumbPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x80000000.toInt() }
  private var indicatorText = ""
  private var indicatorTextWidth = 0f
  private var indicatorVisible = false
  private val indicatorRect = RectF()
  private val hideIndicator = Runnable {
    indicatorVisible = false
    invalidate()
  }
  private var thumbDragging = false
  private var thumbDragOffset = 0f

  private val loadGeneration = AtomicInteger()

  @Volatile
  private var activeConnection: HttpURLConnection? = null

  private val memoryCallbacks = object : ComponentCallbacks2 {
    override fun onTrimMemory(level: Int) {
      trimMemory(level)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {}

    @Deprecated("Deprecated in Java")
    override fun onLowMemory() {
      trimMemory(ComponentCallbacks2.TRIM_MEMORY_COMPLETE)
    }
  }

  private val gestureDetector = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
    override fun onDown(e: MotionEvent): Boolean {
      scroller.forceFinished(true)
      scrollerActive = false
      zoomAnimator?.cancel()
      return true
    }

    override fun onScroll(e1: MotionEvent?, e2: MotionEvent, distanceX: Float, distanceY: Float): Boolean {
      if (!isScaling) {
        scrollPosX += distanceX
        scrollPosY += distanceY
        clampScroll()
        updateCurrentPage()
        showIndicator()
        invalidate()
      }
      return true
    }

    override fun onFling(e1: MotionEvent?, e2: MotionEvent, velocityX: Float, velocityY: Float): Boolean {
      if (isScaling) return true
      flinging = true
      if (pagingEnabled) {
        snapToPage(if (layout.vertical) -velocityY else -velocityX)
      } else {
        fling(-velocityX, -velocityY)
      }
      return true
    }

    override fun onDoubleTap(e: MotionEvent): Boolean {
      val target = if (zoomScale > minZoom * 1.5f) minZoom else min(maxZoom, max(minZoom, 2.5f))
      zoomTo(target, e.x, e.y, true)
      return true
    }
  }).apply {
    setIsLongpressEnabled(false)
  }

  private val scaleDetector = ScaleGestureDetector(context, this)

  init {
    isClickable = true
    isFocusable = true
    setBackgroundColor(Color.WHITE)

    val am = context.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
    val memoryClass = (am?.memoryClass ?: 128).toLong()
    baseBudget = (memoryClass * MB / 2).coerceIn(48 * MB, 160 * MB)
    previewCache = PdfBitmapCache(baseBudget / 5)
    pageCache = PdfBitmapCache(baseBudget * 2 / 5)
    tileCache = PdfBitmapCache(baseBudget * 2 / 5)

    cleanStaleFiles(context)
  }

  /** Cancels a pending load or download; its result is discarded. */
  fun cancelLoad() {
    loadGeneration.incrementAndGet()
    activeConnection?.let { connection ->
      activeConnection = null
      ioExecutor.execute { connection.disconnect() }
    }
  }

  private fun beginLoad(): Int {
    cancelLoad()
    return loadGeneration.get()
  }

  private fun deliver(generation: Int, document: PdfDocument?, file: File?, ownsFile: Boolean, error: Exception?) {
    mainHandler.post {
      if (generation != loadGeneration.get()) {
        if (ownsFile) file?.delete()
        return@post
      }
      if (document != null) {
        applyDocument(document, file, ownsFile)
        listener?.onLoad(document)
      } else {
        if (ownsFile) file?.delete()
        listener?.onError(error ?: Exception("Failed to load PDF"))
      }
    }
  }

  private fun newTempFile(): File = File.createTempFile(TEMP_PREFIX, ".pdf", context.cacheDir)

  private fun loadFromTempFile(generation: Int, password: String?, write: (File) -> Unit, fallback: () -> PdfDocument?) {
    ioExecutor.execute {
      var file: File? = null
      try {
        file = newTempFile()
        write(file)
      } catch (_: IOException) {
        file?.delete()
        file = null
      }
      try {
        val document = if (file != null) Pdf.instance.loadFromPath(file.absolutePath, password) else fallback()
        deliver(generation, document, file, file != null, if (document == null) Exception("Failed to load PDF from bytes") else null)
      } catch (e: Exception) {
        deliver(generation, null, file, file != null, e)
      }
    }
  }

  /** The bytes are written to a temporary file and opened from disk. */
  @JvmOverloads
  fun loadFromBytes(bytes: ByteArray, password: String? = null) {
    val generation = beginLoad()
    loadFromTempFile(generation, password, { file ->
      FileOutputStream(file).use { it.write(bytes) }
    }, {
      Pdf.instance.loadFromBytes(bytes, password)
    })
  }

  /** The buffer's remaining bytes are written to a temporary file and opened from disk. */
  @JvmOverloads
  fun loadFromBuffer(buffer: ByteBuffer, password: String? = null) {
    val generation = beginLoad()
    val source = buffer.duplicate()
    loadFromTempFile(generation, password, { file ->
      FileOutputStream(file).channel.use { channel ->
        val data = source.duplicate()
        while (data.hasRemaining()) channel.write(data)
      }
    }, {
      if (source.isDirect) {
        Pdf.instance.loadFromBuffer(source.slice(), password)
      } else {
        val bytes = ByteArray(source.remaining())
        source.duplicate().get(bytes)
        Pdf.instance.loadFromBytes(bytes, password)
      }
    })
  }

  @JvmOverloads
  fun loadFromPath(path: String, password: String? = null) {
    val generation = beginLoad()
    val clean = if (path.startsWith("file://")) Uri.parse(path).path ?: path.substring(7) else path
    ioExecutor.execute {
      try {
        val document = Pdf.instance.loadFromPath(clean, password)
        deliver(generation, document, File(clean), false, if (document == null) Exception("Failed to load PDF from path: $clean") else null)
      } catch (e: Exception) {
        deliver(generation, null, null, false, e)
      }
    }
  }

  /** Streams the response to a temporary file and opens it from disk. */
  @JvmOverloads
  fun loadFromUrl(url: String, password: String? = null) {
    if (url.startsWith("file://") || url.startsWith("/")) {
      loadFromPath(url, password)
      return
    }
    val generation = beginLoad()
    ioExecutor.execute {
      var file: File? = null
      try {
        val connection = URI(url).toURL().openConnection() as HttpURLConnection
        activeConnection = connection
        connection.connectTimeout = 30_000
        connection.readTimeout = 30_000
        if (generation != loadGeneration.get()) {
          connection.disconnect()
          return@execute
        }
        val status = connection.responseCode
        if (status !in 200..299) {
          throw IOException("HTTP status $status")
        }
        val total = connection.getHeaderField("Content-Length")?.toLongOrNull() ?: -1L
        val step = if (total > 0) max(total / 100, 64L * 1024) else MB
        file = newTempFile()
        var loaded = 0L
        var reported = 0L
        connection.inputStream.use { input ->
          FileOutputStream(file).use { output ->
            val chunk = ByteArray(64 * 1024)
            while (true) {
              if (generation != loadGeneration.get()) throw CancelledException()
              val read = input.read(chunk)
              if (read < 0) break
              output.write(chunk, 0, read)
              loaded += read
              if (loaded - reported >= step) {
                reported = loaded
                val value = loaded
                mainHandler.post {
                  if (generation == loadGeneration.get()) listener?.onLoadProgress(value, total)
                }
              }
            }
          }
        }
        activeConnection = null
        if (reported != loaded) {
          val value = loaded
          mainHandler.post {
            if (generation == loadGeneration.get()) listener?.onLoadProgress(value, total)
          }
        }
        val document = Pdf.instance.loadFromPath(file.absolutePath, password)
        deliver(generation, document, file, true, if (document == null) Exception("Failed to parse PDF data") else null)
      } catch (_: CancelledException) {
        file?.delete()
      } catch (e: Exception) {
        file?.delete()
        if (generation == loadGeneration.get()) {
          deliver(generation, null, null, false, e)
        }
      }
    }
  }

  /** Cancels loading and frees the document, caches and temporary files. */
  fun release() {
    cancelLoad()
    applyDocument(null, null, false)
    previewCache.clear()
    pageCache.clear()
    tileCache.clear()
  }

  private fun applyDocument(value: PdfDocument?, file: File?, ownsFile: Boolean) {
    if (ownsBackingFile) {
      backingFile?.delete()
    }
    backingFile = file
    ownsBackingFile = ownsFile
    tileFile = file
    tilesUnavailable = false
    currentDocument = value
    renderDocument = value
    docGeneration++

    var count = 0
    if (value != null) {
      val info = synchronized(nativeLock) {
        count = value.count()
        if (count > 0) ByteBuffer.allocateDirect(count * 12).order(ByteOrder.nativeOrder()).also { value.pagesInfo(it) } else null
      }
      if (info != null) {
        pdfWidths = FloatArray(count)
        pdfHeights = FloatArray(count)
        for (i in 0 until count) {
          pdfWidths[i] = max(1f, info.getFloat(i * 12 + 4))
          pdfHeights[i] = max(1f, info.getFloat(i * 12 + 8))
        }
      }
    }
    if (count == 0) {
      pdfWidths = FloatArray(0)
      pdfHeights = FloatArray(0)
    }

    previewCache.invalidate()
    pageCache.invalidate()
    tileCache.invalidate()
    scroller.forceFinished(true)
    zoomAnimator?.cancel()
    zoomScale = 1f.coerceIn(minZoom, maxZoom)
    tileScale = zoomScale
    scrollPosX = 0f
    scrollPosY = 0f
    relayout(false)
    val page = if (count > 0) 1 else 0
    if (page != currentPage) {
      currentPage = page
      updateIndicatorText()
      listener?.onPageChange(page)
    }
    notifyZoomIfChanged()
    invalidate()
  }

  override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
    super.onSizeChanged(w, h, oldw, oldh)
    if (w > 0 && h > 0) {
      val tiles = (w / TILE_SIZE + 2L) * (h / TILE_SIZE + 2L)
      tileCache.budgetBytes = max(baseBudget * 2 / 5, tiles * TILE_SIZE * TILE_SIZE * 4 * 3 / 2)
      pageCache.budgetBytes = max(baseBudget * 2 / 5, w.toLong() * h * 4 * 3)
      relayout(true)
    }
  }

  private fun relayout(preservePosition: Boolean) {
    val viewWidth = width.toFloat()
    val viewHeight = height.toFloat()
    val old = layout
    val count = pdfWidths.size

    val anchorPage = max(0, currentPage - 1)
    var anchorFraction = 0f
    val canAnchor = preservePosition && anchorPage < old.count
    if (canAnchor) {
      val start = mainStart(old, anchorPage) * zoomScale
      val extent = max(1f, mainExtent(old, anchorPage) * zoomScale)
      anchorFraction = (mainScroll(old) - start) / extent
    }

    if (viewWidth <= 0f || viewHeight <= 0f) {
      layout = Layout(count, pdfWidths, FloatArray(count), FloatArray(count), FloatArray(count), FloatArray(count), 0f, 0f, scrollDirection == SCROLL_VERTICAL, ++layoutGeneration)
      return
    }

    val vertical = scrollDirection == SCROLL_VERTICAL
    val spacing = pageSpacing
    val availableWidth = max(1f, viewWidth - spacing * 2)
    val availableHeight = max(1f, viewHeight - spacing * 2)
    val fitPage = fitMode == FIT_PAGE
    val left = FloatArray(count)
    val top = FloatArray(count)
    val widths = FloatArray(count)
    val heights = FloatArray(count)
    var position = spacing
    var maxCross = 0f
    for (i in 0 until count) {
      val pw = pdfWidths[i]
      val ph = pdfHeights[i]
      val scale = if (fitPage) min(availableWidth / pw, availableHeight / ph) else availableWidth / pw
      val w = pw * scale
      val h = ph * scale
      widths[i] = w
      heights[i] = h
      if (vertical) {
        top[i] = position
        position += h + spacing
        maxCross = max(maxCross, w)
      } else {
        left[i] = position
        position += w + spacing
        maxCross = max(maxCross, h)
      }
    }
    val docWidth: Float
    val docHeight: Float
    if (count == 0) {
      docWidth = viewWidth
      docHeight = viewHeight
    } else if (vertical) {
      docWidth = max(viewWidth, maxCross + spacing * 2)
      docHeight = position
      for (i in 0 until count) left[i] = (docWidth - widths[i]) / 2
    } else {
      docWidth = position
      docHeight = max(viewHeight, maxCross + spacing * 2)
      for (i in 0 until count) top[i] = (docHeight - heights[i]) / 2
    }

    val next = Layout(count, pdfWidths, left, top, widths, heights, docWidth, docHeight, vertical, ++layoutGeneration)
    layout = next
    if (canAnchor && anchorPage < count) {
      setMainScroll(next, mainStart(next, anchorPage) * zoomScale + anchorFraction * mainExtent(next, anchorPage) * zoomScale)
    } else if (!preservePosition) {
      scrollPosX = Float.NEGATIVE_INFINITY
      scrollPosY = Float.NEGATIVE_INFINITY
    }
    clampScroll()
    tileScale = zoomScale
    updateCurrentPage()
    invalidate()
  }

  private fun mainStart(l: Layout, i: Int) = if (l.vertical) l.top[i] else l.left[i]
  private fun mainExtent(l: Layout, i: Int) = if (l.vertical) l.height[i] else l.width[i]
  private fun mainEnd(l: Layout, i: Int) = mainStart(l, i) + mainExtent(l, i)
  private fun mainScroll(l: Layout) = if (l.vertical) scrollPosY else scrollPosX
  private fun viewportMain(l: Layout) = if (l.vertical) height.toFloat() else width.toFloat()

  private fun setMainScroll(l: Layout, value: Float) {
    if (l.vertical) scrollPosY = value else scrollPosX = value
  }

  private fun minScrollX(l: Layout): Float {
    val content = l.docWidth * zoomScale
    return if (content <= width) -(width - content) / 2f else 0f
  }

  private fun maxScrollX(l: Layout): Float {
    val content = l.docWidth * zoomScale
    return if (content <= width) -(width - content) / 2f else content - width
  }

  private fun minScrollY(l: Layout): Float {
    val content = l.docHeight * zoomScale
    return if (content <= height) -(height - content) / 2f else 0f
  }

  private fun maxScrollY(l: Layout): Float {
    val content = l.docHeight * zoomScale
    return if (content <= height) -(height - content) / 2f else content - height
  }

  private fun clampMain(l: Layout, value: Float): Float {
    return if (l.vertical) value.coerceIn(minScrollY(l), maxScrollY(l)) else value.coerceIn(minScrollX(l), maxScrollX(l))
  }

  private fun clampScroll() {
    val l = layout
    scrollPosX = scrollPosX.coerceIn(minScrollX(l), maxScrollX(l))
    scrollPosY = scrollPosY.coerceIn(minScrollY(l), maxScrollY(l))
  }

  /** First page whose trailing edge is at or after [value]. */
  private fun firstPageEndingAfter(l: Layout, value: Float): Int {
    var low = 0
    var high = l.count
    while (low < high) {
      val mid = (low + high) ushr 1
      if (mainEnd(l, mid) < value) low = mid + 1 else high = mid
    }
    return low
  }

  /** Last page whose leading edge is at or before [value]. */
  private fun lastPageStartingBefore(l: Layout, value: Float): Int {
    var low = 0
    var high = l.count
    while (low < high) {
      val mid = (low + high) ushr 1
      if (mainStart(l, mid) <= value) low = mid + 1 else high = mid
    }
    return low - 1
  }

  private fun updateCurrentPage() {
    val l = layout
    if (l.count == 0) return
    val scroll = mainScroll(l)
    val start = scroll / zoomScale
    val end = (scroll + viewportMain(l)) / zoomScale
    val first = min(l.count - 1, firstPageEndingAfter(l, start))
    val last = max(first, min(l.count - 1, lastPageStartingBefore(l, end)))
    val maxScroll = if (l.vertical) maxScrollY(l) else maxScrollX(l)
    val minScroll = if (l.vertical) minScrollY(l) else minScrollX(l)
    var best = first
    if (maxScroll - minScroll > 1f && scroll >= maxScroll - 1f) {
      best = last
    } else {
      var bestVisible = -1f
      for (i in first..last) {
        val visible = min(end, mainEnd(l, i)) - max(start, mainStart(l, i))
        if (visible > bestVisible + 0.5f) {
          bestVisible = visible
          best = i
        }
      }
    }
    val page = best + 1
    if (page != currentPage) {
      currentPage = page
      updateIndicatorText()
      listener?.onPageChange(page)
    }
  }

  private fun snapTarget(l: Layout, index: Int, alignEnd: Boolean = false): Float {
    val spacing = pageSpacing * zoomScale
    val extent = mainExtent(l, index) * zoomScale
    val viewport = viewportMain(l)
    if (alignEnd) return mainEnd(l, index) * zoomScale + spacing - viewport
    if (extent <= viewport) return (mainStart(l, index) + mainExtent(l, index) / 2f) * zoomScale - viewport / 2f
    return mainStart(l, index) * zoomScale - spacing
  }

  /** Scrolls to a 1-based page. */
  @JvmOverloads
  fun goToPage(page: Int, animated: Boolean = true) {
    val l = layout
    if (page < 1 || page > l.count) return
    val index = page - 1
    val target = if (pagingEnabled || fitMode == FIT_PAGE) snapTarget(l, index) else (mainStart(l, index) - pageSpacing) * zoomScale
    scrollMainTo(l, clampMain(l, target), animated)
    if (!animated && page != currentPage) {
      currentPage = page
      updateIndicatorText()
      listener?.onPageChange(page)
    }
  }

  @JvmOverloads
  fun scrollToPage(pageIndex: Int, animated: Boolean = true) {
    goToPage(pageIndex, animated)
  }

  private fun scrollMainTo(l: Layout, target: Float, animated: Boolean) {
    scroller.forceFinished(true)
    val current = mainScroll(l)
    if (animated) {
      val dx = if (l.vertical) 0 else (target - current).toInt()
      val dy = if (l.vertical) (target - current).toInt() else 0
      scroller.startScroll(scrollPosX.toInt(), scrollPosY.toInt(), dx, dy, 300)
      scrollerActive = true
      postInvalidateOnAnimation()
    } else {
      setMainScroll(l, target)
      clampScroll()
      updateCurrentPage()
      invalidate()
    }
  }

  private fun snapToPage(velocity: Float) {
    val l = layout
    if (l.count == 0) return
    val viewport = viewportMain(l)
    val current = mainScroll(l)
    val index = min(l.count - 1, firstPageEndingAfter(l, (current + viewport / 2f) / zoomScale))
    val start = mainStart(l, index) * zoomScale
    val end = mainEnd(l, index) * zoomScale
    val spacing = pageSpacing * zoomScale
    val fast = abs(velocity) > minFlingVelocity
    val target = if (end - start > viewport + 1) {
      when {
        fast && velocity > 0 && current + viewport >= end + spacing - 1 && index < l.count - 1 -> snapTarget(l, index + 1)
        fast && velocity < 0 && current <= start - spacing + 1 && index > 0 ->
          snapTarget(l, index - 1, mainExtent(l, index - 1) * zoomScale > viewport)
        fast -> {
          fling(if (l.vertical) 0f else velocity, if (l.vertical) velocity else 0f)
          return
        }
        else -> current.coerceIn(start - spacing, end + spacing - viewport)
      }
    } else {
      val page = when {
        fast && velocity > 0 -> index + 1
        fast && velocity < 0 -> index - 1
        else -> index
      }.coerceIn(0, l.count - 1)
      snapTarget(l, page)
    }
    scrollMainTo(l, clampMain(l, target), true)
  }

  private fun fling(velocityX: Float, velocityY: Float) {
    val l = layout
    scroller.forceFinished(true)
    scroller.fling(
      scrollPosX.toInt(), scrollPosY.toInt(),
      velocityX.toInt(), velocityY.toInt(),
      floor(minScrollX(l)).toInt(), ceil(maxScrollX(l)).toInt(),
      floor(minScrollY(l)).toInt(), ceil(maxScrollY(l)).toInt()
    )
    scrollerActive = true
    postInvalidateOnAnimation()
  }

  override fun computeScroll() {
    if (scroller.computeScrollOffset()) {
      scrollPosX = scroller.currX.toFloat()
      scrollPosY = scroller.currY.toFloat()
      clampScroll()
      updateCurrentPage()
      postInvalidateOnAnimation()
    } else if (scrollerActive) {
      scrollerActive = false
      scrollEnded()
    }
  }

  private fun scrollEnded() {
    setFastScrolling(false)
    requestRender()
    invalidate()
  }

  @JvmOverloads
  fun zoomTo(scale: Float, focusX: Float = width / 2f, focusY: Float = height / 2f, animated: Boolean = true) {
    val target = scale.coerceIn(minZoom, maxZoom)
    zoomAnimator?.cancel()
    if (!animated || abs(target - zoomScale) < 0.0001f) {
      zoomAround(target, focusX, focusY)
      zoomSettled()
      return
    }
    val from = zoomScale
    zoomAnimator = ValueAnimator.ofFloat(0f, 1f).apply {
      duration = 250
      addUpdateListener {
        zoomAround(from + (target - from) * it.animatedFraction, focusX, focusY)
      }
      addListener(object : AnimatorListenerAdapter() {
        override fun onAnimationEnd(animation: Animator) {
          zoomAnimator = null
          zoomSettled()
        }
      })
      start()
    }
  }

  fun zoomTo(scale: Float, animated: Boolean) {
    zoomTo(scale, width / 2f, height / 2f, animated)
  }

  fun resetZoom() {
    zoomTo(1f)
  }

  private fun zoomAround(target: Float, focusX: Float, focusY: Float) {
    val z = target.coerceIn(minZoom, maxZoom)
    val contentX = (scrollPosX + focusX) / zoomScale
    val contentY = (scrollPosY + focusY) / zoomScale
    zoomScale = z
    scrollPosX = contentX * z - focusX
    scrollPosY = contentY * z - focusY
    clampScroll()
    updateCurrentPage()
    invalidate()
  }

  private fun zoomSettled() {
    tileScale = zoomScale
    notifyZoomIfChanged()
    requestRender()
    invalidate()
  }

  private fun notifyZoomIfChanged() {
    if (abs(zoomScale - reportedZoom) > 0.0001f) {
      reportedZoom = zoomScale
      listener?.onZoomChange(zoomScale)
    }
  }

  fun getCurrentScale(): Float = zoomScale

  fun getPdfScrollX(): Float = scrollPosX

  fun getPdfScrollY(): Float = scrollPosY

  fun drawPages() {
    invalidate()
  }

  override fun onScaleBegin(detector: ScaleGestureDetector): Boolean {
    isScaling = true
    scroller.forceFinished(true)
    scrollerActive = false
    zoomAnimator?.cancel()
    return true
  }

  override fun onScale(detector: ScaleGestureDetector): Boolean {
    zoomAround(zoomScale * detector.scaleFactor, detector.focusX, detector.focusY)
    return true
  }

  override fun onScaleEnd(detector: ScaleGestureDetector) {
    isScaling = false
    zoomSettled()
  }

  override fun onTouchEvent(event: MotionEvent): Boolean {
    if (handleThumbTouch(event)) return true
    val action = event.actionMasked
    if (action == MotionEvent.ACTION_DOWN) {
      flinging = false
      parent?.requestDisallowInterceptTouchEvent(true)
    }
    scaleDetector.onTouchEvent(event)
    if (!scaleDetector.isInProgress) {
      gestureDetector.onTouchEvent(event)
    }
    if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
      parent?.requestDisallowInterceptTouchEvent(false)
      if (!flinging && !isScaling && scroller.isFinished) {
        if (pagingEnabled) {
          snapToPage(0f)
        } else {
          scrollEnded()
        }
      }
    }
    return true
  }

  private fun thumbGeometry(l: Layout, out: RectF): Boolean {
    val viewport = viewportMain(l)
    val content = (if (l.vertical) l.docHeight else l.docWidth) * zoomScale
    if (l.count == 0 || content <= viewport + 1) return false
    val length = max(48f * density, viewport * viewport / content)
    val minScroll = if (l.vertical) minScrollY(l) else minScrollX(l)
    val range = max(1f, (if (l.vertical) maxScrollY(l) else maxScrollX(l)) - minScroll)
    val position = ((mainScroll(l) - minScroll) / range).coerceIn(0f, 1f) * (viewport - length)
    val thickness = 4f * density
    val inset = 3f * density
    if (l.vertical) {
      out.set(width - inset - thickness, position, width - inset, position + length)
    } else {
      out.set(position, height - inset - thickness, position + length, height - inset)
    }
    return true
  }

  private fun handleThumbTouch(event: MotionEvent): Boolean {
    val l = layout
    when (event.actionMasked) {
      MotionEvent.ACTION_DOWN -> {
        if (!indicatorVisible || !thumbGeometry(l, tileDest)) return false
        val slop = 24f * density
        val hit = if (l.vertical) {
          event.x >= width - slop * 1.5f && event.y >= tileDest.top - slop && event.y <= tileDest.bottom + slop
        } else {
          event.y >= height - slop * 1.5f && event.x >= tileDest.left - slop && event.x <= tileDest.right + slop
        }
        if (!hit) return false
        scroller.forceFinished(true)
        thumbDragging = true
        thumbDragOffset = if (l.vertical) event.y - tileDest.top else event.x - tileDest.left
        parent?.requestDisallowInterceptTouchEvent(true)
        showIndicator()
        return true
      }
      MotionEvent.ACTION_MOVE -> {
        if (!thumbDragging || !thumbGeometry(l, tileDest)) return thumbDragging
        val viewport = viewportMain(l)
        val length = if (l.vertical) tileDest.height() else tileDest.width()
        val position = (if (l.vertical) event.y else event.x) - thumbDragOffset
        val fraction = (position / max(1f, viewport - length)).coerceIn(0f, 1f)
        val minScroll = if (l.vertical) minScrollY(l) else minScrollX(l)
        val maxScroll = if (l.vertical) maxScrollY(l) else maxScrollX(l)
        setMainScroll(l, minScroll + fraction * (maxScroll - minScroll))
        clampScroll()
        updateCurrentPage()
        showIndicator()
        invalidate()
        return true
      }
      MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
        if (!thumbDragging) return false
        thumbDragging = false
        parent?.requestDisallowInterceptTouchEvent(false)
        scrollEnded()
        showIndicator()
        return true
      }
    }
    return false
  }

  private fun updateIndicatorText() {
    indicatorText = if (currentPage > 0) "$currentPage / ${layout.count}" else ""
    indicatorTextWidth = indicatorTextPaint.measureText(indicatorText)
  }

  private fun showIndicator() {
    if (!showsPageIndicator) return
    if (!indicatorVisible) {
      indicatorVisible = true
      invalidate()
    }
    removeCallbacks(hideIndicator)
    postDelayed(hideIndicator, 1500)
  }

  private fun setFastScrolling(value: Boolean) {
    if (value == fastScrolling) return
    fastScrolling = value
    snapFast = value
    if (!value) {
      removeCallbacks(idleCheck)
      requestRender()
    }
  }

  private fun trackSpeed(l: Layout) {
    val now = SystemClock.uptimeMillis()
    val main = mainScroll(l)
    val dt = now - lastDrawTime
    if (lastDrawTime > 0 && dt in 1..100) {
      val speed = abs(main - lastDrawMain) * 1000f / dt
      val viewport = max(1f, viewportMain(l))
      if (!fastScrolling && speed > viewport * 2.5f) {
        setFastScrolling(true)
      } else if (fastScrolling && speed < viewport) {
        setFastScrolling(false)
      }
    }
    if (fastScrolling && main != lastDrawMain) {
      removeCallbacks(idleCheck)
      postDelayed(idleCheck, 120)
    }
    lastDrawTime = now
    lastDrawMain = main
  }

  override fun onDraw(canvas: Canvas) {
    super.onDraw(canvas)
    val l = layout
    val frame = frameCounter.incrementAndGet()
    if (l.count == 0 || width == 0 || height == 0) {
      snapFirst = -1
      snapLast = -1
      return
    }
    trackSpeed(l)
    val z = zoomScale
    val startMain = mainScroll(l) / z
    val endMain = (mainScroll(l) + viewportMain(l)) / z
    val first = min(l.count - 1, firstPageEndingAfter(l, startMain))
    val last = max(first, min(l.count - 1, lastPageStartingBefore(l, endMain)))
    val pageGeneration = l.generation
    val previewGeneration = docGeneration
    val tilesActive = z > TILE_ZOOM && !tilesUnavailable
    val ts = tileScale
    val ratio = z / ts
    val shadow = 2f * density
    var missing = false
    var tilePages = 0
    val viewSave = canvas.save()
    canvas.clipRect(0f, 0f, width.toFloat(), height.toFloat())

    for (p in first..last) {
      dest.set(l.left[p] * z - scrollPosX, l.top[p] * z - scrollPosY, (l.left[p] + l.width[p]) * z - scrollPosX, (l.top[p] + l.height[p]) * z - scrollPosY)
      canvas.drawRect(dest.left - shadow / 2, dest.top, dest.right + shadow / 2, dest.bottom + shadow, shadowPaint)
      canvas.drawRect(dest, pagePaint)

      val page = pageCache.get(pageKey(pageGeneration, p), frame)
      if (page != null) {
        canvas.drawBitmap(page, null, dest, bitmapPaint)
      } else {
        missing = true
        val preview = previewCache.get(pageKey(previewGeneration, p), frame)
        if (preview != null) canvas.drawBitmap(preview, null, dest, bitmapPaint)
      }

      if (tilesActive) {
        val scaledWidth = l.width[p] * ts
        val scaledHeight = l.height[p] * ts
        val x0 = max(0f, -dest.left / ratio)
        val y0 = max(0f, -dest.top / ratio)
        val x1 = min(scaledWidth, (width - dest.left) / ratio)
        val y1 = min(scaledHeight, (height - dest.top) / ratio)
        if (x1 > x0 && y1 > y0) {
          val c0 = (x0 / TILE_SIZE).toInt()
          val c1 = ((x1 - 1) / TILE_SIZE).toInt()
          val r0 = (y0 / TILE_SIZE).toInt()
          val r1 = ((y1 - 1) / TILE_SIZE).toInt()
          if (tilePages < MAX_TILE_PAGES) {
            snapTilePages[tilePages] = p
            val o = tilePages * 4
            snapTileRanges[o] = c0
            snapTileRanges[o + 1] = c1
            snapTileRanges[o + 2] = r0
            snapTileRanges[o + 3] = r1
            tilePages++
          }
          val scaleKey = scaleKey(ts)
          val save = canvas.save()
          canvas.clipRect(dest)
          for (r in r0..r1) {
            for (c in c0..c1) {
              val tile = tileCache.get(tileKey(pageGeneration, scaleKey, p, c, r), frame)
              if (tile == null) {
                missing = true
                continue
              }
              val tx = dest.left + c * TILE_SIZE * ratio
              val ty = dest.top + r * TILE_SIZE * ratio
              tileDest.set(tx, ty, tx + tile.width * ratio, ty + tile.height * ratio)
              canvas.drawBitmap(tile, null, tileDest, bitmapPaint)
            }
          }
          canvas.restoreToCount(save)
        }
      }
    }

    canvas.restoreToCount(viewSave)

    snapTileScale = ts
    snapTilePageCount = tilePages
    snapTilesActive = tilesActive && !isScaling && zoomAnimator == null
    snapFirst = first
    snapLast = last

    drawOverlay(canvas, l)
    if (missing) requestRender()
  }

  private fun drawOverlay(canvas: Canvas, l: Layout) {
    if (!indicatorVisible || !showsPageIndicator) return
    if (thumbGeometry(l, tileDest)) {
      canvas.drawRoundRect(tileDest, tileDest.width() / 2, tileDest.width() / 2, thumbPaint)
    }
    if (indicatorText.isEmpty()) return
    val padH = 12f * density
    val padV = 8f * density
    val textHeight = indicatorTextPaint.descent() - indicatorTextPaint.ascent()
    val x = 12f * density
    val y = 12f * density
    indicatorRect.set(x, y, x + indicatorTextWidth + padH * 2, y + textHeight + padV * 2)
    canvas.drawRoundRect(indicatorRect, 12f * density, 12f * density, indicatorPaint)
    canvas.drawText(indicatorText, x + padH, y + padV - indicatorTextPaint.ascent(), indicatorTextPaint)
  }

  private fun requestRender() {
    renderRequested = true
    if (renderScheduled.compareAndSet(false, true)) {
      renderHandler.post(renderTask)
    }
  }

  private class Job {
    var type = 0
    var page = 0
    var key = 0L
    var column = 0
    var row = 0
  }

  private fun renderPass() {
    renderRequested = false
    val started = SystemClock.uptimeMillis()
    var more = false
    while (findJob()) {
      if (!runJob()) break
      postInvalidateOnAnimation()
      if (SystemClock.uptimeMillis() - started > 48) {
        more = true
        break
      }
    }
    if (frameworkTilesFile != null && frameworkTilesFile != tileFile) closeFrameworkTiles()
    if (more) {
      renderHandler.post(renderTask)
    } else {
      renderScheduled.set(false)
      if (renderRequested && renderScheduled.compareAndSet(false, true)) {
        renderHandler.post(renderTask)
      }
    }
  }

  private fun findJob(): Boolean {
    val l = layout
    val first = snapFirst
    val last = snapLast
    if (renderDocument == null || l.count == 0 || first < 0 || last >= l.count) return false
    val fast = snapFast
    val previewGeneration = docGeneration
    for (p in first..last) {
      if (!previewCache.contains(pageKey(previewGeneration, p))) return setJob(JOB_PREVIEW, p, pageKey(previewGeneration, p))
    }
    if (!fast) {
      for (p in first..last) {
        if (!pageCache.contains(pageKey(l.generation, p))) return setJob(JOB_PAGE, p, pageKey(l.generation, p))
      }
      if (snapTilesActive && !tilesUnavailable) {
        val scaleKey = scaleKey(snapTileScale)
        val pages = min(snapTilePageCount, MAX_TILE_PAGES)
        for (i in 0 until pages) {
          val p = snapTilePages[i]
          if (p >= l.count) continue
          val o = i * 4
          for (r in snapTileRanges[o + 2]..snapTileRanges[o + 3]) {
            for (c in snapTileRanges[o]..snapTileRanges[o + 1]) {
              val key = tileKey(l.generation, scaleKey, p, c, r)
              if (!tileCache.contains(key)) {
                setJob(JOB_TILE, p, key)
                job.column = c
                job.row = r
                return true
              }
            }
          }
        }
      }
    }
    val prefetchStart = max(0, first - 2)
    val prefetchEnd = min(l.count - 1, last + 2)
    for (p in prefetchStart..prefetchEnd) {
      if (!previewCache.contains(pageKey(previewGeneration, p))) return setJob(JOB_PREVIEW, p, pageKey(previewGeneration, p))
    }
    if (!fast) {
      if (first > 0 && !pageCache.contains(pageKey(l.generation, first - 1))) return setJob(JOB_PAGE, first - 1, pageKey(l.generation, first - 1))
      if (last < l.count - 1 && !pageCache.contains(pageKey(l.generation, last + 1))) return setJob(JOB_PAGE, last + 1, pageKey(l.generation, last + 1))
    }
    return false
  }

  private fun setJob(type: Int, page: Int, key: Long): Boolean {
    job.type = type
    job.page = page
    job.key = key
    return true
  }

  /** Returns false when the bitmap budget is exhausted. */
  private fun runJob(): Boolean {
    val l = layout
    val document = renderDocument ?: return false
    val p = job.page
    if (p >= l.count) return false
    val frame = frameCounter.get()
    when (job.type) {
      JOB_PREVIEW, JOB_PAGE -> {
        var w = l.width[p]
        var h = l.height[p]
        if (job.type == JOB_PREVIEW) {
          w *= PREVIEW_SCALE
          h *= PREVIEW_SCALE
        }
        val pixels = w * h
        if (pixels > MAX_PAGE_PIXELS) {
          val s = sqrt(MAX_PAGE_PIXELS / pixels)
          w *= s
          h *= s
        }
        val cache = if (job.type == JOB_PREVIEW) previewCache else pageCache
        val bitmap = cache.acquire(job.key, max(1, w.toInt()), max(1, h.toInt()), frame) ?: return false
        try {
          synchronized(nativeLock) { document.renderToBitmap(p, bitmap) }
        } catch (_: Exception) {
          bitmap.eraseColor(Color.WHITE)
        }
        cache.publish(job.key, frameCounter.get())
      }
      JOB_TILE -> {
        val ts = snapTileScale
        val scaledWidth = (l.width[p] * ts).toInt()
        val scaledHeight = (l.height[p] * ts).toInt()
        val originX = job.column * TILE_SIZE
        val originY = job.row * TILE_SIZE
        val w = min(TILE_SIZE, scaledWidth - originX)
        val h = min(TILE_SIZE, scaledHeight - originY)
        if (w <= 0 || h <= 0) {
          tileCache.acquire(job.key, 1, 1, frame)
          tileCache.publish(job.key, frame)
          return true
        }
        val bitmap = tileCache.acquire(job.key, w, h, frame) ?: return false
        val scale = l.width[p] * ts / l.pdfWidth[p]
        var rendered = try {
          synchronized(nativeLock) { document.renderTile(p, bitmap, scale, originX, originY) }
        } catch (_: Exception) {
          false
        }
        if (!rendered) {
          rendered = renderFrameworkTile(p, bitmap, l.width[p] * ts, originX, originY)
        }
        if (!rendered) {
          tileCache.abandon(job.key)
          tilesUnavailable = true
          return false
        }
        tileCache.publish(job.key, frameCounter.get())
      }
    }
    return true
  }

  private fun renderFrameworkTile(page: Int, bitmap: Bitmap, scaledWidth: Float, originX: Int, originY: Int): Boolean {
    val file = tileFile ?: return false
    if (frameworkTilesFile != file) {
      closeFrameworkTiles()
      frameworkTilesFile = file
      frameworkTiles = try {
        FrameworkTiles(file)
      } catch (_: Exception) {
        null
      }
    }
    val tiles = frameworkTiles ?: return false
    return try {
      tiles.render(page, bitmap, scaledWidth, originX, originY)
    } catch (_: Exception) {
      false
    }
  }

  private fun closeFrameworkTiles() {
    frameworkTiles?.close()
    frameworkTiles = null
    frameworkTilesFile = null
  }

  /** Releases bitmaps for a memory-pressure [level] from [ComponentCallbacks2]. */
  fun trimMemory(level: Int) {
    if (level < ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW) return
    val frame = frameCounter.get()
    previewCache.trim(frame)
    pageCache.trim(frame)
    tileCache.trim(frame)
  }

  override fun onAttachedToWindow() {
    super.onAttachedToWindow()
    context.applicationContext.registerComponentCallbacks(memoryCallbacks)
  }

  override fun onDetachedFromWindow() {
    super.onDetachedFromWindow()
    context.applicationContext.unregisterComponentCallbacks(memoryCallbacks)
    scroller.forceFinished(true)
    zoomAnimator?.cancel()
    removeCallbacks(idleCheck)
    removeCallbacks(hideIndicator)
  }

  /** Renders tiles with the platform renderer when the document is backed by a file. */
  private class FrameworkTiles(file: File) : Closeable {
    private val descriptor = ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    private val renderer = try {
      PdfRenderer(descriptor)
    } catch (e: Exception) {
      descriptor.close()
      throw e
    }
    private var page: PdfRenderer.Page? = null
    private val matrix = Matrix()

    fun render(index: Int, bitmap: Bitmap, scaledWidth: Float, originX: Int, originY: Int): Boolean {
      if (index >= renderer.pageCount) return false
      var current = page
      if (current == null || current.index != index) {
        current?.close()
        current = renderer.openPage(index)
        page = current
      }
      val scale = scaledWidth / current.width
      bitmap.eraseColor(Color.WHITE)
      matrix.setScale(scale, scale)
      matrix.postTranslate(-originX.toFloat(), -originY.toFloat())
      current.render(bitmap, null, matrix, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
      return true
    }

    override fun close() {
      page?.close()
      page = null
      renderer.close()
      descriptor.close()
    }
  }

  private class CancelledException : Exception()

  internal val handler: Handler
    get() = renderHandler

  companion object {
    const val FIT_WIDTH = 0
    const val FIT_PAGE = 1
    const val SCROLL_VERTICAL = 0
    const val SCROLL_HORIZONTAL = 1

    private const val MB = 1024L * 1024L
    private val nativeLock = Any()
    private const val TILE_SIZE = 512
    private const val TILE_ZOOM = 1.05f
    private const val PREVIEW_SCALE = 0.35f
    private const val MAX_PAGE_PIXELS = 4_194_304f
    private const val MAX_TILE_PAGES = 8
    private const val JOB_PREVIEW = 0
    private const val JOB_PAGE = 1
    private const val JOB_TILE = 2
    private const val TEMP_PREFIX = "nsc-pdf-"

    private val renderThread = HandlerThread("PdfViewRender").apply { start() }
    private val renderHandler = Handler(renderThread.looper)

    private val ioExecutor: ExecutorService = Executors.newCachedThreadPool { runnable ->
      Thread(runnable, "PdfViewIO").apply { isDaemon = true }
    }

    private val staleFilesCleaned = AtomicBoolean(false)

    private fun cleanStaleFiles(context: Context) {
      if (!staleFilesCleaned.compareAndSet(false, true)) return
      val dir = context.cacheDir
      ioExecutor.execute {
        val cutoff = System.currentTimeMillis() - 60 * 60 * 1000
        dir.listFiles()?.forEach { file ->
          if (file.name.startsWith(TEMP_PREFIX) && file.lastModified() < cutoff) file.delete()
        }
      }
    }

    private fun pageKey(generation: Int, page: Int): Long = (generation.toLong() shl 32) or page.toLong()

    private fun scaleKey(scale: Float): Int = (scale * 100f + 0.5f).toInt() and 0xFFF

    private fun tileKey(generation: Int, scaleKey: Int, page: Int, column: Int, row: Int): Long {
      return ((generation.toLong() and 0xFFF) shl 52) or
        (scaleKey.toLong() shl 40) or
        ((page.toLong() and 0xFFFFF) shl 20) or
        ((column.toLong() and 0x3FF) shl 10) or
        (row.toLong() and 0x3FF)
    }
  }
}
