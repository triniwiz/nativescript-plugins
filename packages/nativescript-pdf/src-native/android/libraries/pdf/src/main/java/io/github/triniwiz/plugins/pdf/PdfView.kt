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
import android.content.ClipData
import android.content.ClipboardManager
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.SystemClock
import android.util.AttributeSet
import android.view.ActionMode
import android.view.GestureDetector
import android.view.HapticFeedbackConstants
import android.view.Menu
import android.view.MenuItem
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import android.widget.OverScroller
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

    /** [json] describes the link under a tap on 0-based [page]; navigation is left to the listener. */
    fun onLinkTap(page: Int, json: String) {}

    /** [page] is -1 when the selection is cleared; [rects] holds x, y, width, height in points. */
    fun onSelectionChanged(page: Int, text: String?, rects: FloatArray?) {}
    fun onSearchProgress(pagesSearched: Int, pageCount: Int, matchCount: Int) {}
    fun onSearchFinished(matchCount: Int, cancelled: Boolean) {}

    /** -1 when cleared. */
    fun onSearchMatchChanged(index: Int) {}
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
  private var ownedDocument: PdfDocument? = null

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
      applyDocument(value, null, false, false)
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

  /** Taps on links are reported through [Listener.onLinkTap]. */
  var linksEnabled = true

  /** Long-press selects text. */
  var textSelectionEnabled = true
    set(value) {
      field = value
      if (!value) clearSelection()
    }

  /** Pinch zoom; [zoomTo] still works. */
  var zoomEnabled = true
    set(value) {
      field = value
      if (!value && isScaling) {
        isScaling = false
        zoomSettled()
      }
    }

  /** Double-tap zoom; when off, taps are handled without waiting for a second tap. */
  var doubleTapZoomEnabled = true
    set(value) {
      field = value
      gestureDetector.setOnDoubleTapListener(if (value) gestureListener else null)
    }

  /** Dragging, flinging and the scroll thumb; programmatic navigation still scrolls. */
  var scrollEnabled = true

  /** The Copy action; selection still works. */
  var copyEnabled = true
    set(value) {
      field = value
      if (!value) finishActionMode() else showActionMode()
    }

  var searchHighlightsEnabled = true
    set(value) {
      if (field != value) {
        field = value
        invalidate()
      }
    }

  /** Non-widget annotations in rendered pages. */
  var annotationsEnabled: Boolean
    get() = renderFlags and PdfDocument.RENDER_ANNOTATIONS != 0
    set(value) = setRenderFlag(PdfDocument.RENDER_ANNOTATIONS, value)

  /** Form field widgets in rendered pages. */
  var formsEnabled: Boolean
    get() = renderFlags and PdfDocument.RENDER_FORMS != 0
    set(value) = setRenderFlag(PdfDocument.RENDER_FORMS, value)

  @Volatile
  private var renderFlags = PdfDocument.RENDER_ANNOTATIONS or PdfDocument.RENDER_FORMS

  /** Re-renders everything: cached bitmaps are dropped on the render thread, after any job in flight. */
  private fun setRenderFlag(flag: Int, on: Boolean) {
    val flags = if (on) renderFlags or flag else renderFlags and flag.inv()
    if (flags == renderFlags) return
    renderFlags = flags
    renderHandler.post {
      previewCache.clear()
      pageCache.clear()
      tileCache.clear()
      postInvalidateOnAnimation()
    }
    requestRender()
  }

  var searchHighlightColor = 0x66FFD600
    set(value) {
      field = value
      searchPaint.color = value
      invalidate()
    }

  var searchCurrentColor = 0x8CFF7800.toInt()
    set(value) {
      field = value
      searchCurrentPaint.color = value
      invalidate()
    }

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
  private val job = Job()

  private val renderTask = Runnable { renderPass() }

  private val pagePaint = Paint().apply { color = Color.WHITE }
  private val shadowPaint = Paint().apply { color = 0x22000000 }
  private val bitmapPaint = Paint(Paint.FILTER_BITMAP_FLAG)
  private val dest = RectF()
  private val tileDest = RectF()

  private val searchPaint = Paint().apply { color = 0x66FFD600 }
  private val searchCurrentPaint = Paint().apply { color = 0x8CFF7800.toInt() }
  private val selectionPaint = Paint().apply { color = 0x4D2196F3 }
  private val handlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
    color = 0xFF2196F3.toInt()
    strokeWidth = 2f * resources.displayMetrics.density
  }
  private val handleRadius = 9f * resources.displayMetrics.density

  private var hitPage = -1
  private var hitX = 0f
  private var hitY = 0f

  private var searchGeneration = 0
  private var searchTask: PdfSearchTask? = null
  private var searchPageData: Array<FloatArray?> = arrayOfNulls(0)
  private var searchPageFirst = IntArray(0)
  private var matchPages = IntArray(64)
  private var matchOffsets = IntArray(64)
  private var matchCount = 0
  private var currentMatch = -1

  private var selPage = -1
  private var selStart = 0
  private var selCount = 0
  private var selRects = FloatArray(64)
  private var selRectCount = 0
  private var selText: String? = null
  private var selAnchorStart = 0
  private var selAnchorEnd = 0
  private var selDrag = DRAG_NONE
  private var actionMode: ActionMode? = null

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

  private val gestureListener = object : GestureDetector.SimpleOnGestureListener() {
    // GestureDetector calls onDoubleTap before onDown for the second tap's DOWN.
    private var doubleTapped = false

    override fun onDown(e: MotionEvent): Boolean {
      scroller.forceFinished(true)
      scrollerActive = false
      if (doubleTapped) doubleTapped = false else zoomAnimator?.cancel()
      return true
    }

    override fun onScroll(e1: MotionEvent?, e2: MotionEvent, distanceX: Float, distanceY: Float): Boolean {
      if (!isScaling && scrollEnabled) {
        if (actionMode != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) actionMode?.hide(ActionMode.DEFAULT_HIDE_DURATION.toLong())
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
      if (isScaling || !scrollEnabled) return true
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
      doubleTapped = true
      return true
    }

    override fun onSingleTapUp(e: MotionEvent): Boolean {
      if (!doubleTapZoomEnabled) handleTap(e)
      return true
    }

    override fun onSingleTapConfirmed(e: MotionEvent): Boolean {
      handleTap(e)
      return true
    }

    override fun onLongPress(e: MotionEvent) {
      if (textSelectionEnabled && !isScaling) selectWordAt(e.x, e.y)
    }
  }

  private val gestureDetector = GestureDetector(context, gestureListener)

  private fun handleTap(e: MotionEvent) {
    if (selPage >= 0) {
      clearSelection()
      return
    }
    if (linksEnabled) handleLinkTap(e.x, e.y)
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
        document?.close()
        if (ownsFile) file?.delete()
        return@post
      }
      if (document != null) {
        applyDocument(document, file, ownsFile, true)
        listener?.onLoad(document)
      } else {
        if (ownsFile) file?.delete()
        listener?.onError(error ?: Exception("Failed to load PDF"))
      }
    }
  }

  private fun newTempFile(): File = File.createTempFile(TEMP_PREFIX, ".pdf", context.cacheDir)

  private fun loadFromTempFile(generation: Int, password: String?, write: (File) -> Unit, fallback: () -> PdfDocument) {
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
        val document = if (file != null) Pdf.instance.open(file.absolutePath, password) else fallback()
        deliver(generation, document, file, file != null, null)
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
      Pdf.instance.openBytes(bytes, password)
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
      Pdf.instance.openBuffer(source, password)
    })
  }

  @JvmOverloads
  fun loadFromPath(path: String, password: String? = null) {
    val generation = beginLoad()
    val clean = Pdf.cleanPath(path)
    ioExecutor.execute {
      try {
        val document = Pdf.instance.open(clean, password)
        deliver(generation, document, File(clean), false, null)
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
        val document = Pdf.instance.open(file.absolutePath, password)
        deliver(generation, document, file, true, null)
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
    applyDocument(null, null, false, false)
    previewCache.clear()
    pageCache.clear()
    tileCache.clear()
  }

  /** Documents the view loaded itself ([ownsDocument]) are closed when replaced. */
  private fun applyDocument(value: PdfDocument?, file: File?, ownsFile: Boolean, ownsDocument: Boolean) {
    if (ownedDocument != null && ownedDocument !== value) {
      ownedDocument?.close()
    }
    ownedDocument = if (ownsDocument) value else null
    if (ownsBackingFile) {
      backingFile?.delete()
    }
    backingFile = file
    ownsBackingFile = ownsFile
    resetSearch()
    clearSelection()
    currentDocument = value
    renderDocument = value
    docGeneration++

    var count = 0
    if (value != null) {
      count = value.pageCount
      val info = if (count > 0) ByteBuffer.allocateDirect(count * 12).order(ByteOrder.nativeOrder()).also { value.pagesInfo(it) } else null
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
    val mode = actionMode
    if (mode != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
      mode.invalidateContentRect()
      mode.hide(0)
    }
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
    if (handleSelectionTouch(event)) return true
    val action = event.actionMasked
    if (action == MotionEvent.ACTION_DOWN) {
      flinging = false
      parent?.requestDisallowInterceptTouchEvent(true)
    }
    if (zoomEnabled) scaleDetector.onTouchEvent(event)
    if (!isScaling) {
      gestureDetector.onTouchEvent(event)
    }
    if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
      parent?.requestDisallowInterceptTouchEvent(false)
      if (!flinging && !isScaling && scroller.isFinished) {
        if (pagingEnabled && scrollEnabled) {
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
        if (!scrollEnabled || !indicatorVisible || !thumbGeometry(l, tileDest)) return false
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
    val tilesActive = z > TILE_ZOOM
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

      if (searchHighlightsEnabled) {
        val searchData = if (p < searchPageData.size) searchPageData[p] else null
        if (searchData != null) drawSearchMatches(canvas, l, p, searchData)
      }
      if (p == selPage) drawSelection(canvas, l, p)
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
      if (snapTilesActive) {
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
        val bitmapWidth = max(1, w.toInt())
        val bitmap = cache.acquire(job.key, bitmapWidth, max(1, h.toInt()), frame) ?: return false
        if (!document.renderTile(p, bitmap, bitmapWidth / l.pdfWidth[p], 0, 0, renderFlags)) {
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
        if (!document.renderTile(p, bitmap, scale, originX, originY, renderFlags)) {
          bitmap.eraseColor(Color.WHITE)
        }
        tileCache.publish(job.key, frameCounter.get())
      }
    }
    return true
  }

  /** Maps a view point to [hitPage] and page points [hitX], [hitY]; false outside pages. */
  private fun hitTest(x: Float, y: Float): Boolean {
    val l = layout
    if (l.count == 0) return false
    val z = zoomScale
    val cx = (x + scrollPosX) / z
    val cy = (y + scrollPosY) / z
    val p = min(l.count - 1, firstPageEndingAfter(l, if (l.vertical) cy else cx))
    if (cx < l.left[p] || cx > l.left[p] + l.width[p] || cy < l.top[p] || cy > l.top[p] + l.height[p]) return false
    pagePoint(l, p, x, y)
    return true
  }

  private fun pagePoint(l: Layout, p: Int, x: Float, y: Float) {
    val z = zoomScale
    val s = l.width[p] / l.pdfWidth[p]
    hitPage = p
    hitX = ((x + scrollPosX) / z - l.left[p]) / s
    hitY = ((y + scrollPosY) / z - l.top[p]) / s
  }

  private fun handleLinkTap(x: Float, y: Float) {
    val document = currentDocument ?: return
    if (!hitTest(x, y)) return
    val json = document.linkAt(hitPage, hitX, hitY) ?: return
    listener?.onLinkTap(hitPage, json)
  }

  private fun selectWordAt(x: Float, y: Float) {
    val document = currentDocument ?: return
    if (!hitTest(x, y)) return
    val page = hitPage
    val index = document.charIndexAt(page, hitX, hitY, SELECT_TOLERANCE)
    if (index < 0) return
    val word = document.wordAt(page, index)
    val start = if (word >= 0) (word ushr 32).toInt() else index
    val count = if (word >= 0) (word and 0xFFFFFFFFL).toInt() else 1
    finishActionMode()
    setSelection(page, start, max(1, count))
    selAnchorStart = selStart
    selAnchorEnd = selStart + selCount
    selDrag = DRAG_EXTEND
    performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
    parent?.requestDisallowInterceptTouchEvent(true)
  }

  private fun setSelection(page: Int, start: Int, count: Int) {
    val document = currentDocument ?: return
    if (page == selPage && start == selStart && count == selCount) return
    var total = document.textRects(page, start, count, selRects)
    if (total * 4 > selRects.size) {
      selRects = FloatArray(total * 4 + 64)
      total = document.textRects(page, start, count, selRects)
    }
    selPage = page
    selStart = start
    selCount = count
    selRectCount = min(total, selRects.size / 4)
    selText = null
    invalidate()
  }

  /** Text of the current selection, empty without one. */
  val selectedText: String
    get() {
      if (selPage < 0) return ""
      val text = selText ?: currentDocument?.textRange(selPage, selStart, selCount) ?: ""
      selText = text
      return text
    }

  fun clearSelection() {
    selDrag = DRAG_NONE
    finishActionMode()
    if (selPage < 0) return
    selPage = -1
    selCount = 0
    selRectCount = 0
    selText = null
    invalidate()
    listener?.onSelectionChanged(-1, null, null)
  }

  private fun selectionSettled() {
    if (selPage < 0) return
    listener?.onSelectionChanged(selPage, selectedText, selRects.copyOf(selRectCount * 4))
    showActionMode()
  }

  private fun handlePoint(start: Boolean, out: RectF): Boolean {
    if (selPage < 0 || selRectCount == 0) return false
    val l = layout
    val p = selPage
    if (p >= l.count) return false
    val z = zoomScale
    val s = l.width[p] / l.pdfWidth[p] * z
    val ox = l.left[p] * z - scrollPosX
    val oy = l.top[p] * z - scrollPosY
    val o = if (start) 0 else (selRectCount - 1) * 4
    val x = ox + (if (start) selRects[o] else selRects[o] + selRects[o + 2]) * s
    out.set(x, oy + selRects[o + 1] * s, x, oy + (selRects[o + 1] + selRects[o + 3]) * s)
    return true
  }

  private fun handleSelectionTouch(event: MotionEvent): Boolean {
    when (event.actionMasked) {
      MotionEvent.ACTION_DOWN -> {
        if (selPage < 0 || !textSelectionEnabled) return false
        val slop = handleRadius * 2.5f
        val handle = when {
          handlePoint(true, tileDest) && near(event, tileDest.left, tileDest.bottom + handleRadius, slop) -> DRAG_START
          handlePoint(false, tileDest) && near(event, tileDest.right, tileDest.bottom + handleRadius, slop) -> DRAG_END
          else -> DRAG_NONE
        }
        if (handle == DRAG_NONE) return false
        selDrag = handle
        selAnchorStart = selStart
        selAnchorEnd = selStart + selCount
        scroller.forceFinished(true)
        finishActionMode()
        parent?.requestDisallowInterceptTouchEvent(true)
        return true
      }
      MotionEvent.ACTION_MOVE -> {
        if (selDrag == DRAG_NONE) return false
        val lift = if (selDrag == DRAG_EXTEND) 0f else handleRadius * 2f
        extendSelection(event.x, event.y - lift)
        return true
      }
      MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
        if (selDrag == DRAG_NONE) return false
        selDrag = DRAG_NONE
        val cancel = MotionEvent.obtain(event)
        cancel.action = MotionEvent.ACTION_CANCEL
        gestureDetector.onTouchEvent(cancel)
        cancel.recycle()
        parent?.requestDisallowInterceptTouchEvent(false)
        selectionSettled()
        return true
      }
    }
    return selDrag != DRAG_NONE
  }

  private fun near(event: MotionEvent, x: Float, y: Float, slop: Float): Boolean {
    val dx = event.x - x
    val dy = event.y - y
    return dx * dx + dy * dy <= slop * slop
  }

  private fun extendSelection(x: Float, y: Float) {
    val document = currentDocument ?: return
    val l = layout
    if (selPage < 0 || selPage >= l.count) return
    pagePoint(l, selPage, x, y)
    val index = document.charIndexAt(selPage, hitX, hitY, DRAG_TOLERANCE)
    if (index < 0) return
    val start: Int
    val end: Int
    when (selDrag) {
      DRAG_START -> {
        start = min(index, selAnchorEnd - 1)
        end = selAnchorEnd
      }
      DRAG_END -> {
        start = selAnchorStart
        end = max(index + 1, selAnchorStart + 1)
      }
      else -> {
        start = min(index, selAnchorStart)
        end = max(index + 1, selAnchorEnd)
      }
    }
    setSelection(selPage, start, end - start)
  }

  private fun drawSelection(canvas: Canvas, l: Layout, p: Int) {
    if (selRectCount == 0) return
    val z = zoomScale
    val s = l.width[p] / l.pdfWidth[p] * z
    val ox = l.left[p] * z - scrollPosX
    val oy = l.top[p] * z - scrollPosY
    for (i in 0 until selRectCount) {
      val o = i * 4
      val x = ox + selRects[o] * s
      val y = oy + selRects[o + 1] * s
      canvas.drawRect(x, y, x + selRects[o + 2] * s, y + selRects[o + 3] * s, selectionPaint)
    }
    if (handlePoint(true, tileDest)) drawHandle(canvas, tileDest.left, tileDest.top, tileDest.bottom)
    if (handlePoint(false, tileDest)) drawHandle(canvas, tileDest.right, tileDest.top, tileDest.bottom)
  }

  private fun drawHandle(canvas: Canvas, x: Float, top: Float, bottom: Float) {
    canvas.drawLine(x, top, x, bottom, handlePaint)
    canvas.drawCircle(x, bottom + handleRadius, handleRadius, handlePaint)
  }

  private fun finishActionMode() {
    actionMode?.finish()
    actionMode = null
  }

  private fun copySelection() {
    if (!copyEnabled) return
    val text = selectedText
    if (text.isEmpty()) return
    val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
    clipboard.setPrimaryClip(ClipData.newPlainText("PDF", text))
  }

  private fun selectionBounds(out: Rect) {
    val l = layout
    val p = selPage
    if (p < 0 || p >= l.count || selRectCount == 0) {
      out.set(0, 0, width, height)
      return
    }
    val z = zoomScale
    val s = l.width[p] / l.pdfWidth[p] * z
    val ox = l.left[p] * z - scrollPosX
    val oy = l.top[p] * z - scrollPosY
    var left = Float.MAX_VALUE
    var top = Float.MAX_VALUE
    var right = -Float.MAX_VALUE
    var bottom = -Float.MAX_VALUE
    for (i in 0 until selRectCount) {
      val o = i * 4
      left = min(left, selRects[o])
      top = min(top, selRects[o + 1])
      right = max(right, selRects[o] + selRects[o + 2])
      bottom = max(bottom, selRects[o + 1] + selRects[o + 3])
    }
    out.set((ox + left * s).toInt(), (oy + top * s - handleRadius).toInt(), (ox + right * s).toInt(), (oy + bottom * s + handleRadius * 2).toInt())
  }

  private inner class SelectionActions : ActionMode.Callback {
    override fun onCreateActionMode(mode: ActionMode, menu: Menu): Boolean {
      menu.add(Menu.NONE, MENU_COPY, 0, android.R.string.copy).setShowAsAction(MenuItem.SHOW_AS_ACTION_ALWAYS)
      return true
    }

    override fun onPrepareActionMode(mode: ActionMode, menu: Menu): Boolean = false

    override fun onActionItemClicked(mode: ActionMode, item: MenuItem): Boolean {
      if (item.itemId != MENU_COPY) return false
      copySelection()
      clearSelection()
      return true
    }

    override fun onDestroyActionMode(mode: ActionMode) {
      if (actionMode === mode) actionMode = null
    }
  }

  private inner class FloatingSelectionActions : ActionMode.Callback2() {
    private val actions = SelectionActions()
    override fun onCreateActionMode(mode: ActionMode, menu: Menu) = actions.onCreateActionMode(mode, menu)
    override fun onPrepareActionMode(mode: ActionMode, menu: Menu) = actions.onPrepareActionMode(mode, menu)
    override fun onActionItemClicked(mode: ActionMode, item: MenuItem) = actions.onActionItemClicked(mode, item)
    override fun onDestroyActionMode(mode: ActionMode) = actions.onDestroyActionMode(mode)
    override fun onGetContentRect(mode: ActionMode, view: View, outRect: Rect) {
      selectionBounds(outRect)
    }
  }

  private fun showActionMode() {
    if (selPage < 0 || !copyEnabled) return
    val mode = actionMode
    if (mode != null) {
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) mode.invalidateContentRect()
      return
    }
    actionMode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
      startActionMode(FloatingSelectionActions(), ActionMode.TYPE_FLOATING)
    } else {
      startActionMode(SelectionActions())
    }
  }

  private fun drawSearchMatches(canvas: Canvas, l: Layout, p: Int, data: FloatArray) {
    val z = zoomScale
    val s = l.width[p] / l.pdfWidth[p] * z
    val ox = l.left[p] * z - scrollPosX
    val oy = l.top[p] * z - scrollPosY
    var match = searchPageFirst[p]
    var offset = 0
    while (offset + 3 <= data.size) {
      val rects = data[offset + 2].toInt()
      val paint = if (match == currentMatch) searchCurrentPaint else searchPaint
      var o = offset + 3
      for (r in 0 until rects) {
        val x = ox + data[o] * s
        val y = oy + data[o + 1] * s
        canvas.drawRect(x, y, x + data[o + 2] * s, y + data[o + 3] * s, paint)
        o += 4
      }
      offset = o
      match++
    }
  }

  private class PendingSearch {
    var pages = IntArray(32)
    val data = ArrayList<FloatArray>()
    var pagesSearched = 0
    var pageCount = 0

    @Synchronized
    fun add(page: Int, matches: FloatArray?, searched: Int, total: Int) {
      pagesSearched = searched
      pageCount = total
      if (matches == null) return
      if (data.size == pages.size) pages = pages.copyOf(pages.size * 2)
      pages[data.size] = page
      data.add(matches)
    }
  }

  /** Searches on a background thread, highlighting matches as pages are searched. [startPage] is 0-based. */
  fun search(query: String, matchCase: Boolean, wholeWord: Boolean, startPage: Int) {
    clearSearch()
    val document = currentDocument ?: return
    val count = layout.count
    if (query.isEmpty() || count == 0) {
      listener?.onSearchFinished(0, false)
      return
    }
    val generation = searchGeneration
    searchPageData = arrayOfNulls(count)
    searchPageFirst = IntArray(count)
    val task = PdfSearchTask()
    searchTask = task
    val pending = PendingSearch()
    val flush = Runnable { applyPendingSearch(generation, pending) }
    Pdf.backgroundExecutor.execute {
      var lastFlush = SystemClock.uptimeMillis()
      val completed = document.runSearch(query, matchCase, wholeWord, startPage.coerceIn(0, count - 1), task) { page, data, searched, total ->
        pending.add(page, data, searched, total)
        val now = SystemClock.uptimeMillis()
        if (now - lastFlush >= SEARCH_FLUSH_MS) {
          lastFlush = now
          mainHandler.post(flush)
        }
      }
      mainHandler.post {
        if (generation != searchGeneration) return@post
        applyPendingSearch(generation, pending)
        searchTask = null
        listener?.onSearchFinished(matchCount, !completed || task.isCancelled)
      }
    }
  }

  private fun applyPendingSearch(generation: Int, pending: PendingSearch) {
    if (generation != searchGeneration) return
    var visibleChange = false
    synchronized(pending) {
      val first = snapFirst
      val last = snapLast
      for (i in 0 until pending.data.size) {
        val page = pending.pages[i]
        val data = pending.data[i]
        if (page >= searchPageData.size) continue
        searchPageData[page] = data
        searchPageFirst[page] = matchCount
        var offset = 0
        while (offset + 3 <= data.size) {
          if (matchCount == matchPages.size) {
            matchPages = matchPages.copyOf(matchCount * 2)
            matchOffsets = matchOffsets.copyOf(matchCount * 2)
          }
          matchPages[matchCount] = page
          matchOffsets[matchCount] = offset
          matchCount++
          offset += 3 + data[offset + 2].toInt() * 4
        }
        if (page in first..last) visibleChange = true
      }
      pending.data.clear()
    }
    if (currentMatch < 0 && matchCount > 0) {
      setCurrentMatch(0, true)
    } else if (visibleChange) {
      invalidate()
    }
    listener?.onSearchProgress(pending.pagesSearched, pending.pageCount, matchCount)
  }

  fun cancelSearch() {
    searchTask?.cancel()
  }

  fun clearSearch() {
    val running = searchTask
    searchTask = null
    searchGeneration++
    running?.cancel()
    val hadMatch = currentMatch >= 0
    resetSearch()
    invalidate()
    if (running != null) listener?.onSearchFinished(0, true)
    if (hadMatch) listener?.onSearchMatchChanged(-1)
  }

  private fun resetSearch() {
    searchTask?.cancel()
    searchTask = null
    searchGeneration++
    searchPageData = arrayOfNulls(0)
    searchPageFirst = IntArray(0)
    matchCount = 0
    currentMatch = -1
  }

  val searchMatchCount: Int
    get() = matchCount

  /** 0-based, -1 without a current match. */
  val searchMatchIndex: Int
    get() = currentMatch

  @JvmOverloads
  fun nextMatch(animated: Boolean = true) {
    if (matchCount > 0) setCurrentMatch((currentMatch + 1) % matchCount, animated)
  }

  @JvmOverloads
  fun previousMatch(animated: Boolean = true) {
    if (matchCount > 0) setCurrentMatch(if (currentMatch <= 0) matchCount - 1 else currentMatch - 1, animated)
  }

  private fun setCurrentMatch(index: Int, animated: Boolean) {
    currentMatch = index
    scrollToMatch(index, animated)
    invalidate()
    listener?.onSearchMatchChanged(index)
  }

  /** `[page, start, count, rectCount, (x, y, width, height)...]`, or null. */
  fun searchMatch(index: Int): FloatArray? {
    if (index < 0 || index >= matchCount) return null
    val data = searchPageData[matchPages[index]] ?: return null
    val offset = matchOffsets[index]
    val length = 3 + data[offset + 2].toInt() * 4
    val out = FloatArray(1 + length)
    out[0] = matchPages[index].toFloat()
    System.arraycopy(data, offset, out, 1, length)
    return out
  }

  /** Every match as `[page, 0, matchCount, matches...]` records in search order, native order floats. */
  fun searchMatchesData(): ByteBuffer {
    var size = 0
    var i = 0
    while (i < matchCount) {
      val page = matchPages[i]
      size += 3 + searchPageData[page]!!.size
      while (i < matchCount && matchPages[i] == page) i++
    }
    val buffer = ByteBuffer.allocateDirect(size * 4).order(ByteOrder.nativeOrder())
    val floats = buffer.asFloatBuffer()
    i = 0
    while (i < matchCount) {
      val page = matchPages[i]
      val first = i
      while (i < matchCount && matchPages[i] == page) i++
      floats.put(page.toFloat()).put(0f).put((i - first).toFloat()).put(searchPageData[page]!!)
    }
    return buffer
  }

  private fun scrollToMatch(index: Int, animated: Boolean) {
    val l = layout
    val p = matchPages[index]
    val data = searchPageData[p] ?: return
    if (p >= l.count) return
    val offset = matchOffsets[index]
    val rects = data[offset + 2].toInt()
    if (rects == 0) return
    var left = Float.MAX_VALUE
    var top = Float.MAX_VALUE
    var right = -Float.MAX_VALUE
    var bottom = -Float.MAX_VALUE
    var o = offset + 3
    for (r in 0 until rects) {
      left = min(left, data[o])
      top = min(top, data[o + 1])
      right = max(right, data[o] + data[o + 2])
      bottom = max(bottom, data[o + 1] + data[o + 3])
      o += 4
    }
    val z = zoomScale
    val s = l.width[p] / l.pdfWidth[p]
    val x0 = (l.left[p] + left * s) * z - scrollPosX
    val y0 = (l.top[p] + top * s) * z - scrollPosY
    val x1 = (l.left[p] + right * s) * z - scrollPosX
    val y1 = (l.top[p] + bottom * s) * z - scrollPosY
    val margin = 24f * density
    if (x0 >= margin && y0 >= margin && x1 <= width - margin && y1 <= height - margin) return
    val targetX = if (x0 >= 0 && x1 <= width) scrollPosX else scrollPosX + (x0 + x1) / 2f - width / 2f
    val targetY = if (y0 >= margin && y1 <= height - margin) scrollPosY else scrollPosY + (y0 + y1) / 2f - height / 2f
    scrollContentTo(targetX, targetY, animated)
  }

  /**
   * Scrolls so the point ([x], [y]) in points of 0-based page [pageIndex] is at the top-left of
   * the viewport; NaN keeps the page edge on the main axis and the current offset on the other.
   */
  @JvmOverloads
  fun goTo(pageIndex: Int, x: Float, y: Float, animated: Boolean = true) {
    val l = layout
    if (pageIndex < 0 || pageIndex >= l.count) return
    if (x.isNaN() && y.isNaN()) {
      goToPage(pageIndex + 1, animated)
      return
    }
    val z = zoomScale
    val s = l.width[pageIndex] / l.pdfWidth[pageIndex]
    val spacing = pageSpacing * z
    val targetX = when {
      !x.isNaN() -> (l.left[pageIndex] + x * s) * z
      l.vertical -> scrollPosX
      else -> l.left[pageIndex] * z - spacing
    }
    val targetY = when {
      !y.isNaN() -> (l.top[pageIndex] + y * s) * z
      !l.vertical -> scrollPosY
      else -> l.top[pageIndex] * z - spacing
    }
    scrollContentTo(targetX, targetY, animated)
  }

  private fun scrollContentTo(x: Float, y: Float, animated: Boolean) {
    val l = layout
    val tx = x.coerceIn(minScrollX(l), maxScrollX(l))
    val ty = y.coerceIn(minScrollY(l), maxScrollY(l))
    scroller.forceFinished(true)
    zoomAnimator?.cancel()
    if (animated) {
      scroller.startScroll(scrollPosX.toInt(), scrollPosY.toInt(), (tx - scrollPosX).toInt(), (ty - scrollPosY).toInt(), 300)
      scrollerActive = true
      postInvalidateOnAnimation()
    } else {
      scrollPosX = tx
      scrollPosY = ty
      updateCurrentPage()
      scrollEnded()
    }
  }

  /** Renders 0-based [pageIndex] to fit [maxWidth] x [maxHeight] pixels, off the main thread. */
  fun renderThumbnail(pageIndex: Int, maxWidth: Int, maxHeight: Int, callback: PdfBitmapCallback) {
    val document = currentDocument
    if (document == null || pageIndex < 0 || pageIndex >= pdfWidths.size || maxWidth <= 0 || maxHeight <= 0) {
      callback.onComplete(null, Exception("Invalid page"))
      return
    }
    val pw = pdfWidths[pageIndex]
    val ph = pdfHeights[pageIndex]
    val scale = min(maxWidth / pw, maxHeight / ph)
    val w = max(1, (pw * scale).toInt())
    val h = max(1, (ph * scale).toInt())
    val flags = renderFlags
    document.renderPageBitmapAsync(pageIndex, w, h, flags and PdfDocument.RENDER_ANNOTATIONS != 0, flags and PdfDocument.RENDER_FORMS != 0, true, Color.WHITE, callback)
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
    actionMode?.finish()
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
    private const val TILE_SIZE = 512
    private const val TILE_ZOOM = 1.05f
    private const val PREVIEW_SCALE = 0.35f
    private const val MAX_PAGE_PIXELS = 4_194_304f
    private const val MAX_TILE_PAGES = 8
    private const val JOB_PREVIEW = 0
    private const val JOB_PAGE = 1
    private const val JOB_TILE = 2
    private const val TEMP_PREFIX = "nsc-pdf-"
    private const val SEARCH_FLUSH_MS = 100L
    private const val DRAG_NONE = 0
    private const val DRAG_START = 1
    private const val DRAG_END = 2
    private const val DRAG_EXTEND = 3
    private const val MENU_COPY = 1
    private const val SELECT_TOLERANCE = 8f
    private const val DRAG_TOLERANCE = 24f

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
