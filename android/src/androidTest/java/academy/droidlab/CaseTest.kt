package academy.droidlab

import android.content.Intent
import android.view.accessibility.AccessibilityNodeInfo
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

class CaseTest {
    private fun click(text: String) {
        val device = InstrumentationRegistry.getInstrumentation()
        var observed = listOf<String>()
        repeat(30) { attempt ->
            SystemClock.sleep(90)
            val root = device.uiAutomation.rootInActiveWindow
            if (root?.packageName?.toString() == device.targetContext.packageName) {
                val nodes = mutableListOf<AccessibilityNodeInfo>()
                fun visit(n: AccessibilityNodeInfo) {
                    nodes.add(n)
                    repeat(n.childCount) { i -> n.getChild(i)?.let { visit(it) } }
                }
                visit(root)
                observed = nodes.mapNotNull { it.text?.toString() }
                var target = nodes.firstOrNull { it.text?.toString() == text }
                while (target != null && !target.isClickable) target = target.parent
                if (target?.performAction(AccessibilityNodeInfo.ACTION_CLICK) == true) {
                    device.waitForIdleSync()
                    return
                }
                if (attempt == 10) nodes.firstOrNull { it.isScrollable }?.performAction(AccessibilityNodeInfo.ACTION_SCROLL_FORWARD)
            }
        }
        error("No clickable answer for $text in $observed")
    }

    @Test fun allAssignedCases() {
        val device = InstrumentationRegistry.getInstrumentation()
        val app = device.targetContext
        val lessons = JSONObject(app.assets.open("cases.json").bufferedReader().use { it.readText() })
        val answers = JSONObject(device.context.assets.open("expected.json").bufferedReader().use { it.readText() })
        val marker = File(app.filesDir,"decision")
        val ids = lessons.keys().asSequence().filter {
            it != "LAB-001" && lessons.getJSONObject(it).getString("app").lowercase() == app.packageName.substringAfterLast(".")
        }.toList()
        check(ids.isNotEmpty())
        for(id in ids) {
            val lesson = lessons.getJSONObject(id)
            val fixture = lesson.getJSONObject("fixture")
            val index = fixture.getInt("target")
            val answer = answers.getInt(id)
            val intent = Intent(app,MainActivity::class.java).putExtra("lab",id)
            ActivityScenario.launch<MainActivity>(intent).use {
                click(fixture.getJSONArray("options").getString(index))
                assertEquals("$id:$index:-1",marker.readText())
                click(lesson.getJSONArray("choices").getString(answer))
                assertEquals("$id:$index:$answer",marker.readText())
            }
            println("Verified $id")
        }
    }
}
