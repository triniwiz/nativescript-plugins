package io.github.triniwiz.plugins.couchbase

import com.couchbase.lite.ArrayInterface
import com.couchbase.lite.Blob
import com.couchbase.lite.DictionaryInterface
import com.couchbase.lite.ResultSet
import org.json.JSONObject

object NSCCouchbase {
  /** JSON for any document, dictionary or array, including the mutable ones Couchbase Lite refuses to encode. */
  @JvmStatic
  fun toJSONString(value: Any?): String {
    val builder = StringBuilder(256)
    write(builder, value)
    return builder.toString()
  }

  /** The remaining results of a result set as one JSON array. */
  @JvmStatic
  fun resultsToJSON(results: ResultSet): String {
    val builder = StringBuilder(4096)
    builder.append('[')
    var first = true
    while (true) {
      val result = results.next() ?: break
      if (first) {
        first = false
      } else {
        builder.append(',')
      }
      builder.append(result.toJSON())
    }
    builder.append(']')
    return builder.toString()
  }

  private fun write(builder: StringBuilder, value: Any?) {
    when (value) {
      null -> builder.append("null")
      is String -> builder.append(JSONObject.quote(value))
      is Boolean -> builder.append(if (value) "true" else "false")
      is Int, is Long, is Short, is Byte -> builder.append(value.toString())
      is Double -> writeDouble(builder, value)
      is Float -> writeDouble(builder, value.toDouble())
      is Number -> builder.append(value.toString())
      is DictionaryInterface -> {
        builder.append('{')
        var first = true
        for (key in value.keys) {
          if (first) {
            first = false
          } else {
            builder.append(',')
          }
          builder.append(JSONObject.quote(key)).append(':')
          write(builder, value.getValue(key))
        }
        builder.append('}')
      }
      is ArrayInterface -> {
        builder.append('[')
        val count = value.count()
        for (i in 0 until count) {
          if (i > 0) {
            builder.append(',')
          }
          write(builder, value.getValue(i))
        }
        builder.append(']')
      }
      is Blob -> {
        builder.append("{\"@type\":\"blob\"")
        for ((key, item) in value.properties) {
          if (key == "@type") {
            continue
          }
          builder.append(',').append(JSONObject.quote(key)).append(':')
          write(builder, item)
        }
        builder.append('}')
      }
      is Map<*, *> -> {
        builder.append('{')
        var first = true
        for ((key, item) in value) {
          if (first) {
            first = false
          } else {
            builder.append(',')
          }
          builder.append(JSONObject.quote(key.toString())).append(':')
          write(builder, item)
        }
        builder.append('}')
      }
      is List<*> -> {
        builder.append('[')
        for (i in value.indices) {
          if (i > 0) {
            builder.append(',')
          }
          write(builder, value[i])
        }
        builder.append(']')
      }
      else -> builder.append(JSONObject.quote(value.toString()))
    }
  }

  private fun writeDouble(builder: StringBuilder, value: Double) {
    if (value.isFinite()) {
      builder.append(value.toString())
    } else {
      builder.append("null")
    }
  }
}
