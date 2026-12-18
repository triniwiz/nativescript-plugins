import Foundation

#if canImport(CouchbaseLite)
import CouchbaseLite
#endif

@objc(NSCCouchbase)
@objcMembers
public class NSCCouchbase: NSObject {

    @objc public static func createQueue(_ name: String, _ concurrent: Bool) -> DispatchQueue {
        if(concurrent){
            return DispatchQueue(label: name, attributes: .concurrent)
        }
        return DispatchQueue(label: name)
    }

#if canImport(CouchbaseLite)
    @objc public static func asyncNext(_ queue: DispatchQueue ,_ result: CBLQueryResultSet, _ callback: @escaping (Any?) -> Void) {
        let currentQueue = OperationQueue.current
        queue.async {
            let next =  result.nextObject()
            currentQueue?.addOperation {
                callback(next)
            }
        }
    }

    /// JSON for any document, dictionary or array, including the mutable ones Couchbase Lite refuses to encode.
    @objc public static func toJSONString(_ value: Any) -> String? {
        var object: Any
        if let document = value as? CBLDocument {
            object = document.toDictionary()
        } else if let dictionary = value as? CBLDictionary {
            object = dictionary.toDictionary()
        } else if let array = value as? CBLArray {
            object = array.toArray()
        } else {
            return nil
        }
        if !JSONSerialization.isValidJSONObject(object) {
            object = plain(object)
            if !JSONSerialization.isValidJSONObject(object) {
                return nil
            }
        }
        guard let data = try? JSONSerialization.data(withJSONObject: object, options: []) else {
            return nil
        }
        return String(data: data, encoding: .utf8)
    }

    /// The remaining results of a result set as one JSON array.
    @objc public static func resultsToJSON(_ results: CBLQueryResultSet) -> String {
        var json = "["
        var first = true
        while let result = results.nextObject() as? CBLQueryResult {
            if first {
                first = false
            } else {
                json.append(",")
            }
            json.append(result.toJSON())
        }
        json.append("]")
        return json
    }

    private static func plain(_ value: Any) -> Any {
        switch value {
        case let dictionary as NSDictionary:
            let out = NSMutableDictionary(capacity: dictionary.count)
            for (key, item) in dictionary {
                out[key] = plain(item)
            }
            return out
        case let array as NSArray:
            let out = NSMutableArray(capacity: array.count)
            for item in array {
                out.add(plain(item))
            }
            return out
        case let blob as CBLBlob:
            let properties = NSMutableDictionary(dictionary: blob.properties)
            properties["@type"] = "blob"
            return properties
        case let number as NSNumber:
            if CFNumberIsFloatType(number) && !number.doubleValue.isFinite {
                return NSNull()
            }
            return number
        default:
            return value
        }
    }
#endif
}
