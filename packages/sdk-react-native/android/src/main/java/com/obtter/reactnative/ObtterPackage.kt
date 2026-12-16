package com.obtter.reactnative

import com.facebook.react.ReactPackage
import com.facebook.react.bridge.NativeModule
import com.facebook.react.bridge.ReactApplicationContext
import com.facebook.react.uimanager.ViewManager

/**
 * Pacote no formato clássico: funciona da 0.72 em diante e, na arquitetura nova,
 * pela camada de compatibilidade do React Native.
 */
class ObtterPackage : ReactPackage {
    @Suppress("OVERRIDE_DEPRECATION", "DEPRECATION")
    override fun createNativeModules(reactContext: ReactApplicationContext): List<NativeModule> =
        listOf(ObtterPerformanceModule(reactContext), ObtterLogsModule(reactContext))

    override fun createViewManagers(reactContext: ReactApplicationContext): List<ViewManager<*, *>> =
        emptyList()
}
