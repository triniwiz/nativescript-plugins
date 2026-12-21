package io.github.triniwiz.plugins.markdown;

public final class NativeComposer {
  static {
    NativeMarkdown.load();
  }

  private NativeComposer() {
  }

  public static native long nativeCreate();

  public static native void nativeDestroy(long composer);

  /** Replaces the text; returns {@code [count, prefix, suffix]}, then start, end, style, payload for spans prefix..count - suffix. */
  public static native int[] nativeSet(long composer, String text);

  /** Replaces {@code start..oldEnd} with {@code text}; null when the result is not {@code newLength} long. */
  public static native int[] nativeEdit(long composer, int start, int oldEnd, String text, int newLength);

  /** Fills {@code out} with start, end, selection start and end; returns null when nothing applies. */
  public static native String nativeCommand(long composer, int selStart, int selEnd, int command, int arg, String url, int[] out);
}
