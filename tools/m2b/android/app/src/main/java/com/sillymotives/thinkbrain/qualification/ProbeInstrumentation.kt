package com.sillymotives.thinkbrain.qualification

import android.Manifest
import android.app.Activity
import android.app.Instrumentation
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.provider.Settings
import org.json.JSONObject
import java.io.File

class ProbeInstrumentation : Instrumentation() {
    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    override fun onStart() {
        val result = Bundle()
        val reportFile = File(targetContext.filesDir, "landfall-report.json")
        val evidenceFile = File(targetContext.filesDir, "landfall-evidence.json")
        try {
            check(!reportFile.exists() || reportFile.delete())
            check(!evidenceFile.exists() || evidenceFile.delete())
            @Suppress("DEPRECATION")
            val info = targetContext.packageManager.getPackageInfo(
                targetContext.packageName, PackageManager.GET_PERMISSIONS
            )
            check(Manifest.permission.INTERNET !in (info.requestedPermissions ?: emptyArray()))
            check(targetContext.checkSelfPermission(Manifest.permission.INTERNET) ==
                PackageManager.PERMISSION_DENIED)
            check(Settings.Global.getInt(targetContext.contentResolver,
                Settings.Global.AIRPLANE_MODE_ON, 0) == 1) { "Enable airplane mode" }
            check(Settings.Global.getInt(targetContext.contentResolver,
                Settings.Global.WIFI_ON, 0) == 0) { "Disable Wi-Fi" }
            val started = SystemClock.elapsedRealtimeNanos()
            val report = NativeProbe.runReport()
            val elapsedMs = (SystemClock.elapsedRealtimeNanos() - started) / 1_000_000.0
            val parsed = JSONObject(report.toString(Charsets.UTF_8))
            check(parsed.getJSONArray("traces").length() == 12)
            check(parsed.getJSONArray("unsigned").getString(2) == "18446744073709551615")
            check(parsed.getJSONArray("signed").getString(0) == "-9223372036854775808")
            check(parsed.getJSONArray("signed").getString(4) == "9223372036854775807")
            reportFile.writeBytes(report)
            evidenceFile.writeText(JSONObject()
                .put("native_load_and_replay_ms", elapsedMs)
                .put("report_bytes", report.size)
                .put("abis", org.json.JSONArray(Build.SUPPORTED_ABIS.toList()))
                .put("sdk", Build.VERSION.SDK_INT)
                .put("airplane_mode", true)
                .put("wifi_off", true)
                .put("internet_permission", false)
                .put("fixture_seed_runs", 12)
                .toString())
            result.putString("stream", "\nLANDFALL_PASS\n")
            finish(Activity.RESULT_OK, result)
        } catch (e: Exception) {
            result.putString("stream", "\nLANDFALL_FAIL: " + e.toString() + "\n")
            finish(Activity.RESULT_CANCELED, result)
        } catch (e: LinkageError) {
            result.putString("stream", "\nLANDFALL_FAIL: " + e.toString() + "\n")
            finish(Activity.RESULT_CANCELED, result)
        }
    }
}
