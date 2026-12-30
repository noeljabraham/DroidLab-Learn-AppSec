package academy.droidlab
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Test
import org.junit.Assert.*
class IsolationTest {
    @Test fun trainingBoundary(){
        val context=InstrumentationRegistry.getInstrumentation().targetContext
        assertTrue(context.packageName.startsWith("academy.droidlab."))
        assertEquals(-1,context.checkSelfPermission("android.permission.INTERNET"))
        assertTrue(context.assets.open("cases.json").bufferedReader().use { it.readText() }.contains("LAB-120"))
    }
}
