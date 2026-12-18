//
//  NSCPdfTextAlignment.swift
//  PdfNative
//
//  Created by Osei Fortune on 02/07/2025.
//


@objc(NSCPdfTextAlignment)
public enum NSCPdfTextAlignment: Int, RawRepresentable {
  case left
  case center
  case right
  case justify
  
  public typealias RawValue = Int32
  
  public init?(rawValue: Int32) {
    switch rawValue {
    case 0:
      self = .left
    case 1:
      self = .center
    case 2:
      self = .right
    case 3:
      self = .justify
    default:
      return nil
    }
  }
  
  public var rawValue: Int32 {
    switch self {case .left:
      return 0
    case .center:
      return 1
    case .right:
      return 2
    case .justify:
      return 3
    }
  }
  
  var pdfium: PdfNativeTextAlignment {
    switch self {case .left:
      return PdfNativeTextAlignment_Left
    case .center:
      return PdfNativeTextAlignment_Center
    case .right:
      return PdfNativeTextAlignment_Right
    case .justify:
      return PdfNativeTextAlignment_Justify
    }
  }
}
