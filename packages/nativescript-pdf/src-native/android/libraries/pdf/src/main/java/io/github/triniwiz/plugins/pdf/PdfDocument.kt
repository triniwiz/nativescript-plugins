package io.github.triniwiz.plugins.pdf

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Rect
import android.os.Build
import android.os.SystemClock
import android.util.Base64
import android.util.Base64InputStream
import io.github.triniwiz.plugins.pdf.table.ColumnDef
import io.github.triniwiz.plugins.pdf.table.ColumnKey
import io.github.triniwiz.plugins.pdf.table.PdfTable
import io.github.triniwiz.plugins.pdf.table.StyleDef
import io.github.triniwiz.plugins.pdf.table.TableCellOrString
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.Reader
import java.io.StringReader
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.charset.StandardCharsets
import java.util.Locale
import org.json.JSONObject
import java.util.concurrent.Executors
import java.util.concurrent.locks.ReentrantReadWriteLock


class PdfDocument internal constructor(document: Long?, config: PdfDocumentConfig? = null) {
  private val executor = Executors.newSingleThreadExecutor { runnable ->
    Thread(runnable, "PdfDocument").apply { isDaemon = true }
  }
  @PublishedApi
  internal val handleLock = ReentrantReadWriteLock()
  private var vfs: MutableMap<String, String> = mutableMapOf()
  var config = config ?: PdfDocumentConfig()
    private set

  @JvmOverloads
  constructor(config: PdfDocumentConfig? = null) : this(null, config)

  @Volatile
  internal var nativeDocument = 0L

  /** File the document was opened from; searches of the unmodified document open a second instance from it. */
  var sourcePath: String? = null
    internal set
  internal var sourcePassword: String? = null
  private var activeSearches = 0
  private var closed = false

  class ReaderInputStream(private val reader: Reader) : InputStream() {
    private val charBuffer = CharArray(4096) // temporary char buffer
    private var byteBuffer = ByteArray(0) // holds converted bytes
    private var bytePos = 0

    @Throws(IOException::class)
    override fun read(): Int {
      if (bytePos >= byteBuffer.size) {
        val charsRead: Int = reader.read(charBuffer)
        if (charsRead == -1) return -1


        byteBuffer = String(charBuffer, 0, charsRead).toByteArray(StandardCharsets.UTF_8)
        bytePos = 0
      }
      return byteBuffer[bytePos++].toInt() and 0xFF
    }

    @Throws(IOException::class)
    override fun read(b: ByteArray, off: Int, len: Int): Int {
      var i: Int
      i = 0
      while (i < len) {
        val next = read()
        if (next == -1) return if (i == 0) -1 else i
        b[off + i] = next.toByte()
        i++
      }
      return i
    }
  }

  init {
    nativeDocument = document ?: nativeInit(
      Pdf.PDFInstance,
      this.config.size.type,
      this.config.size.width,
      this.config.size.height,
      this.config.orientation.value,
      this.config.units.value,
      this.config.deviceScale
    )
  }

  @Throws(Throwable::class)
  protected fun finalize() {
    releaseHandle()
  }

  /** Runs [block] with the native handle, or returns [fallback] once the document is closed. */
  internal inline fun <T> withHandle(fallback: T, block: (Long) -> T): T {
    val lock = handleLock.readLock()
    lock.lock()
    try {
      val handle = nativeDocument
      return if (handle == 0L) fallback else block(handle)
    } finally {
      lock.unlock()
    }
  }

  private fun releaseHandle() {
    val lock = handleLock.writeLock()
    lock.lock()
    try {
      val handle = nativeDocument
      nativeDocument = 0
      if (handle != 0L) nativeRelease(handle)
    } finally {
      lock.unlock()
    }
  }

  /** Frees the native document; pending searches finish first. */
  fun close() {
    synchronized(this) {
      if (closed) return
      closed = true
      if (activeSearches > 0) return
    }
    releaseHandle()
  }

  val isClosed: Boolean
    get() = nativeDocument == 0L

  val width: Float
    get() {
      return nativeGetWidth(nativeDocument)
    }

  val height: Float
    get() {
      return nativeGetHeight(nativeDocument)
    }

  fun count(): Int {
    return nativeCount(nativeDocument)
  }

  internal fun pagesInfo(buffer: ByteBuffer) {
    nativePageInfo(nativeDocument, buffer)
  }

  var fontSize: Float
    get() {
      return nativeGetFontSize(nativeDocument)
    }
    set(value) {
      nativeSetFontSize(nativeDocument, value)
    }

  fun addFileToVFS(fileName: String, fileContent: String) {
    vfs[fileName] = fileContent
  }

  fun existsFileInVFS(fileName: String): Boolean {
    return vfs.contains(fileName)
  }

  fun getFileFromVFS(fileName: String): String? {
    return vfs[fileName]
  }


