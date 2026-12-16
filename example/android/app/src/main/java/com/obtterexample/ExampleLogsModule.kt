package com.obtterexample

import android.util.Log
import com.facebook.react.ReactPackage
import com.facebook.react.bridge.NativeModule
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.bridge.ReactContextBaseJavaModule
import com.facebook.react.bridge.ReactMethod
import com.facebook.react.bridge.UiThreadUtil
import com.facebook.react.uimanager.ViewManager

/** Escreve logs nativos de propósito, para validar a captura do obtter. */
class ExampleLogsModule(context: ReactApplicationContext) : ReactContextBaseJavaModule(context) {

    override fun getName(): String = "ExampleLogs"

    /** Um log de cada nível, uma pilha e um na thread principal. */
    @ReactMethod
    fun sample() {
        Log.v(TAG, "verbose: detalhe interno")
        Log.d(TAG, "debug: carrinho com 3 itens")
        Log.i(TAG, "info: pagamento confirmado ✅ · 東京")
        Log.w(TAG, "aviso: resposta lenta (2,4 s)")
        Log.e(TAG, "erro: falha ao carregar a imagem", IllegalStateException("HTTP 404"))
        Log.println(Log.ASSERT, TAG, "fatal: estado impossível")
        UiThreadUtil.runOnUiThread { Log.i(TAG, "na thread principal") }
    }

    @ReactMethod
    fun burst(count: Int) {
        repeat(count) { Log.d("ExampleBurst", "linha ${it + 1} de $count") }
    }

    /** Derruba o app com uma exceção na thread principal. */
    @ReactMethod
    fun crash() {
        UiThreadUtil.runOnUiThread { throw IllegalStateException("crash de teste do obtter") }
    }

    companion object {
        private const val TAG = "ExampleLogs"
    }
}

class ExampleLogsPackage : ReactPackage {
    @Suppress("OVERRIDE_DEPRECATION", "DEPRECATION")
    override fun createNativeModules(reactContext: ReactApplicationContext): List<NativeModule> =
        listOf(ExampleLogsModule(reactContext))

    override fun createViewManagers(reactContext: ReactApplicationContext): List<ViewManager<*, *>> =
        emptyList()
}
