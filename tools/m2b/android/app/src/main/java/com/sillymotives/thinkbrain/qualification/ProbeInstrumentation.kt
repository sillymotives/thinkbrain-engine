package com.sillymotives.thinkbrain.qualification

import android.Manifest
import android.app.Activity
import android.app.Instrumentation
import android.content.pm.PackageManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Bundle
import android.os.Process
import android.os.SystemClock
import android.provider.Settings
import org.json.JSONObject
import java.io.File

class ProbeInstrumentation : Instrumentation() {
    private var mode = "offline-emulator"

    override fun onCreate(arguments: Bundle?) {
        mode = arguments?.getString("mode") ?: "offline-emulator"
        super.onCreate(arguments)
        start()
    }

    override fun onStart() {
        val result = Bundle()
        val reportFile = File(targetContext.filesDir, "landfall-report.json")
        val evidenceFile = File(targetContext.filesDir, "landfall-evidence.json")
        val exp1ReportFile = File(targetContext.filesDir, "landfall-exp1-report.json")
        try {
            check(!reportFile.exists() || reportFile.delete())
            check(!evidenceFile.exists() || evidenceFile.delete())
            check(!exp1ReportFile.exists() || exp1ReportFile.delete())
            @Suppress("DEPRECATION")
            val info = targetContext.packageManager.getPackageInfo(
                targetContext.packageName, PackageManager.GET_PERMISSIONS
            )
            check(Manifest.permission.INTERNET !in (info.requestedPermissions ?: emptyArray()))
            check(targetContext.checkSelfPermission(Manifest.permission.INTERNET) ==
                PackageManager.PERMISSION_DENIED)
            val airplaneSetting = Settings.Global.getInt(
                targetContext.contentResolver, Settings.Global.AIRPLANE_MODE_ON, -1
            )
            // WIFI_ON is a persisted policy, not a boolean radio state.
            val wifiState = checkNotNull(
                targetContext.getSystemService(WifiManager::class.java)
            ).wifiState
            val airplaneMode = airplaneSetting == 1
            val wifiOff = wifiState == WifiManager.WIFI_STATE_DISABLED
            val process64Bit = Process.is64Bit()
            when (mode) {
                "offline-emulator" -> {
                    check(airplaneMode) { "Enable airplane mode" }
                    check(wifiOff) { "Wi-Fi must be disabled, actual state=" + wifiState }
                }
                "physical-arm64" -> {
                    check(Build.SUPPORTED_ABIS.firstOrNull() == "arm64-v8a" && process64Bit) {
                        "Physical qualification requires a 64-bit ARM Android process"
                    }
                }
                else -> error("Unknown qualification mode: " + mode)
            }
            val started = SystemClock.elapsedRealtimeNanos()
            val report = NativeProbe.runReport()
            val elapsedMs = (SystemClock.elapsedRealtimeNanos() - started) / 1_000_000.0
            val parsed = JSONObject(report.toString(Charsets.UTF_8))
            check(parsed.getJSONArray("traces").length() == 12)
            check(parsed.getJSONArray("unsigned").getString(2) == "18446744073709551615")
            check(parsed.getJSONArray("signed").getString(0) == "-9223372036854775808")
            check(parsed.getJSONArray("signed").getString(4) == "9223372036854775807")
            reportFile.writeBytes(report)
            val exp1Started = SystemClock.elapsedRealtimeNanos()
            val exp1 = NativeProbe.runExp1Report()
            val exp1Ms = (SystemClock.elapsedRealtimeNanos() - exp1Started) / 1_000_000.0
            val exp1Parsed = JSONObject(exp1.toString(Charsets.UTF_8))
            check(exp1Parsed.getString("probe") == "m3-exp1-overlay")
            check(exp1Parsed.getString("profile") ==
                "afef11d8c902fd8b8d4e458d5b71bca6f136b99471284ad1a7711d4ed9df6c36")
            check(exp1Parsed.getJSONArray("traces").length() == 2)
            exp1ReportFile.writeBytes(exp1)
            evidenceFile.writeText(JSONObject()
                .put("native_load_and_replay_ms", elapsedMs)
                .put("report_bytes", report.size)
                .put("abis", org.json.JSONArray(Build.SUPPORTED_ABIS.toList()))
                .put("sdk", Build.VERSION.SDK_INT)
                .put("mode", mode)
                .put("process_64_bit", process64Bit)
                .put("airplane_mode", airplaneMode)
                .put("wifi_off", wifiOff)
                .put("wifi_radio_state", wifiState)
                .put("internet_permission", false)
                .put("fixture_seed_runs", 12)
                .put("exp1_report_bytes", exp1.size)
                .put("exp1_replay_ms", exp1Ms)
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
