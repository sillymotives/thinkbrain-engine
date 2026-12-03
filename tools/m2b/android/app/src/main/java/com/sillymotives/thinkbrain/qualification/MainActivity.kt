package com.sillymotives.thinkbrain.qualification

import android.app.Activity
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import java.security.MessageDigest
import kotlin.concurrent.thread

class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val status = TextView(this).apply {
            text = "Internal offline qualification. Six worlds, two seeds."
            textSize = 18f
        }
        val run = Button(this).apply { text = "Run Rust qualification" }
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(32, 64, 32, 32)
            addView(status)
            addView(run)
        }
        setContentView(layout)
        run.setOnClickListener {
            run.isEnabled = false
            status.text = "Executing native corpus..."
            thread(name = "thinkbrain-qualification") {
                val result = try {
                    val bytes = NativeProbe.runReport()
                    val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
                        .joinToString("") { "%02x".format(it.toInt() and 255) }
                    "Rust replay completed. Report bytes: " + bytes.size +
                        "\nSHA-256: " + digest + "\nCompare with CI reference for qualification."
                } catch (e: Exception) {
                    "Qualification failed: " + e.javaClass.simpleName
                } catch (e: LinkageError) {
                    "Native library could not load: " + e.javaClass.simpleName
                }
                runOnUiThread {
                    if (!isDestroyed) {
                        status.text = result
                        run.isEnabled = true
                    }
                }
            }
        }
    }
}
