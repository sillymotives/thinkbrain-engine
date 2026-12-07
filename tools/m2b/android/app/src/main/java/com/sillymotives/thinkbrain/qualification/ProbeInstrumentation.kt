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
            val process64Bit = Process.is64Bit()
            val wifiManager = checkNotNull(
                targetContext.getSystemService(WifiManager::class.java)
            )
            fun airplaneEnabled(): Boolean = Settings.Global.getInt(
                targetContext.contentResolver, Settings.Global.AIRPLANE_MODE_ON, -1
            ) == 1

            // Shell status and WifiManager may briefly disagree during emulator boot.
            // Require a stable interval of the actual app-visible radio state before
            // entering native replay. Never toggle radios from instrumentation.
            var airplaneMode = airplaneEnabled()
            var wifiState = wifiManager.wifiState
            var radioWaitMs = 0L
            when (mode) {
                "offline-emulator" -> {
                    val startedWaiting = SystemClock.elapsedRealtime()
                    var stableSince: Long? = null
                    while (true) {
                        airplaneMode = airplaneEnabled()
                        wifiState = wifiManager.wifiState
                        val now = SystemClock.elapsedRealtime()
                        radioWaitMs = now - startedWaiting
                        if (airplaneMode && wifiState == WifiManager.WIFI_STATE_DISABLED) {
                            val since = stableSince ?: now
                            stableSince = since
                            if (now - since >= 2_000L) break
                        } else {
                            stableSince = null
                        }
                        check(radioWaitMs < 30_000L) {
                            "Offline radio state did not settle: airplane=" +
                                airplaneMode + ", wifiState=" + wifiState
                        }
                        SystemClock.sleep(250)
                    }
                }
                "physical-arm64" -> {
                    check(Build.SUPPORTED_ABIS.firstOrNull() == "arm64-v8a" && process64Bit) {
                        "Physical qualification requires a 64-bit ARM Android process"
                    }
                }
                else -> error("Unknown qualification mode: " + mode)
            }
            val wifiOff = wifiState == WifiManager.WIFI_STATE_DISABLED
            val started = SystemClock.elapsedRealtimeNanos()
            val report = NativeProbe.runReport()
            val elapsedMs = (SystemClock.elapsedRealtimeNanos() - started) / 1_000_000.0
            if (mode == "offline-emulator") {
                check(airplaneEnabled()) { "Airplane mode changed during replay" }
                check(wifiManager.wifiState == WifiManager.WIFI_STATE_DISABLED) {
                    "Wi-Fi changed during replay, actual state=" + wifiManager.wifiState
                }
            }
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
                .put("mode", mode)
                .put("process_64_bit", process64Bit)
                .put("airplane_mode", airplaneMode)
                .put("wifi_off", wifiOff)
                .put("wifi_radio_state", wifiState)
                .put("radio_settle_ms", radioWaitMs)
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
