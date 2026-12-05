/* Internal probe bridge only. No raw addresses cross the managed boundary. */
#include <jni.h>
#include <stdint.h>
#include <stddef.h>

extern uint32_t tb_m2a_probe_run(void);
extern int32_t tb_m2a_probe_byte(uint32_t index);
extern uint32_t tb_m3_exp1_probe_run(void);
extern int32_t tb_m3_exp1_probe_byte(uint32_t index);

static jbyteArray fail(JNIEnv *env) {
    jclass cls = (*env)->FindClass(env, "java/lang/IllegalStateException");
    if (cls != NULL) {
        (*env)->ThrowNew(env, cls, "Rust qualification report invalid");
    }
    return NULL;
}

static jbyteArray read_report(JNIEnv *env, uint32_t (*run)(void),
                              int32_t (*byte_at)(uint32_t)) {
    const uint32_t length = run();
    if (length == 0 || length > 32u * 1024u * 1024u) {
        return fail(env);
    }
    jbyteArray result = (*env)->NewByteArray(env, (jsize)length);
    if (result == NULL) {
        return NULL; /* JVM has raised an allocation exception. */
    }

    /* The Rust report is thread-local; execute and read on this same thread. */
    jbyte buffer[4096];
    for (uint32_t offset = 0; offset < length;) {
        uint32_t count = length - offset;
        if (count > sizeof buffer) {
            count = sizeof buffer;
        }
        for (uint32_t i = 0; i < count; ++i) {
            int32_t value = byte_at(offset + i);
            if (value < 0 || value > 255) {
                return fail(env);
            }
            buffer[i] = (jbyte)(uint8_t)value;
        }
        (*env)->SetByteArrayRegion(env, result, (jsize)offset, (jsize)count, buffer);
        if ((*env)->ExceptionCheck(env)) {
            return NULL;
        }
        offset += count;
    }
    if (byte_at(length) != -1) {
        return fail(env);
    }
    return result;
}

JNIEXPORT jbyteArray JNICALL
Java_com_sillymotives_thinkbrain_qualification_NativeProbe_runReport(
    JNIEnv *env, jclass unused) {
    (void)unused;
    return read_report(env, tb_m2a_probe_run, tb_m2a_probe_byte);
}

JNIEXPORT jbyteArray JNICALL
Java_com_sillymotives_thinkbrain_qualification_NativeProbe_runExp1Report(
    JNIEnv *env, jclass unused) {
    (void)unused;
    return read_report(env, tb_m3_exp1_probe_run, tb_m3_exp1_probe_byte);
}
