package com.breezone.app.ui

import com.breezone.app.data.ChargeNow
import com.breezone.app.data.ChargeStatus
import com.breezone.app.data.ChargingView
import com.breezone.app.ui.screens.awaitsCharge
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class ChargeAwaitedTest {
    private fun asked(state: String) = ChargingView(now = ChargeNow(amps = 32), status = ChargeStatus(state))

    @Test
    fun aChargeAskedNowIsAwaitedUntilItDrawsPower() {
        assertTrue(awaitsCharge(asked("now"), 0.0, justAsked = false))
        assertFalse(awaitsCharge(asked("now"), 6650.0, justAsked = false))
        assertFalse(awaitsCharge(asked("now"), 6650.0, justAsked = true))
    }

    @Test
    fun aChargerThatDoesNotStartIsNoLongerAwaited() {
        assertFalse(awaitsCharge(asked("stalled"), 0.0, justAsked = false))
        assertFalse(awaitsCharge(asked("manual"), 0.0, justAsked = false))
    }

    @Test
    fun whatTheServerSaidBeforeTheChargeDoesNotCountAtFirst() {
        assertTrue(awaitsCharge(asked("manual"), 0.0, justAsked = true))
    }

    @Test
    fun nothingIsAwaitedWithoutAChargeAskedNow() {
        assertFalse(awaitsCharge(null, 0.0, justAsked = true))
        assertFalse(awaitsCharge(ChargingView(status = ChargeStatus("waiting")), 0.0, justAsked = true))
        assertFalse(awaitsCharge(asked("now"), null, justAsked = false))
    }
}
