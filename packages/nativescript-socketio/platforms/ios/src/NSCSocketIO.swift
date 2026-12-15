//
//  NSCSocketIO.swift
//  NativeScript SocketIO
//
//  Created by Osei Fortune on 01/04/2024.
//
import Foundation
import UIKit
#if canImport(SocketIO)
import SocketIO

@objcMembers
@objc(NSCSocketIO)
public class NSCSocketIO: NSObject {
  let manager: SocketManager
  let socket: SocketIOClient
  public init(_ url: String, _ config: NSCSocketIOConfiguration) {
    manager = SocketManager(socketURL: URL(string: url)!, config: config.build())
    socket = manager.defaultSocket
  }
  
  init(manager: SocketManager, socket: SocketIOClient){
    self.manager = manager
    self.socket = socket
  }
  
  var connected: Bool {
    get {
      return socket.status == .connected
    }
  }
  
  public func emit(_ event: String, _ data: [Any], _ ack: (([Any]) -> Void)?){
    if(ack != nil){
      let e = socket.rawEmitView.emitWithAck(event, with: data)
      e.timingOut(after: 0) {data in ack?(data)}
      
    }else {
      socket.rawEmitView.emit(event, with: data)
    }
    
  }
  
  private static func clientEvent(_ event: String) -> SocketClientEvent? {
    switch(event){
    case "connection", "connect":
      return .connect
    case "disconnect":
      return .disconnect
    case "error":
      return .error
    case "ping":
      return .ping
    case "pong":
      return .pong
    case "reconnect":
      return .reconnect
    case "reconnectAttempt":
      return .reconnectAttempt
    case "statusChange":
      return .statusChange
    case "websocketUpgrade":
      return .websocketUpgrade
    default:
      return nil
    }
  }

  private static func wrap(_ callback: @escaping ([Any], (([Any]) -> Void)?) -> Void) -> NormalCallback {
    return { data, ack in
      if ack.expected {
        callback(data, { items in ack.with(items) })
      } else {
        callback(data, nil)
      }
    }
  }

  public func on(_ event: String, callback: @escaping ([Any], (([Any]) -> Void)?) -> Void) -> (()-> Void) {
    let handler = NSCSocketIO.wrap(callback)
    let uuid: UUID
    if let clientEvent = NSCSocketIO.clientEvent(event) {
      uuid = socket.on(clientEvent: clientEvent, callback: handler)
    } else {
      uuid = socket.on(event, callback: handler)
    }
    return { [weak self] in self?.socket.off(id: uuid) }
  }

  public func once(_ event: String, callback: @escaping ([Any],(([Any]) -> Void)?) -> Void) -> (()-> Void){
    let handler = NSCSocketIO.wrap(callback)
    let uuid: UUID
    if let clientEvent = NSCSocketIO.clientEvent(event) {
      uuid = socket.once(clientEvent: clientEvent, callback: handler)
    } else {
      uuid = socket.once(event, callback: handler)
    }
    return { [weak self] in self?.socket.off(id: uuid) }
  }

  public func connect(_ payload: [String: Any]?){
    if(payload != nil){
      socket.connect(withPayload: payload)
    }else {
      socket.connect()
    }
  }
  
  public func disconnect(){
    socket.disconnect()
  }
  
  public func off(_ event: String){
    socket.off(event)
  }
  
  public func joinNamespace(nsp: String)-> NSCSocketIO {
    return NSCSocketIO(manager: manager, socket: manager.socket(forNamespace: nsp))
  }
  
  public func leaveNamespace() {
    socket.leaveNamespace()
  }
}
#endif
