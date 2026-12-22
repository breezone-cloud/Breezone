package com.breezone.app.di

import com.breezone.app.data.SecureStore
import com.breezone.app.data.Telemetry
import com.breezone.app.data.startFirebase
import org.koin.mp.KoinPlatform
import kotlin.experimental.ExperimentalNativeApi

/** Swift entry point: `KoinIosKt.doInitKoinIos()` (Kotlin default arguments are not visible from Swift). */
@OptIn(ExperimentalNativeApi::class)
fun initKoinIos() {
    initKoin()
    // Started for a zone before the phone was ever unlocked, the choices of the user cannot be read.
    KoinPlatform.getKoin().get<Telemetry>().startFirebase(enabled = !Platform.isDebugBinary && KoinPlatform.getKoin().get<SecureStore>().readable)
}