  @JvmOverloads
  fun addFont(
    postScriptNameOrPath: String,
    id: String,
    fontStyle: String = "normal",
    fontWeight: String = "normal",
    encoding: String = "Identity-H"
  ): Boolean {
    var added = false
    var isTTF = true
    var isCid = true
    if (encoding == "StandardEncoding" || encoding == "MacRomanEncoding" || encoding == "WinAnsiEncoding") {
      isTTF = false
      isCid = false
    }
    if (postScriptNameOrPath.startsWith("/")) {
      added =
        nativeAddFont(nativeDocument, postScriptNameOrPath, id, fontStyle, fontWeight, isTTF, isCid)
    } else {
      vfs[postScriptNameOrPath]?.let { fontData ->
        try {
          val os = ByteArrayOutputStream()
          val reader = StringReader(fontData)
          val b64is = Base64InputStream(ReaderInputStream(reader), Base64.DEFAULT)
          if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            b64is.transferTo(os)
          } else {
            val buffer = ByteArray(8192)
            var read: Int
            while ((b64is.read(buffer).also { read = it }) != -1) {
              os.write(buffer, 0, read)
            }
          }


          val raw = os.toByteArray()
          if (raw.isNotEmpty()) {
            added = nativeAddFontWithBytes(
              nativeDocument,
              raw,
              id,
              fontStyle,
              fontWeight,
              isTTF,
              isCid
            )
          }
        } catch (_: Exception) {
        }
      }
    }
    return added
  }

  @JvmOverloads
  fun setFont(fontName: String, fontStyle: String, fontWeight: String? = null) {
    var weight = fontWeight
    if (fontWeight == null) {
      when (fontStyle) {
        "normal", "bold", "italic" -> {
          weight = fontStyle
        }

        "bolditalic" -> {
          weight = "bold"
        }

        else -> {}
      }
    }
    nativeSetFont(nativeDocument, fontName, fontStyle, weight ?: "normal")
  }


  @JvmOverloads
  fun setFontColor(r: Int, g: Int, b: Int, a: Int = 255) {
    nativeSetFontColor(nativeDocument, r, g, b, a)
  }

  @JvmOverloads
  fun setDrawColor(r: Int, g: Int, b: Int, a: Int = 255) {
    nativeSetDrawColor(nativeDocument, r, g, b, a)
  }

  @JvmOverloads
  fun setFillColor(r: Int, g: Int, b: Int, a: Int = 255) {
    nativeSetFillColor(nativeDocument, r, g, b, a)
  }

  var lineWidth: Float
    get() {
      return nativeGetLineWidth(nativeDocument)
    }
    set(value) {
      nativeSetLineWidth(nativeDocument, value)
    }


  @JvmOverloads
  fun addText(text: String, x: Float, y: Float, options: PdfTextOptions? = null) {
    val opts = options ?: PdfTextOptions()
    if (opts.angle.isMatrix) {
      nativeAddTextMatrix(
        nativeDocument,
        text,
        x,
        y,
        opts.align.value,
        opts.baseline.value,
        opts.angle.matrix.a,
        opts.angle.matrix.b,
        opts.angle.matrix.c,
        opts.angle.matrix.d,
        opts.angle.matrix.e,
        opts.angle.matrix.f,
        opts.rotationDirection.value,
        opts.charSpace,
        opts.horizontalScale,
        opts.lineHeightFactor,
        opts.maxWidth
      )
    } else {
      nativeAddText(
        nativeDocument,
        text,
        x,
        y,
        opts.align.value,
        opts.baseline.value,
        opts.angle.angle,
        opts.rotationDirection.value,
        opts.charSpace,
        opts.horizontalScale,
        opts.lineHeightFactor,
        opts.maxWidth
      )
    }
  }

  fun addImage(
    image: String,
    mime: String,
    x: Float,
    y: Float
  ) {
    when (mime) {
      "JPG", "JPEG", "PNG" -> nativeAddImage(nativeDocument, decodeBase64(image), x, y, -1, -1)
      "WEBP" -> {
        val decoded = decodeBase64(image)
        val bitmap = BitmapFactory.decodeByteArray(decoded, 0, decoded.size) ?: return
        nativeAddImageBitmap(nativeDocument, bitmap, x, y, -1, -1)
        bitmap.recycle()
      }
    }
  }

  fun addImage(
    image: String,
    mime: String,
    x: Float,
    y: Float,
    width: Int,
    height: Int
  ) {
    when (mime) {
      "JPG", "JPEG", "PNG" -> nativeAddImage(nativeDocument, decodeBase64(image), x, y, width, height)
      "WEBP" -> {
        val decoded = decodeBase64(image)
        val bitmap = BitmapFactory.decodeByteArray(decoded, 0, decoded.size) ?: return
        nativeAddImageBitmap(nativeDocument, bitmap, x, y, width, height)
        bitmap.recycle()
      }
    }
  }


  private fun decodeBase64(image: String): ByteArray {
    val comma = image.indexOf(',')
    return Base64.decode(if (comma >= 0) image.substring(comma + 1) else image, Base64.NO_WRAP)
  }

  fun addImage(bitmap: Bitmap, x: Float, y: Float) {
    nativeAddImageBitmap(nativeDocument, bitmap, x, y, -1, -1)
  }


  fun addImage(bitmap: Bitmap, x: Float, y: Float, width: Int, height: Int) {
    nativeAddImageBitmap(nativeDocument, bitmap, x, y, width, height)
  }

  fun addImage(bytes: ByteArray, x: Float, y: Float) {
    nativeAddImage(nativeDocument, bytes, x, y, -1, -1)
  }

  fun addImage(bytes: ByteArray, x: Float, y: Float, width: Int, height: Int) {
    nativeAddImage(nativeDocument, bytes, x, y, width, height)
  }

  fun addImage(buffer: ByteBuffer, x: Float, y: Float) {
    nativeAddImageBuffer(nativeDocument, buffer, x, y, -1, -1)
  }


  fun addImage(buffer: ByteBuffer, x: Float, y: Float, width: Int, height: Int) {
    nativeAddImageBuffer(nativeDocument, buffer, x, y, width, height)
  }


  fun addImage(image: PdfImage, x: Float, y: Float) {
    nativeAddPdfImage(nativeDocument, image.nativeImage, x, y, -1, -1)
  }


  fun addImage(image: PdfImage, x: Float, y: Float, width: Int, height: Int) {
    nativeAddPdfImage(nativeDocument, image.nativeImage, x, y, width, height)
  }


  @JvmOverloads
  fun addPage(
    size: PdfPagerSize? = null, orientation: PdfOrientation? = null
  ) {
    nativeAddPage(
      nativeDocument,
      size?.type ?: 0,
      size?.width ?: PdfStandardPaperSize.A4.width.toFloat(),
      size?.height ?: PdfStandardPaperSize.A4.height.toFloat(),
      orientation?.value ?: PdfOrientation.Portrait.value
    )
  }


  @JvmOverloads
  fun circle(x: Float, y: Float, r: Float, style: PdfStyle = PdfStyle.S) {
    nativeCircle(nativeDocument, x, y, r, style.value)
  }


  @JvmOverloads
  fun ellipse(x: Float, y: Float, rx: Float, ry: Float, style: PdfStyle = PdfStyle.S) {
    nativeEllipse(nativeDocument, x, y, rx, ry, style.value)
  }

  @JvmOverloads
  fun rect(x: Float, y: Float, width: Float, height: Float, style: PdfStyle = PdfStyle.S) {
    nativeRect(nativeDocument, x, y, width, height, style.value)
  }

  @JvmOverloads
  fun roundedRect(
    x: Float,
    y: Float,
    width: Float,
    height: Float,
    rx: Float,
    ry: Float,
    style: PdfStyle = PdfStyle.S
  ) {
    nativeRoundedRect(nativeDocument, x, y, width, height, rx, ry, style.value)
  }


  @JvmOverloads
  fun renderToBitmap(page: Int, bitmap: Bitmap, rect: Rect? = null, scale: Float = 1f) {
    if (rect != null) {
      nativeRenderToBitmapWithRect(
        nativeDocument,
        page,
        bitmap,
        rect.left,
        rect.top,
        rect.width(),
        rect.height(),
        scale
      )
    } else {
      nativeRenderToBitmap(nativeDocument, page, bitmap)
    }
  }


  /**
   * Renders the part of page [page] scaled to [scale] pixels per PDF point whose top-left
   * corner is at ([originX], [originY]) pixels into [bitmap] (ARGB_8888), on white. [flags] are
   * [RENDER_ANNOTATIONS] and [RENDER_FORMS].
   */
  fun renderTile(page: Int, bitmap: Bitmap, scale: Float, originX: Int, originY: Int, flags: Int = RENDER_ANNOTATIONS or RENDER_FORMS): Boolean {
    return withHandle(false) { nativeRenderTile(it, page, bitmap, scale, originX, originY, flags) }
  }


  fun setUnits(units: PdfUnit) {
    withHandle(Unit) { nativeSetUnits(it, units.value) }
  }

  val pageCount: Int
    get() = withHandle(0) { nativeCount(it) }

  /** 0-based page that drawing operations target. */
  val currentPageIndex: Int
    get() = withHandle(0) { nativeCurrentPage(it) }

  fun setPage(index: Int) {
    withHandle(Unit) { nativeSetPage(it, index) }
  }

  val isEncrypted: Boolean
    get() = withHandle(false) { nativeIsEncrypted(it) }

  /** PDF permission bits (ISO 32000 table 22). */
  val permissions: Int
    get() = withHandle(0) { nativePermissions(it) }

  /** Width and height in points, or null for an invalid page. */
  fun pageSize(index: Int): FloatArray? {
    val out = FloatArray(2)
    return if (withHandle(false) { nativePageSize(it, index, out) }) out else null
  }

  /** Degrees, or -1 for an invalid page. */
  fun pageRotation(index: Int): Int = withHandle(-1) { nativePageRotation(it, index) }

  fun setPageRotation(index: Int, degrees: Int): Boolean = withHandle(false) { nativeSetPageRotation(it, index, degrees) }

  fun pageLabel(index: Int): String? = withHandle(null) { nativePageLabel(it, index) }

  @JvmOverloads
  fun insertPage(index: Int, size: PdfPagerSize? = null, orientation: PdfOrientation? = null): Boolean {
    return withHandle(false) {
      nativeInsertPage(
        it, index, size != null, size?.type ?: 0, size?.width ?: 0f, size?.height ?: 0f,
        (orientation ?: PdfOrientation.Portrait).value
      )
    }
  }

  fun removePages(start: Int, count: Int): Boolean = withHandle(false) { nativeRemovePages(it, start, count) }

  /** Moves [pages], in order, so the first lands at [destination]. */
  fun movePages(pages: IntArray, destination: Int): Boolean = withHandle(false) { nativeMovePages(it, pages, destination) }

  /** Null [pages] imports every page. */
  fun importPages(source: PdfDocument, pages: IntArray?, insertAt: Int): Boolean {
    return withHandle(false) { target -> source.withHandle(false) { nativeImportPages(target, it, pages, insertAt) } }
  }

  fun extractPages(pages: IntArray): PdfDocument? {
    val handle = withHandle(0L) { nativeExtractPages(it, pages) }
    return if (handle == 0L) null else PdfDocument(handle)
  }

  /** View-space x, y, width, height (points) per line drawn by the last text call. */
  fun lastTextBounds(): FloatArray {
    return withHandle<FloatArray?>(null) { nativeLastTextBounds(it) } ?: FloatArray(0)
  }

  /** Whether pages were drawn on, added, removed or changed since the document was created or opened. */
  val isModified: Boolean
    get() = withHandle(false) { nativeIsModified(it) }

  /** View-space bounds (x, y, width, height in points) of the last object drawn on the current page. */
  fun lastObjectBounds(): FloatArray? {
    val out = FloatArray(4)
    return if (withHandle(false) { nativeLastObjectBounds(it, out) }) out else null
  }

  /** The rect is in points. */
  fun addUriLink(index: Int, x: Float, y: Float, width: Float, height: Float, uri: String): Boolean {
    return withHandle(false) { nativeAddUriLink(it, index, x, y, width, height, uri) }
  }

  /** The rect and target are in points; NaN marks an absent target coordinate or zoom. */
  fun addPageLink(index: Int, x: Float, y: Float, width: Float, height: Float, targetPage: Int, targetX: Float, targetY: Float, zoom: Float): Boolean {
    return withHandle(false) { nativeAddPageLink(it, index, x, y, width, height, targetPage, targetX, targetY, zoom) }
  }

  fun linksJson(index: Int): String? = withHandle(null) { nativeLinksJson(it, index) }

  /** [x] and [y] are in points. */
  fun linkAt(index: Int, x: Float, y: Float): String? = withHandle(null) { nativeLinkAt(it, index, x, y) }

  fun outlineJson(): String? = withHandle(null) { nativeOutlineJson(it) }

  /**
   * Replaces the outline with pre-order items. [pages] holds 0-based targets or -1, and
   * [coordinates] x, y and zoom per item (points, NaN when absent).
   */
  fun setOutline(titles: Array<String>, urls: Array<String?>, depths: IntArray, pages: IntArray, coordinates: FloatArray, open: BooleanArray): Boolean {
    return withHandle(false) { nativeSetOutline(it, titles, urls, depths, pages, coordinates, open) }
  }

  /**
   * [setOutline] with `{ titles, urls, depths, pages, coordinates, open }` arrays as JSON; null
   * urls and coordinates mark absent values.
   */
  fun setOutlineJson(json: String): Boolean {
    val root = JSONObject(json)
    val titlesJson = root.getJSONArray("titles")
    val urlsJson = root.getJSONArray("urls")
    val depthsJson = root.getJSONArray("depths")
    val pagesJson = root.getJSONArray("pages")
    val coordinatesJson = root.getJSONArray("coordinates")
    val openJson = root.getJSONArray("open")
    val count = titlesJson.length()
    val titles = Array(count) { titlesJson.optString(it) }
    val urls = Array(count) { if (urlsJson.isNull(it)) null else urlsJson.optString(it).ifEmpty { null } }
    val depths = IntArray(count) { depthsJson.optInt(it) }
    val pages = IntArray(count) { pagesJson.optInt(it, -1) }
    val coordinates = FloatArray(count * 3) { coordinatesJson.optDouble(it, Double.NaN).toFloat() }
    val open = BooleanArray(count) { openJson.optBoolean(it) }
    return setOutline(titles, urls, depths, pages, coordinates, open)
  }

  fun metadataJson(): String? = withHandle(null) { nativeMetadataJson(it) }

  /** [key]: title, author, subject, keywords, creator, producer, creationDate, modificationDate. Null removes it. */
  fun setMetadata(key: Int, value: String?): Boolean = withHandle(false) { nativeSetMetadata(it, key, value) }

  fun pageText(index: Int): String? = withHandle(null) { nativePageText(it, index) }

  fun textRange(index: Int, start: Int, count: Int): String? = withHandle(null) { nativeTextRange(it, index, start, count) }

  /** -1 when no character is within [tolerance] points. */
  fun charIndexAt(index: Int, x: Float, y: Float, tolerance: Float): Int = withHandle(-1) { nativeCharIndexAt(it, index, x, y, tolerance) }

  /** `start shl 32 or count`, or -1. */
  fun wordAt(index: Int, charIndex: Int): Long = withHandle(-1L) { nativeWordAt(it, index, charIndex) }

  /** Fills [out] with up to `out.size / 4` rects and returns the total number of rects. */
  fun textRects(index: Int, start: Int, count: Int, out: FloatArray): Int = withHandle(0) { nativeTextRects(it, index, start, count, out) }

  /**
   * Searches every page from [startPage], wrapping around, on a background thread. Unmodified
   * documents opened from a file are searched through a second instance that is closed afterwards.
   * The listener is called on the main thread with batches of
   * `[page, pagesSearched, matchCount, (start, count, rectCount, (x, y, width, height)...)...]`
   * floats in native order, one record per searched page.
   */
  fun search(query: String, matchCase: Boolean, wholeWord: Boolean, startPage: Int, listener: PdfSearchListener): PdfSearchTask {
    val task = PdfSearchTask()
    val batch = PdfSearchBatch()
    Pdf.backgroundExecutor.execute {
      var matches = 0
      var lastFlush = SystemClock.uptimeMillis()
      val completed = runSearch(query, matchCase, wholeWord, startPage, task) { page, data, searched, count ->
        val pageMatches = batch.add(page, data, searched)
        matches += pageMatches
        val now = SystemClock.uptimeMillis()
        if (searched == count || now - lastFlush >= SEARCH_FLUSH_MS) {
          lastFlush = now
          val buffer = batch.drain()
          val total = matches
          Pdf.mainHandler.post { if (!task.isCancelled) listener.onBatch(buffer, searched, count, total) }
        }
      }
      val total = matches
      Pdf.mainHandler.post { listener.onDone(total, !completed || task.isCancelled) }
    }
    return task
  }

  /**
   * Runs a search on the calling thread; [onPage] receives packed matches (null when none) for
   * every page. Returns false when cancelled or the document is closed.
   */
  internal fun runSearch(
    query: String, matchCase: Boolean, wholeWord: Boolean, startPage: Int, task: PdfSearchTask,
    onPage: (page: Int, data: FloatArray?, pagesSearched: Int, pageCount: Int) -> Unit
  ): Boolean {
    synchronized(this) {
      if (closed) return false
      activeSearches++
    }
    var second: PdfDocument? = null
    try {
      val path = sourcePath
      if (path != null && !isModified) {
        second = try {
          Pdf.instance.open(path, sourcePassword)
        } catch (_: Exception) {
          null
        }
      }
      val target = second ?: this
      val search = nativeSearchNew(query, matchCase, wholeWord)
      if (search == 0L) return true
      if (!task.attach(search)) {
        nativeSearchRelease(search)
        return false
      }
      try {
        val callback = PdfSearchCallback { page, data, searched, count ->
          onPage(page, data, searched, count)
          !task.isCancelled
        }
        return target.withHandle(false) { nativeSearch(it, search, startPage, callback) }
      } finally {
        task.detach()
        nativeSearchRelease(search)
      }
    } finally {
      second?.close()
      val release = synchronized(this) {
        activeSearches--
        closed && activeSearches == 0
      }
      if (release) releaseHandle()
    }
  }

  /**
   * Renders the whole page scaled to [bitmap] (ARGB_8888). Without [opaque] the result is
   * transparent where the page is; [background] is 0xAARRGGBB.
   */
  fun renderPage(index: Int, bitmap: Bitmap, annotations: Boolean, forms: Boolean, opaque: Boolean, background: Int): Boolean {
    return withHandle(false) { nativeRenderPage(it, index, bitmap, annotations, forms, opaque, background) }
  }

  fun renderPageBitmap(index: Int, width: Int, height: Int, annotations: Boolean, forms: Boolean, opaque: Boolean, background: Int): Bitmap? {
    if (width <= 0 || height <= 0) return null
    val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
    if (!opaque) bitmap.setHasAlpha(true)
    return if (renderPage(index, bitmap, annotations, forms, opaque, background)) bitmap else null
  }

  fun renderPageBitmapAsync(index: Int, width: Int, height: Int, annotations: Boolean, forms: Boolean, opaque: Boolean, background: Int, callback: PdfBitmapCallback) {
    executor.execute {
      val bitmap = try {
        renderPageBitmap(index, width, height, annotations, forms, opaque, background)
      } catch (e: Throwable) {
        null
      }
      Pdf.mainHandler.post {
        callback.onComplete(bitmap, if (bitmap == null) Exception("Unable to render page ${index + 1}") else null)
      }
    }
  }

  @Throws(IOException::class)
  fun save(path: String, options: PdfSaveOptions?) {
    val o = options ?: PdfSaveOptions.DEFAULT
    val message = withHandle<String?>("The document is closed") {
      nativeSaveWithOptions(it, path, o.incremental, o.removeSecurity, o.encrypt, o.userPassword, o.ownerPassword, o.permissions, o.algorithm)
    }
    if (message != null) throw IOException(message)
  }

  fun saveAsync(path: String, options: PdfSaveOptions?, callback: PdfErrorCallback) {
    executor.execute {
      val error = try {
        save(path, options)
        null
      } catch (e: Exception) {
        e
      }
      Pdf.mainHandler.post { callback.onComplete(error) }
    }
  }

  /** The saved file in a direct buffer. */
  @Throws(IOException::class)
  fun output(options: PdfSaveOptions?): ByteBuffer {
    val o = options ?: PdfSaveOptions.DEFAULT
    return withHandle<ByteBuffer?>(null) {
      nativeOutput(it, o.incremental, o.removeSecurity, o.encrypt, o.userPassword, o.ownerPassword, o.permissions, o.algorithm)
    }?.order(ByteOrder.nativeOrder()) ?: throw IOException("The document is closed")
  }

  fun outputAsync(options: PdfSaveOptions?, callback: PdfBufferCallback) {
    executor.execute {
      var buffer: ByteBuffer? = null
      val error = try {
        buffer = output(options)
        null
      } catch (e: Exception) {
        e
      }
      Pdf.mainHandler.post { callback.onComplete(buffer, error) }
    }
  }

  private fun getFirst(measureOutput: Long): Float {
    return java.lang.Float.intBitsToFloat(-0x1 and (measureOutput shr 32).toInt())
  }

  private fun getSecond(measureOutput: Long): Float {
    return java.lang.Float.intBitsToFloat(-0x1 and measureOutput.toInt())
  }

  fun table(config: PdfTable): String {
    val output = nativeTable(
      nativeDocument,
      config.columns,
      config.columnStyles?.keys?.toTypedArray(),
      config.columnStyles?.values?.toTypedArray(),
      config.styles,
      config.alternateRowStyles,
      config.headStyles,
      config.bodyStyles,
      config.footStyles,
      config.head,
      config.body,
      config.foot,
      config.position.first,
      config.position.second,
      config.theme.value,
      config.pageBreak.value,
      config.showHead.value,
      config.showFoot.value,
      config.margin.left,
      config.margin.leftChanged,
      config.margin.top,
      config.margin.topChanged,
      config.margin.right,
      config.margin.rightChanged,
      config.margin.bottom,
      config.margin.bottomChanged,
      config
    )

    val json = """
    {
        "x": %.2f,
        "y": %.2f
    }
""".trimIndent().format(Locale.ROOT, getFirst(output), getSecond(output))


    return json
  }

  fun saveSync(path: String) {
    val msg = nativeSaveToFile(nativeDocument, path)
    if (msg != null) {
      throw Error(msg)
    }
  }

  fun save(path: String, callback: (Error?) -> Void) {
    executor.execute {
      val msg = nativeSaveToFile(nativeDocument, path)
      if (msg != null) {
        callback(Error(msg))
      } else {
        callback(null)
      }
    }
  }

  companion object {
    const val RENDER_ANNOTATIONS = 1
    const val RENDER_FORMS = 2

    init {
      Pdf.loadLib()
    }

    private const val SEARCH_FLUSH_MS = 100L

    internal fun cancelSearch(search: Long) = nativeSearchCancel(search)

    @JvmStatic
    private external fun nativeSetUnits(instance: Long, units: Int)

    @JvmStatic
    private external fun nativeSetPage(instance: Long, index: Int)

    @JvmStatic
    private external fun nativeCurrentPage(instance: Long): Int

    @JvmStatic
    private external fun nativeIsEncrypted(instance: Long): Boolean

    @JvmStatic
    private external fun nativePermissions(instance: Long): Int

    @JvmStatic
    private external fun nativePageSize(instance: Long, index: Int, out: FloatArray): Boolean

    @JvmStatic
    private external fun nativePageRotation(instance: Long, index: Int): Int

    @JvmStatic
    private external fun nativeSetPageRotation(instance: Long, index: Int, degrees: Int): Boolean

    @JvmStatic
    private external fun nativePageLabel(instance: Long, index: Int): String?

    @JvmStatic
    private external fun nativeInsertPage(instance: Long, index: Int, hasSize: Boolean, sizeType: Int, width: Float, height: Float, orientation: Int): Boolean

    @JvmStatic
    private external fun nativeRemovePages(instance: Long, start: Int, count: Int): Boolean

    @JvmStatic
    private external fun nativeMovePages(instance: Long, pages: IntArray, destination: Int): Boolean

    @JvmStatic
    private external fun nativeImportPages(instance: Long, source: Long, pages: IntArray?, insertAt: Int): Boolean

    @JvmStatic
    private external fun nativeExtractPages(instance: Long, pages: IntArray): Long

    @JvmStatic
    private external fun nativeLastObjectBounds(instance: Long, out: FloatArray): Boolean

    @JvmStatic
    private external fun nativeLastTextBounds(instance: Long): FloatArray?

    @JvmStatic
    private external fun nativeIsModified(instance: Long): Boolean

    @JvmStatic
    private external fun nativeAddUriLink(instance: Long, index: Int, x: Float, y: Float, width: Float, height: Float, uri: String): Boolean

    @JvmStatic
    private external fun nativeAddPageLink(instance: Long, index: Int, x: Float, y: Float, width: Float, height: Float, targetPage: Int, targetX: Float, targetY: Float, zoom: Float): Boolean

    @JvmStatic
    private external fun nativeLinksJson(instance: Long, index: Int): String?

    @JvmStatic
    private external fun nativeLinkAt(instance: Long, index: Int, x: Float, y: Float): String?

    @JvmStatic
    private external fun nativeOutlineJson(instance: Long): String?

    @JvmStatic
    private external fun nativeSetOutline(instance: Long, titles: Array<String>, urls: Array<String?>, depths: IntArray, pages: IntArray, coordinates: FloatArray, open: BooleanArray): Boolean

    @JvmStatic
    private external fun nativeMetadataJson(instance: Long): String?

    @JvmStatic
    private external fun nativeSetMetadata(instance: Long, key: Int, value: String?): Boolean

    @JvmStatic
    private external fun nativePageText(instance: Long, index: Int): String?

    @JvmStatic
    private external fun nativeTextRange(instance: Long, index: Int, start: Int, count: Int): String?

    @JvmStatic
    private external fun nativeCharIndexAt(instance: Long, index: Int, x: Float, y: Float, tolerance: Float): Int

    @JvmStatic
    private external fun nativeWordAt(instance: Long, index: Int, charIndex: Int): Long

    @JvmStatic
    private external fun nativeTextRects(instance: Long, index: Int, start: Int, count: Int, out: FloatArray): Int

    @JvmStatic
    private external fun nativeSearchNew(query: String, matchCase: Boolean, wholeWord: Boolean): Long

    @JvmStatic
    private external fun nativeSearchCancel(search: Long)

    @JvmStatic
    private external fun nativeSearchRelease(search: Long)

    @JvmStatic
    private external fun nativeSearch(instance: Long, search: Long, startPage: Int, callback: PdfSearchCallback): Boolean

    @JvmStatic
    private external fun nativeRenderPage(instance: Long, index: Int, bitmap: Bitmap, annotations: Boolean, forms: Boolean, opaque: Boolean, background: Int): Boolean

    @JvmStatic
    private external fun nativeSaveWithOptions(
      instance: Long, path: String, incremental: Boolean, removeSecurity: Boolean, encrypt: Boolean,
      userPassword: String?, ownerPassword: String?, permissions: Int, algorithm: Int
    ): String?

    @JvmStatic
    private external fun nativeOutput(
      instance: Long, incremental: Boolean, removeSecurity: Boolean, encrypt: Boolean,
      userPassword: String?, ownerPassword: String?, permissions: Int, algorithm: Int
    ): ByteBuffer?

    @JvmStatic
    private external fun nativeInit(
      pdfInstance: Long,
      type: Int,
      width: Float,
      height: Float,
      orientation: Int,
      units: Int,
      deviceScale: Float
    ): Long

    @JvmStatic
    private external fun nativeRelease(instance: Long)

    @JvmStatic
    private external fun nativePageInfo(
      pdfInstance: Long,
      buffer: ByteBuffer
    ): Long

    @JvmStatic
    private external fun nativeCount(instance: Long): Int

    @JvmStatic
    private external fun nativeSetFontSize(instance: Long, size: Float)

    @JvmStatic
    private external fun nativeGetFontSize(instance: Long): Float

    @JvmStatic
    private external fun nativeSetFontColor(instance: Long, r: Int, g: Int, b: Int, a: Int)

    @JvmStatic
    private external fun nativeSetDrawColor(instance: Long, r: Int, g: Int, b: Int, a: Int)

    @JvmStatic
    private external fun nativeSetFillColor(instance: Long, r: Int, g: Int, b: Int, a: Int)

    @JvmStatic
    private external fun nativeSetLineWidth(instance: Long, width: Float)

    @JvmStatic
    private external fun nativeGetLineWidth(instance: Long): Float

    @JvmStatic
    private external fun nativeGetWidth(instance: Long): Float

    @JvmStatic
    private external fun nativeGetHeight(instance: Long): Float


    @JvmStatic
    private external fun nativeSetFont(
      instance: Long,
      fontName: String,
      fontStyle: String,
      fontWeight: String,
    )

    @JvmStatic
    private external fun nativeAddFont(
      instance: Long,
      path: String,
      id: String,
      style: String,
      weight: String,
      isTTF: Boolean,
      isCidFont: Boolean
    ): Boolean


    @JvmStatic
    private external fun nativeAddFontWithBuffer(
      instance: Long,
      buffer: ByteBuffer,
      id: String,
      style: String,
      weight: String,
      isTTF: Boolean,
      isCidFont: Boolean,
    ): Boolean


    @JvmStatic
    private external fun nativeAddFontWithBytes(
      instance: Long,
      bytes: ByteArray,
      id: String,
      style: String,
      weight: String,
      isTTF: Boolean,
      isCidFont: Boolean,
    ): Boolean

    @JvmStatic
    private external fun nativeAddText(
      instance: Long, text: String, x: Float, y: Float, align: Int,
      baseline: Int,
      angle: Float,
      rotationDirection: Int,
      charSpace: Int,
      horizontalScale: Float,
      lineHeightFactor: Float,
      maxWidth: Int
    )

    @JvmStatic
    private external fun nativeAddTextMatrix(
      instance: Long, text: String, x: Float, y: Float, align: Int,
      baseline: Int,
      matrixA: Float,
      matrixB: Float,
      matrixC: Float,
      matrixD: Float,
      matrixE: Float,
      matrixF: Float,
      rotationDirection: Int,
      charSpace: Int,
      horizontalScale: Float,
      lineHeightFactor: Float,
      maxWidth: Int
    )

    @JvmStatic
    private external fun nativeAddImageBitmap(
      instance: Long, bitmap: Bitmap, x: Float, y: Float, width: Int, height: Int
    )

    @JvmStatic
    private external fun nativeAddImage(
      instance: Long, image: ByteArray, x: Float, y: Float, width: Int, height: Int
    )

    @JvmStatic
    private external fun nativeAddImageBuffer(
      instance: Long, image: ByteBuffer, x: Float, y: Float, width: Int, height: Int
    )

    @JvmStatic
    private external fun nativeAddPdfImage(
      instance: Long, image: Long, x: Float, y: Float, width: Int, height: Int
    )


    @JvmStatic
    private external fun nativeAddPage(
      instance: Long,
      sizeType: Int,
      sizeWidth: Float,
      sizeHeight: Float,
      orientation: Int,
    )

    @JvmStatic
    private external fun nativeCircle(
      instance: Long,
      x: Float,
      y: Float,
      r: Float,
      style: Int
    )

    @JvmStatic
    private external fun nativeEllipse(
      instance: Long,
      x: Float,
      y: Float,
      rx: Float,
      ry: Float,
      style: Int
    )

    @JvmStatic
    private external fun nativeRect(
      instance: Long,
      x: Float,
      y: Float,
      width: Float,
      height: Float,
      style: Int
    )

    @JvmStatic
    private external fun nativeRoundedRect(
      instance: Long,
      x: Float,
      y: Float,
      width: Float,
      height: Float,
      rx: Float,
      ry: Float,
      style: Int
    )


    @JvmStatic
    private external fun nativeRenderToBitmap(
      instance: Long,
      index: Int,
      bitmap: Bitmap,
    )

    @JvmStatic
    private external fun nativeRenderTile(
      instance: Long,
      index: Int,
      bitmap: Bitmap,
      scale: Float,
      originX: Int,
      originY: Int,
      flags: Int,
    ): Boolean

    @JvmStatic
    private external fun nativeRenderToBitmapWithRect(
      instance: Long,
      index: Int,
      bitmap: Bitmap,
      x: Int,
      y: Int,
      width: Int,
      height: Int,
      scale: Float,
    )


    @JvmStatic
    private external fun nativeTable(
      instance: Long,
      columns: Array<ColumnDef>?,
      columnStylesKeys: Array<ColumnKey>?,
      columnStylesValue: Array<StyleDef>?,
      styles: StyleDef?,
      alternateRowStyles: StyleDef?,
      headStyles: StyleDef?,
      bodyStyles: StyleDef?,
      footStyles: StyleDef?,
      head: Array<Array<TableCellOrString>>,
      body: Array<Array<TableCellOrString>>,
      foot: Array<Array<TableCellOrString>>,
      first: Float,
      second: Float,
      theme: Int,
      pageBreak: Int,
      showHead: Int,
      showFoot: Int,
      marginLeft: Float,
      marginLeftChanged: Boolean,
      marginTop: Float,
      marginTopChanged: Boolean,
      marginRight: Float,
      marginRightChanged: Boolean,
      marginBottom: Float,
      marginBottomChanged: Boolean,
      table: PdfTable
    ): Long


    @JvmStatic
    private external fun nativeSaveToFile(
      instance: Long,
      path: String
    ): String?
  }
}
