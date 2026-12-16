package com.obtter.reactnative

import android.content.Context
import android.os.Build
import android.os.SystemClock
import com.facebook.react.bridge.Arguments
import com.facebook.react.bridge.Promise
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReactContextBaseJavaModule
import com.facebook.react.bridge.ReactMethod
import java.io.BufferedReader
import java.io.InputStreamReader
import java.util.ArrayDeque
import java.util.Locale

/**
 * Lê o logcat do próprio processo e guarda as linhas cruas; o SDK em JS as interpreta e agrupa.
 * O leitor é do processo, não do módulo: sobrevive ao reload do JS, que recria o módulo, e
 * retoma de onde parou, sem repetir linhas.
 */
class ObtterLogsModule(context: ReactApplicationContext) : ReactContextBaseJavaModule(context) {

    override fun getName(): String = NAME

    @ReactMethod
    fun start(promise: Promise) {
        // `logcat --pid` só existe a partir do Android 7.0.
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.N) {
            promise.reject("obtter_unsupported", "Precisa do Android 7.0 ou mais novo.")
            return
        }
        try {
            LogcatReader.start()
            promise.resolve(null)
        } catch (error: Exception) {
            promise.reject("obtter_start_failed", "Falha ao iniciar o logcat: ${error.message}", error)
        }
    }

    @ReactMethod
    fun stop() {
        LogcatReader.stop()
    }

    @ReactMethod
    fun drain(promise: Promise) {
        try {
            val (lines, dropped) = LogcatReader.drain(MAX_DRAIN)
            val array = Arguments.createArray()
            lines.forEach(array::pushString)
            val result = Arguments.createMap()
            result.putArray("lines", array)
            result.putDouble("dropped", dropped.toDouble())
            promise.resolve(result)
        } catch (error: Exception) {
            promise.reject("obtter_drain_failed", error)
        }
    }

    /**
     * Linhas do buffer de crash escritas por execuções anteriores do app, posteriores à marca
     * guardada. A marca avança, então cada crash é entregue uma vez só.
     */
    @ReactMethod
    fun readCrashes(promise: Promise) {
        try {
            val prefs = reactApplicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            val mark = prefs.getLong(CRASH_MARK, 0L)
            val command = mutableListOf("logcat", "-b", "crash") + LogcatReader.FORMAT
            // `-t <hora>` implica `-d`: lê e termina.
            val since = if (mark > 0) listOf("-t", formatKey(mark)) else listOf("-d")
            val myPid = android.os.Process.myPid().toString()
            var newest = mark
            val lines = Arguments.createArray()
            var count = 0
            runLogcat(command + since) { line ->
                val key = timeKey(line) ?: return@runLogcat
                if (key <= mark || pidOf(line) == myPid || count >= MAX_DRAIN) return@runLogcat
                lines.pushString(line)
                count++
                if (key > newest) newest = key
            }
            if (newest > mark) prefs.edit().putLong(CRASH_MARK, newest).apply()
            val result = Arguments.createMap()
            result.putArray("lines", lines)
            promise.resolve(result)
        } catch (error: Exception) {
            promise.reject("obtter_crashes_failed", error)
        }
    }

    override fun invalidate() {
        LogcatReader.stop()
        super.invalidate()
    }

    companion object {
        const val NAME = "ObtterLogs"
        private const val MAX_DRAIN = 2000
        private const val PREFS = "obtter"
        private const val CRASH_MARK = "crashMark"
    }
}

/** Um processo `logcat` por vez, lendo numa thread própria. */
private object LogcatReader {
    /** Hora em segundos com microssegundos, pid, tid, nível e tag em cada linha. */
    val FORMAT = listOf("-v", "threadtime", "-v", "epoch", "-v", "usec")

    private const val MAX_LINES = 20_000
    private const val MAX_CHARS = 4 * 1024 * 1024

    private val lock = Any()
    private val lines = ArrayDeque<String>()
    private var chars = 0
    private var dropped = 0L
    private var process: Process? = null

    /** Última hora lida (µs desde a época) e quantas linhas tinham essa hora. */
    private var lastKey = 0L
    private var lastKeyCount = 0
    /** Na retomada, linhas com esta hora ainda a pular, porque já foram lidas. */
    private var skipKey = 0L
    private var skipCount = 0

