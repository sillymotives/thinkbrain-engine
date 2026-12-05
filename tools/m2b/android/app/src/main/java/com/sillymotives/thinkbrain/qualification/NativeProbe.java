package com.sillymotives.thinkbrain.qualification;

// Qualification-only JNI entry point. All replay logic stays in Rust.
final class NativeProbe {
    static {
        System.loadLibrary("thinkbrain_qualification_jni");
    }

    private NativeProbe() {}

    static native byte[] runReport();

    static native byte[] runExp1Report();
}
