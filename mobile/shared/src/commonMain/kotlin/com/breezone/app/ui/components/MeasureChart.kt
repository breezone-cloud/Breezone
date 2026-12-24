package com.breezone.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.breezone.app.data.Periods
import com.breezone.app.resources.Res
import com.breezone.app.resources.zone_history_empty
import com.breezone.app.resources.zone_history_loading
import com.breezone.app.ui.clock
import com.breezone.app.ui.day
import com.breezone.app.ui.decimalSeparator
import com.breezone.app.ui.formatTemp
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.screens.formatPower
import com.patrykandpatrick.vico.multiplatform.cartesian.CartesianChartHost
import com.patrykandpatrick.vico.multiplatform.cartesian.Zoom
import com.patrykandpatrick.vico.multiplatform.cartesian.axis.Axis
import com.patrykandpatrick.vico.multiplatform.cartesian.axis.HorizontalAxis
import com.patrykandpatrick.vico.multiplatform.cartesian.axis.VerticalAxis
import com.patrykandpatrick.vico.multiplatform.cartesian.data.CartesianChartModelProducer
import com.patrykandpatrick.vico.multiplatform.cartesian.data.CartesianLayerRangeProvider
import com.patrykandpatrick.vico.multiplatform.cartesian.data.CartesianValueFormatter
import com.patrykandpatrick.vico.multiplatform.cartesian.data.lineSeries
import com.patrykandpatrick.vico.multiplatform.cartesian.layer.LineCartesianLayer
import com.patrykandpatrick.vico.multiplatform.cartesian.layer.rememberLine
import com.patrykandpatrick.vico.multiplatform.cartesian.layer.rememberLineCartesianLayer
import com.patrykandpatrick.vico.multiplatform.cartesian.rememberCartesianChart
import com.patrykandpatrick.vico.multiplatform.cartesian.rememberVicoScrollState
import com.patrykandpatrick.vico.multiplatform.cartesian.rememberVicoZoomState
import com.patrykandpatrick.vico.multiplatform.common.Fill
import org.jetbrains.compose.resources.stringResource
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.round
import kotlin.math.roundToInt

/** A curve of a [MeasureChart]: `[ts, value]` points. */
data class MeasureCurve(
    /** Its own on the chart: "12.humidity". */
    val id: String,
    val label: String,
    val unit: String,
    val color: Color,
    val points: List<List<Double>>,
    /** What was asked, or the outdoors: beside what is measured. */
    val dashed: Boolean = false,
    /** Holds its value until the next one. */
    val step: Boolean = false,
    /** Starts hidden: its legend shows it. */
    val off: Boolean = false,
)

/** A value of a measure with its unit. */
fun measureText(v: Double, unit: String): String = when (unit) {
    "W" -> (if (v <= -0.5) "-" else "") + formatPower(v)
    "°C" -> formatTemp(v)
    else -> {
        val n = if (abs(v) >= 100 || unit == "%") v.roundToInt().toString() else ((v * 10).roundToInt() / 10.0).toString().replace('.', decimalSeparator())
        if (unit.isEmpty()) n else "$n\u00a0$unit"
    }
}

/** The scale of an axis: a percentage whole, a power from zero, anything else around its values. */
internal fun measureScale(unit: String, values: List<Double>): Pair<Double, Double> {
    val min = values.minOrNull() ?: 0.0
    val max = values.maxOrNull() ?: 0.0
    return when (unit) {
        "%" -> 0.0 to 100.0
        "W" -> minOf(0.0, min) to maxOf(10.0, max * 1.1)
        else -> floor(min - 0.5) to ceil(max + 0.5)
    }
}

private const val HOUR = 3600L

