package com.breezone.app.ui

import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.breezone.app.data.DayStats
import com.breezone.app.ui.components.DailyTemperatureChart
import com.breezone.app.ui.components.EnergyBar
import com.breezone.app.ui.components.EnergyBarsChart
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlin.test.Test

/**
 * A shorter period chosen: the axis has the new labels while the chart still draws the former bars.
 * The chart library throws on an empty label.
 */
@OptIn(ExperimentalTestApi::class)
class ChartPeriodTest {
    private val size = Modifier.width(320.dp).height(170.dp)

    private fun shorten(chart: @Composable (Int) -> Unit) = runComposeUiTest {
        var count by mutableIntStateOf(30)
        setContent { chart(count) }
        repeat(3) {
            // The model is prepared on another thread: wait until it is drawn.
            waitForIdle()
            runBlocking { delay(300) }
            waitForIdle()
            count = if (count == 30) 7 else 30
        }
        waitForIdle()
    }

    @Test
    fun energyBars() = shorten { n ->
        EnergyBarsChart(List(n) { EnergyBar("${it + 1}/12", 5.0 + it, 2.0) }, Color.Red, Color.Yellow, size)
    }

    @Test
    fun dailyTemperatures() = shorten { n ->
        DailyTemperatureChart(List(n) { DayStats(day = "2026-12-${(it + 1).toString().padStart(2, '0')}", minTemp = 18.0, maxTemp = 21.0, avgTemp = 19.5) }, size)
    }
}
