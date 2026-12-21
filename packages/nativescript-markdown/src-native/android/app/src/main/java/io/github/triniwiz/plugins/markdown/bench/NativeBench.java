package io.github.triniwiz.plugins.markdown.bench;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;

import io.github.triniwiz.plugins.markdown.NativeMarkdown;

final class NativeBench {
  static {
    NativeMarkdown.load();
  }

  private NativeBench() {
  }

  @CriticalNative
  static native void nativeNoop(long doc);

  @FastNative
  static native void nativeNoopString(long doc, String chunk);

  @FastNative
  static native void nativeAppendUtf8(long doc, String chunk, boolean commit);

  @FastNative
  static native void nativeAppendCritical(long doc, String chunk, boolean commit);

  @FastNative
  static native void nativeAppendMason(long doc, String chunk, boolean commit);

  @FastNative
  static native String nativeCorpus(long seed, int bytes, int kind);

  @FastNative
  static native String nativeBenchCores();

  @FastNative
  static native String nativeBenchStream(long seed, int bytes, boolean incremental);
}