/**
 * Curves over the [hours] before [now], an axis on each side for two units, and their legend, which
 * shows or hides each. The time goes up to [now]: a curve that stops before shows that its device
 * stopped answering.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun MeasureChart(curves: List<MeasureCurve>, hours: Int, now: Long, loading: Boolean, modifier: Modifier = Modifier) {
    // The curves switched against how they start.
    var toggled by remember { mutableStateOf(emptySet<String>()) }
    val drawn = curves.filter { it.points.size >= 2 }
    if (drawn.isEmpty()) {
        Muted(stringResource(if (loading) Res.string.zone_history_loading else Res.string.zone_history_empty), modifier)
        return
    }
    val hidden = { c: MeasureCurve -> c.off != (c.id in toggled) }
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val shown = drawn.filterNot(hidden)
        // Other curves are another chart: its layers and its model always go together.
        if (shown.isEmpty()) Box(Modifier.fillMaxWidth().height(CHART_HEIGHT)) else key(shown.map { it.id }, hours) { Curves(shown, hours, now) }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            drawn.forEach { c ->
                FilterChip(
                    selected = !hidden(c),
                    onClick = { toggled = if (c.id in toggled) toggled - c.id else toggled + c.id },
                    leadingIcon = { Box(Modifier.size(10.dp).background(c.color, CircleShape)) },
                    label = { Text("${c.label} ${measureText(c.points.last()[1], c.unit)}") },
                )
            }
        }
    }
}

private val CHART_HEIGHT = 200.dp

@Composable
private fun Curves(curves: List<MeasureCurve>, hours: Int, now: Long) {
    // From a full hour, so that the hours below are round.
    val from = (now - hours * HOUR).let { it - it % HOUR }
    val units = curves.map { it.unit }.distinct().take(2)
    val byUnit = remember(curves, from) {
        units.map { u -> curves.filter { it.unit == u }.map { c -> c to c.points.filter { it[0] >= from } }.filter { it.second.isNotEmpty() } }
    }
    // A period without a reading yet (its device has been silent since before).
    if (byUnit.any { it.isEmpty() }) {
        Box(Modifier.fillMaxWidth().height(CHART_HEIGHT))
        return
    }
    val producer = remember { CartesianChartModelProducer() }
    LaunchedEffect(byUnit) {
        producer.runTransaction {
            byUnit.forEach { group ->
                lineSeries { group.forEach { (_, points) -> series(points.map { round((it[0] - from) / 36.0) / 100 }, points.map { it[1] }) } }
            }
        }
    }
    val end = (now - from) / HOUR.toDouble()
    val layers = byUnit.mapIndexed { i, group ->
        val lines = group.map { (c, _) ->
            LineCartesianLayer.rememberLine(
                fill = LineCartesianLayer.LineFill.single(Fill(c.color)),
                stroke = if (c.dashed) LineCartesianLayer.LineStroke.Dashed(thickness = 1.5.dp, dashLength = 5.dp, gapLength = 4.dp)
                else LineCartesianLayer.LineStroke.Continuous(thickness = 2.dp),
                pointConnector = if (c.step) StepConnector else LineCartesianLayer.PointConnector.cubic(),
            )
        }
        val (min, max) = measureScale(units[i], group.flatMap { (_, points) -> points.map { it[1] } })
        rememberLineCartesianLayer(
            lineProvider = remember(lines) { LineCartesianLayer.LineProvider.series(lines) },
            pointSpacing = 3.dp,
            rangeProvider = remember(min, max, end) { CartesianLayerRangeProvider.fixed(minX = 0.0, maxX = end, minY = min, maxY = max) },
            verticalAxisPosition = if (i == 0) Axis.Position.Vertical.Start else Axis.Position.Vertical.End,
        )
    }
    val timeFormatter = remember(from, hours) {
        CartesianValueFormatter { _, x, _ ->
            val ts = from + (x * HOUR).toLong()
            when {
                hours <= Periods.DAY -> clock(ts)
                hours <= Periods.YEAR -> day(ts).dropLast(5)
                else -> day(ts).takeLast(7)
            }
        }
    }
    val marker = rememberTextMarker(byUnit, from) { x ->
        val ts = from + (x * HOUR).toLong()
        val at = byUnit.flatten().map { (c, points) -> c to points.minBy { abs(it[0] - ts) } }
        buildString {
            append(if (hours <= Periods.DAY) clock(ts) else if (hours <= Periods.MONTH) "${day(ts).dropLast(5)} ${clock(ts)}" else day(ts))
            // Not the last value of a curve that stopped long before.
            at.filter { (_, p) -> abs(p[0] - ts) <= 2L * Periods.bucket(hours) }.forEach { (c, p) -> append("\n${c.label} ${measureText(p[1], c.unit)}") }
        }
    }
    CartesianChartHost(
        chart = rememberCartesianChart(
            *layers.toTypedArray(),
            startAxis = VerticalAxis.rememberStart(
                label = rememberAxisLabel(),
                valueFormatter = remember(units[0]) { CartesianValueFormatter { _, y, _ -> axisText(y, units[0]) } },
                line = null,
                tick = null,
                itemPlacer = remember { VerticalAxis.ItemPlacer.count({ 3 }) },
            ),
            endAxis = units.getOrNull(1)?.let { unit ->
                VerticalAxis.rememberEnd(
                    label = rememberAxisLabel(),
                    valueFormatter = remember(unit) { CartesianValueFormatter { _, y, _ -> axisText(y, unit) } },
                    line = null,
                    tick = null,
                    guideline = null,
                    itemPlacer = remember { VerticalAxis.ItemPlacer.count({ 3 }) },
                )
            },
            bottomAxis = HorizontalAxis.rememberBottom(
                label = rememberAxisLabel(),
                valueFormatter = timeFormatter,
                guideline = null,
                itemPlacer = remember(hours) {
                    HorizontalAxis.ItemPlacer.aligned(
                        spacing = {
                            when {
                                hours <= Periods.DAY -> 6
                                hours <= Periods.WEEK -> 24
                                hours <= Periods.MONTH -> 24 * 7
                                hours <= Periods.YEAR -> 24 * 60
                                else -> 24 * 365
                            }
                        },
                    )
                },
            ),
            marker = marker,
            getXStep = { _, _, _ -> 1.0 },
        ),
        modelProducer = producer,
        modifier = Modifier.fillMaxWidth().height(CHART_HEIGHT),
        scrollState = rememberVicoScrollState(scrollEnabled = false),
        zoomState = rememberVicoZoomState(zoomEnabled = false, initialZoom = Zoom.Content),
        animateIn = false,
    )
}

private fun axisText(y: Double, unit: String) = if (unit == "°C" && y == round(y)) formatTemp(y, 0) else measureText(y, unit)
