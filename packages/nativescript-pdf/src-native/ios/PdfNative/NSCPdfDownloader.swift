//
//  NSCPdfDownloader.swift
//  PdfNative
//

import Foundation

/// Streams remote PDFs to a temporary file so documents can be opened from disk instead of memory.
final class NSCPdfDownloader: NSObject, URLSessionDownloadDelegate {
  static let shared = NSCPdfDownloader()

  typealias Progress = (Int64, Int64) -> Void
  typealias Completion = (URL?, Error?) -> Void

  private final class Handler {
    let progress: Progress
    let completion: Completion
    var lastReported: Int64 = 0
    var file: URL?
    var error: Error?

    init(progress: @escaping Progress, completion: @escaping Completion) {
      self.progress = progress
      self.completion = completion
    }
  }

  private let lock = NSLock()
  private var handlers: [Int: Handler] = [:]

  private lazy var session: URLSession = {
    let queue = OperationQueue()
    queue.maxConcurrentOperationCount = 1
    return URLSession(configuration: .default, delegate: self, delegateQueue: queue)
  }()

  static func temporaryFileURL() -> URL {
    return FileManager.default.temporaryDirectory.appendingPathComponent("nsc-pdf-\(UUID().uuidString).pdf")
  }

  func download(_ url: URL, progress: @escaping Progress, completion: @escaping Completion) -> URLSessionDownloadTask {
    let task = session.downloadTask(with: url)
    lock.lock()
    handlers[task.taskIdentifier] = Handler(progress: progress, completion: completion)
    lock.unlock()
    task.resume()
    return task
  }

  private func handler(for task: URLSessionTask) -> Handler? {
    lock.lock(); defer { lock.unlock() }
    return handlers[task.taskIdentifier]
  }

  func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData bytesWritten: Int64, totalBytesWritten: Int64, totalBytesExpectedToWrite: Int64) {
    guard let handler = handler(for: downloadTask) else { return }
    let step: Int64 = totalBytesExpectedToWrite > 0 ? max(totalBytesExpectedToWrite / 100, 64 << 10) : 1 << 20
    if totalBytesWritten - handler.lastReported >= step || totalBytesWritten == totalBytesExpectedToWrite {
      handler.lastReported = totalBytesWritten
      handler.progress(totalBytesWritten, totalBytesExpectedToWrite)
    }
  }

  func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
    guard let handler = handler(for: downloadTask) else { return }
    if let response = downloadTask.response as? HTTPURLResponse, !(200..<300).contains(response.statusCode) {
      handler.error = NSError(domain: "NSCPdfScrollView", code: 1004, userInfo: [NSLocalizedDescriptionKey: "HTTP status \(response.statusCode)"])
      return
    }
    let destination = NSCPdfDownloader.temporaryFileURL()
    do {
      try FileManager.default.moveItem(at: location, to: destination)
      handler.file = destination
    } catch {
      handler.error = error
    }
  }

  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
    lock.lock()
    let handler = handlers.removeValue(forKey: task.taskIdentifier)
    lock.unlock()
    guard let handler = handler else { return }
    if let error = error {
      if let file = handler.file {
        try? FileManager.default.removeItem(at: file)
      }
      handler.completion(nil, error)
    } else if let file = handler.file {
      handler.completion(file, nil)
    } else {
      handler.completion(nil, handler.error ?? NSError(domain: "NSCPdfScrollView", code: 1004, userInfo: [NSLocalizedDescriptionKey: "No data received from URL"]))
    }
  }
}
