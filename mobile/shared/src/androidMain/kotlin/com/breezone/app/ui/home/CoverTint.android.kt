package com.breezone.app.ui.home

import android.graphics.Bitmap
import androidx.compose.ui.graphics.Color
import coil3.Image
import coil3.toBitmap

actual fun Image.meanColor(): Color? = runCatching {
    val full = toBitmap().let { if (it.config == Bitmap.Config.HARDWARE) it.copy(Bitmap.Config.ARGB_8888, false) else it }
    val small = Bitmap.createScaledBitmap(full, 8, 8, true)
    var r = 0
    var g = 0
    var b = 0
    for (x in 0 until 8) for (y in 0 until 8) {
        val p = small.getPixel(x, y)
        r += (p shr 16) and 0xff
        g += (p shr 8) and 0xff
        b += p and 0xff
    }
    Color(r / 64, g / 64, b / 64)
}.getOrNull()
