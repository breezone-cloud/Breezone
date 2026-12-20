package com.breezone.app.ui.home

import androidx.compose.ui.graphics.Color
import coil3.Image
import coil3.toBitmap

actual fun Image.meanColor(): Color? = runCatching {
    val bitmap = toBitmap()
    if (bitmap.width <= 0 || bitmap.height <= 0) return@runCatching null
    var r = 0
    var g = 0
    var b = 0
    for (x in 0 until 8) for (y in 0 until 8) {
        val p = bitmap.getColor(x * bitmap.width / 8, y * bitmap.height / 8)
        r += (p shr 16) and 0xff
        g += (p shr 8) and 0xff
        b += p and 0xff
    }
    Color(r / 64, g / 64, b / 64)
}.getOrNull()
