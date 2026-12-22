package com.breezone.app.data

import kotlin.test.Test
import kotlin.test.assertEquals

class HeaterModesTest {
    @Test
    fun the_modes_are_placed_on_the_time_of_the_curve_and_the_gaps_stay_empty() {
        val periods = listOf(ModePeriod(0, 150, "comfort"), ModePeriod(150, 150, "eco"), ModePeriod(175, 400, "frost"))
        assertEquals(
            listOf(ModeSpan("comfort", 0f, 0.5f), ModeSpan(null, 0.5f, 0.75f), ModeSpan("frost", 0.75f, 1f)),
            modeSpans(periods, 100, 200),
        )
        assertEquals(emptyList(), modeSpans(periods, 500, 600))
    }

    @Test
    fun an_older_server_tells_no_mode() {
        assertEquals(emptyList(), FzJson.decodeFromString(DeviceHistory.serializer(), """{"bucket":900,"series":{}}""").modes)
    }
}
