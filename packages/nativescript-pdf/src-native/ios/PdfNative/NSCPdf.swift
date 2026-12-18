//
//  NSCPdfNative.swift
//  PdfNative
//
//  Created by Osei Fortune on 25/06/2025.
//

import Foundation

@objc(NSCPdf)
@objcMembers
public class NSCPdf: NSObject {
  public static let instance = NSCPdf()
  internal var PDFInstance: OpaquePointer!

  /// Buffers at least this large are written to a temporary file owned by the document and
  /// streamed from disk; smaller ones are read in place.
  public static var bufferFileThreshold = 32 << 20

  public override init() {
    PDFInstance = pdf_native_init()
  }

  static func openError(_ code: Int32, _ source: String) -> NSError {
    let message: String
    switch code {
    case 1: message = "Unable to read \(source)"
    case 3: message = "Incorrect password"
    case 4: message = "Unsupported security handler"
    default: message = "Invalid or corrupt PDF: \(source)"
    }
    return NSError(domain: "NSCPdf", code: Int(code), userInfo: [NSLocalizedDescriptionKey: message])
  }

  private func finish(_ native: OpaquePointer?, _ password: String?) -> NSCPdfDocument? {
    guard let native = native else { return nil }
    let document = NSCPdfDocument(document: native)
    document.sourcePassword = password
    document.units = .mm
    return document
  }

  /// Streams the file from disk.
  public func open(_ path: String, _ password: String?) throws -> NSCPdfDocument {
    var code: Int32 = 0
    let native = pdf_native_open_path(PDFInstance, path, password, &code)
    guard let document = finish(native, password) else {
      throw NSCPdf.openError(code, path)
    }
    document.sourcePath = path
    return document
  }

  /// Reads `data` in place; it is retained for the document's lifetime.
  func openRetained(_ data: NSData, _ password: String?, _ code: UnsafeMutablePointer<Int32>? = nil) -> NSCPdfDocument? {
    var error: Int32 = 0
    let native = pdf_native_open_slice(PDFInstance, data.bytes.assumingMemoryBound(to: UInt8.self), UInt(data.length), password, &error)
    code?.pointee = error
    guard let document = finish(native, password) else { return nil }
    document.sourceData = data
    return document
  }

  /// Large buffers go through a temporary file removed with the document; smaller ones are
  /// copied once and read in place.
  public func openData(_ data: NSData, _ password: String?) throws -> NSCPdfDocument {
    return try openBytes(data.bytes, data.length, password)
  }

  /// `bytes` must stay valid for the duration of the call.
  func openBytes(_ bytes: UnsafeRawPointer, _ length: Int, _ password: String?) throws -> NSCPdfDocument {
    if length >= NSCPdf.bufferFileThreshold {
      let file = NSCPdfDownloader.temporaryFileURL()
      let written = (try? Data(bytesNoCopy: UnsafeMutableRawPointer(mutating: bytes), count: length, deallocator: .none).write(to: file)) != nil
      if written {
        do {
          let document = try open(file.path, password)
          document.ownedFile = file
          return document
        } catch {
          try? FileManager.default.removeItem(at: file)
          throw error
        }
      }
    }
    var code: Int32 = 0
    guard let document = openRetained(NSData(bytes: bytes, length: length), password, &code) else {
      throw NSCPdf.openError(code, "buffer")
    }
    return document
  }

  public func openAsync(_ path: String, _ password: String?, _ callback: @escaping (NSCPdfDocument?, NSError?) -> Void) {
    NSCPdfDocument.workQueue.async {
      do {
        let document = try self.open(path, password)
        DispatchQueue.main.async { callback(document, nil) }
      } catch {
        DispatchQueue.main.async { callback(nil, error as NSError) }
      }
    }
  }

  /// Reads `data` off the main thread and releases it on the main thread, which buffers backed by
  /// JavaScript memory require; it must not change until the callback runs.
  public func openDataAsync(_ data: NSData, _ password: String?, _ callback: @escaping (NSCPdfDocument?, NSError?) -> Void) {
    let bytes = data.bytes
    let length = data.length
    NSCPdfDocument.workQueue.async {
      var document: NSCPdfDocument?
      var failure: NSError?
      do {
        document = try self.openBytes(bytes, length, password)
      } catch {
        failure = error as NSError
      }
      DispatchQueue.main.async {
        withExtendedLifetime(data) { callback(document, failure) }
      }
    }
  }

  public func loadFromPath(path: String, password: String? = nil) -> NSCPdfDocument? {
    return try? open(path, password)
  }

  public func loadFromBytes(bytes: NSData, password: String? = nil) -> NSCPdfDocument? {
    return try? openData(bytes, password)
  }
}
