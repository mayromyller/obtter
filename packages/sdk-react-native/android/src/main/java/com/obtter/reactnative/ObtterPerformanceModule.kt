package com.obtter.reactnative

import android.content.Context
import android.hardware.display.DisplayManager
import android.os.Process
import android.os.SystemClock
import android.system.Os
import android.system.OsConstants
import android.view.Choreographer
import android.view.Display
import com.facebook.react.bridge.Arguments
import com.facebook.react.bridge.Promise
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReactContextBaseJavaModule
import com.facebook.react.bridge.ReactMethod
import com.facebook.react.bridge.UiThreadUtil
import java.io.File
import java.util.concurrent.atomic.AtomicLong

/**
 * Totais acumulados para o amostrador do SDK, que calcula as taxas em JavaScript:
 * quadros da thread principal, tempo de CPU do processo, memória residente e taxa da tela.
 */
class ObtterPerformanceModule(context: ReactApplicationContext) : ReactContextBaseJavaModule(context) {

    private val frames = AtomicLong(0)

    /** Lido e alterado só na thread principal. */
    private var counting = false

    private val frameCallback = object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
            if (!counting) return
            frames.incrementAndGet()
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    override fun getName(): String = NAME

    @ReactMethod
    fun start() {
        // `Choreographer.getInstance()` pertence à thread que chama; precisa ser a principal.
        UiThreadUtil.runOnUiThread {
            if (counting) return@runOnUiThread
            counting = true
            Choreographer.getInstance().postFrameCallback(frameCallback)
        }
    }

    @ReactMethod
    fun stop() {
        UiThreadUtil.runOnUiThread {
            counting = false
            Choreographer.getInstance().removeFrameCallback(frameCallback)
        }
    }

    @ReactMethod
    fun read(promise: Promise) {
        try {
            val reading = Arguments.createMap()
            reading.putDouble("frames", frames.get().toDouble())
            reading.putDouble("uptime", SystemClock.elapsedRealtimeNanos() / 1_000_000.0)
            reading.putDouble("cpuTime", Process.getElapsedCpuTime().toDouble())
            residentBytes()?.let { reading.putDouble("memory", it) }
            refreshRate()?.let { reading.putDouble("refreshRate", it) }
            promise.resolve(reading)
        } catch (error: Exception) {
            promise.reject("obtter_read_failed", error)
        }
    }

    override fun invalidate() {
        stop()
        super.invalidate()
    }

    /** Segundo campo de `/proc/self/statm`: páginas residentes. Leitura de microssegundos. */
    private fun residentBytes(): Double? = try {
        val pages = File("/proc/self/statm").readText().trim().split(' ')[1].toLong()
        (pages * Os.sysconf(OsConstants._SC_PAGESIZE)).toDouble()
    } catch (error: Exception) {
        null
    }

    private fun refreshRate(): Double? = try {
        val displays = reactApplicationContext.getSystemService(Context.DISPLAY_SERVICE) as DisplayManager
        displays.getDisplay(Display.DEFAULT_DISPLAY)?.refreshRate?.toDouble()
    } catch (error: Exception) {
        null
    }

    companion object {
        const val NAME = "ObtterPerformance"
    }
}
