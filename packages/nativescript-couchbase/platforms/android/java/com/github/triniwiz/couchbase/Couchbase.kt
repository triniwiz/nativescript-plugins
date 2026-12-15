package com.github.triniwiz.couchbase

import com.couchbase.lite.Result
import com.couchbase.lite.ResultSet
import java.util.concurrent.Executor

class Couchbase {
  companion object {
    @JvmStatic
    fun asyncNext(executor: Executor, result: ResultSet, callback: (Result?) -> Unit) {
      executor.execute {
        callback(result.next())
      }
    }
  }
}