    fun start() {
        synchronized(lock) {
            if (process != null) return
            val since = if (lastKey > 0) formatKey(lastKey) else processStart()
            skipKey = lastKey
            skipCount = lastKeyCount
            val pid = android.os.Process.myPid().toString()
            val started = launch(FORMAT + listOf("--pid", pid, "-T", since))
                ?: launch(listOf("-v", "threadtime", "-v", "epoch", "--pid", pid, "-T", since))
                ?: throw IllegalStateException("o logcat terminou logo ao iniciar")
            process = started
            Thread({ read(started) }, "obtter-logcat").apply {
                isDaemon = true
                start()
            }
        }
    }

    /** Inicia o logcat; `null` se ele recusar as opções e terminar na hora. */
    private fun launch(options: List<String>): Process? {
        val started = ProcessBuilder(listOf("logcat") + options).start()
        started.errorStream.close()
        Thread.sleep(150)
        val exited = try {
            started.exitValue()
            true
        } catch (running: IllegalThreadStateException) {
            false
        }
        return if (exited) null else started
    }

    fun stop() {
        val running = synchronized(lock) {
            val current = process
            process = null
            current
        }
        // A thread de leitura termina com o fim do stream.
        running?.destroy()
    }

    fun drain(max: Int): Pair<List<String>, Long> {
        synchronized(lock) {
            val out = ArrayList<String>(minOf(max, lines.size))
            while (out.size < max && lines.isNotEmpty()) {
                val line = lines.removeFirst()
                chars -= line.length
                out.add(line)
            }
            val lost = dropped
            dropped = 0
            return out to lost
        }
    }

    private fun read(source: Process) {
        try {
            BufferedReader(InputStreamReader(source.inputStream, Charsets.UTF_8)).use { reader ->
                while (true) add(source, reader.readLine() ?: break)
            }
        } catch (error: Exception) {
            // O processo foi encerrado por stop(), ou morreu com o app.
        }
    }

    private fun add(source: Process, line: String) {
        val key = timeKey(line)
        synchronized(lock) {
            if (process !== source) return
            if (key != null) {
                if (key < skipKey) return
                if (key == skipKey && skipCount > 0) {
                    skipCount--
                    return
                }
                if (key == lastKey) lastKeyCount++ else {
                    lastKey = key
                    lastKeyCount = 1
                }
            }
            lines.addLast(line)
            chars += line.length
            while (lines.size > MAX_LINES || chars > MAX_CHARS) {
                chars -= lines.removeFirst().length
                dropped++
            }
        }
    }

    /** Início do processo, um segundo antes por folga, no formato de `-T`. */
    private fun processStart(): String {
        val age = SystemClock.elapsedRealtime() - android.os.Process.getStartElapsedRealtime()
        val millis = System.currentTimeMillis() - age - 1000
        return String.format(Locale.US, "%d.%03d", millis / 1000, millis % 1000)
    }
}

/** Hora do começo da linha (`1764300000.123456`) em µs desde a época; `null` sem cabeçalho. */
internal fun timeKey(line: String): Long? {
    var start = 0
    while (start < line.length && line[start] == ' ') start++
    val dot = line.indexOf('.', start)
    if (dot <= start) return null
    var end = dot + 1
    while (end < line.length && line[end].isDigit()) end++
    val seconds = line.substring(start, dot).toLongOrNull() ?: return null
    val fraction = line.substring(dot + 1, end)
    if (fraction.isEmpty() || fraction.length > 6) return null
    return seconds * 1_000_000 + fraction.padEnd(6, '0').toLong()
}

internal fun formatKey(key: Long): String =
    String.format(Locale.US, "%d.%06d", key / 1_000_000, key % 1_000_000)

/** Segundo campo de uma linha `threadtime`. */
private fun pidOf(line: String): String? = line.trim().split(Regex("\\s+")).getOrNull(1)

private fun runLogcat(command: List<String>, onLine: (String) -> Unit) {
    val process = ProcessBuilder(command).start()
    process.errorStream.close()
    try {
        BufferedReader(InputStreamReader(process.inputStream, Charsets.UTF_8)).use { reader ->
            while (true) onLine(reader.readLine() ?: break)
        }
    } finally {
        process.destroy()
    }
}
