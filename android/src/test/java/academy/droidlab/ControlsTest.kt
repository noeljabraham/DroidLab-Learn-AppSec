package academy.droidlab

import org.junit.Assert.*
import org.junit.Test

class ControlsTest {
    @Test fun quantityBoundaries() {
        for (bad in listOf("", "x", "0", "-1", "1.5", "6", "9999999999999")) {
            assertFalse(Controls.acceptsQuantity(bad, 5))
        }
        for (good in listOf("1", "5")) assertTrue(Controls.acceptsQuantity(good, 5))
        assertFalse(Controls.acceptsQuantity("1", 0))
    }

    @Test fun expiresAtBoundary() {
        assertTrue(Controls.acceptsSession(99L, 100L))
        assertFalse(Controls.acceptsSession(100L, 100L))
        assertFalse(Controls.acceptsSession(101L, 100L))
    }

    @Test fun notificationPrivacy() {
        assertEquals("New message", Controls.publicPreview(true, "Demo note"))
        assertEquals("Demo note", Controls.publicPreview(false, "Demo note"))
    }

    @Test fun minimalDiagnostic() = assertEquals("status=408", Controls.diagnostic(408))

    @Test fun releaseGate() {
        assertTrue(Controls.releaseReady(false, false))
        assertFalse(Controls.releaseReady(false, true))
        assertFalse(Controls.releaseReady(true, false))
        assertFalse(Controls.releaseReady(true, true))
    }
}
