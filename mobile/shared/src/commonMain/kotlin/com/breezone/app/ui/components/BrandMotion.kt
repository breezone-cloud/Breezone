package com.breezone.app.ui.components

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.breezone.app.ui.theme.Fz

/** The gusts of the logo, each on its own so that one blows after the other (`GUSTS` in `web/src/components/brand.tsx`). */
private val GUSTS = listOf(
    "M9.8 4.4A2 2 0 1 1 11 8H2",
    "M17.5 8a2.5 2.5 0 1 1 2 4H2",
    "M12.8 19.6A2 2 0 1 0 14 16H2",
)
private const val GUST_BOX = 24f
private const val GUST_DELAY = 0.075f
private val Ease = CubicBezierEasing(0.42f, 0f, 0.58f, 1f)

/** The moving logo of the web (`BrandLoader`): gusts blowing through a turning disc. */
@Composable
fun BrandMotion(modifier: Modifier = Modifier, size: Dp = 96.dp) {
    val motion = rememberInfiniteTransition()
    val turn by motion.animateFloat(0f, 360f, infiniteRepeatable(tween(6_000, easing = LinearEasing)))
    val breath by motion.animateFloat(0f, 1f, infiniteRepeatable(tween(2_400, easing = Ease), RepeatMode.Reverse))
    val wind by motion.animateFloat(0f, 1f, infiniteRepeatable(tween(2_400, easing = LinearEasing)))
    val primary = MaterialTheme.colorScheme.primary
    val ink = MaterialTheme.colorScheme.onPrimary
    val cool = Fz.colors.cool
    val heat = Fz.colors.heat
    Spacer(
        modifier.size(size).drawWithCache {
            val radius = this.size.minDimension / 2
            val center = Offset(this.size.width / 2, this.size.height / 2)
            val disc = Path().apply { addOval(Rect(center, radius)) }
            val colors = Brush.sweepGradient(listOf(cool, primary, heat, cool), center)
            val halo = Brush.radialGradient(listOf(primary.copy(alpha = 0.4f), Color.Transparent), center, radius * 1.5f)
            val gusts = GUSTS.map { PathParser().parsePathString(it).toPath() }
            val stroke = Stroke(2.4f, cap = StrokeCap.Round, join = StrokeJoin.Round)
            val box = this.size.minDimension * 0.55f
            val corner = center - Offset(box / 2, box / 2)
            onDrawBehind {
                scale(0.9f + 0.35f * breath, center) {
                    drawCircle(halo, radius * 1.5f, center, alpha = 0.4f + 0.6f * breath)
                }
                clipPath(disc) {
                    rotate(turn, center) { drawRect(colors, center - Offset(radius, radius), Size(radius * 2, radius * 2)) }
                    gusts.forEachIndexed { i, gust ->
                        // Half a cycle ahead: it starts, and stays when the phone removes animations, with the whole logo.
                        val (shift, alpha) = gustAt((wind + 0.5f - i * GUST_DELAY) % 1f)
                        withTransform({
                            translate(corner.x + shift * box, corner.y)
                            scale(box / GUST_BOX, box / GUST_BOX, Offset.Zero)
                        }) { drawPath(gust, ink, alpha, stroke) }
                    }
                }
            }
        },
    )
}

/** Shift (in widths of the logo) and opacity of a gust: it comes in from the left, rests, leaves to the right. */
private fun gustAt(progress: Float): Pair<Float, Float> = when {
    progress < 0.3f -> Ease.transform(progress / 0.3f).let { -0.45f * (1 - it) to it }
    progress <= 0.7f -> 0f to 1f
    else -> Ease.transform((progress - 0.7f) / 0.3f).let { 0.45f * it to 1 - it }
}
