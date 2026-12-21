package io.github.triniwiz.plugins.markdown;

import java.nio.ByteBuffer;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;

public final class NativeMarkdown {
  static {
    System.loadLibrary("markdownnative");
  }

  private NativeMarkdown() {
  }

  public static void load() {
  }

  @CriticalNative
  public static native long nativeCreate(int extensions, int flags);

  @CriticalNative
  public static native void nativeDestroy(long doc);

  @CriticalNative
  public static native void nativeFinish(long doc);

  @CriticalNative
  public static native void nativeCommit(long doc);

  @CriticalNative
  public static native void nativeClear(long doc);

  @CriticalNative
  public static native void nativeSetWindow(long doc, int first, int last);

  @CriticalNative
  public static native int nativeLength(long doc);

  @CriticalNative
  public static native long nativeFlush(long doc);

  @CriticalNative
  public static native void nativeCommitStaged(long doc, int length, boolean commit);

  @FastNative
  public static native ByteBuffer nativeBuffer(long doc);

  @FastNative
  public static native ByteBuffer nativeStaging(long doc, int minCapacity);

  @FastNative
  public static native void nativeAppend(long doc, String chunk, boolean commit);

  @FastNative
  public static native void nativeSetText(long doc, String text, boolean finished);


  /** TeX laid out as paths in the {@code math} record format; null when it doesn't parse. */
  @FastNative
  public static native byte[] nativeMath(String tex, boolean display);
}
