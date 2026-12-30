package com.breezone.app.ui.icons

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** The logo, as on the launcher and on the web (`web/public/favicon.svg`): the same colours in every theme. */
val BreezoneLogo: ImageVector by lazy {
    ImageVector.Builder("BreezoneLogo", 64.dp, 64.dp, 64f, 64f).apply {
        addPath(
            addPathNodes("M16 0h32a16 16 0 0 1 16 16v32a16 16 0 0 1 -16 16h-32a16 16 0 0 1 -16 -16v-32a16 16 0 0 1 16 -16z"),
            fill = Brush.linearGradient(
                0f to Color(0xFF4FA3E8),
                0.5f to Color(0xFF3CC6C9),
                1f to Color(0xFFF49A4A),
                start = Offset(0f, 64f),
                end = Offset(64f, 0f),
            ),
        )
        for (stream in listOf("M14 24h22a6 6 0 1 0 -6 -6", "M14 34h32a6 6 0 1 1 -6 6", "M14 44h14")) {
            addPath(addPathNodes(stream), stroke = SolidColor(Color(0xFF0F1B2D)), strokeLineWidth = 5f, strokeLineCap = StrokeCap.Round)
        }
    }.build()
}
