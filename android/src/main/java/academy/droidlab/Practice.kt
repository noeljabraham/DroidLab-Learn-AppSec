package academy.droidlab

import android.content.Context
import java.io.File

// Only synthetic records. Unsafe selections preview consequences without exporting data.
fun Context.applyPractice(lab: String, choice: String): String? {
    val receipt = File(filesDir, "result")
    val result = when (lab) {
        "LAB-007" -> {
            val draft = File(filesDir, "d1")
            if (choice == "Internal app data") {
                draft.writeText("Draft 07")
                "Private draft • "+draft.readText()
            } else {
                draft.delete()
                "Public export blocked"
            }
        }
        "LAB-015" -> {
            val city = "Region 7"
            if (choice == "Approximate") city else "$city • synthetic street 42"
        }
        "LAB-021" -> {
            val fields = listOf("Theme", "Diagnosis", "Screen density")
            "Support export • "+fields.filterNot { it == choice }.joinToString()
        }
        "LAB-022" -> {
            val prefs = getSharedPreferences("demo", Context.MODE_PRIVATE)
            val change = prefs.edit().clear()
            if ("theme" in choice) change.putString("theme", "dark")
            if ("pin" in choice) change.putString("pin", "synthetic")
            change.apply()
            "Stored keys • "+prefs.all.keys.sorted().joinToString()
        }
        "LAB-024" -> {
            openOrCreateDatabase("courses",Context.MODE_PRIVATE,null).use { db ->
                db.execSQL("CREATE TABLE IF NOT EXISTS courses(student_id TEXT, code TEXT)")
                if (db.version == 0) {
                    db.execSQL("INSERT INTO courses VALUES ('A7','CS7'), ('B8','CS8')")
                    db.version = 1
                }
                if (choice == "student_id = ?") {
                    db.rawQuery("SELECT code FROM courses WHERE student_id = ?",arrayOf("A7")).use { rows ->
                        check(rows.count==1 && rows.moveToFirst())
                        "A7 • "+rows.getString(0)
                    }
                } else "Unscoped query blocked"
            }
        }
        "LAB-054" -> {
            val limit=choice.toIntOrNull() ?: 0
            val accepted=(0..8).filter { Controls.acceptsQuantity(it.toString(), limit) }
            "Accepted quantities • "+accepted.joinToString()
        }
        "LAB-057" -> {
            val notification=android.app.Notification.Builder(this,"demo")
                .setContentText(choice)
                .setVisibility(android.app.Notification.VISIBILITY_PRIVATE)
                .build()
            "Public preview • "+notification.extras.getCharSequence(android.app.Notification.EXTRA_TEXT)
        }
        "LAB-058" -> {
            val event=mapOf("Account number" to "DEMO7", "Balance" to "42 credits", "Timeout status" to "408")
            "Diagnostic • "+event[choice]
        }
        "LAB-066" -> {
            val sample=mapOf("C8" to 0, "C9" to 60, "C10" to 8)
            "Matched calls • "+sample.filterValues { it == choice.toIntOrNull() }.keys.joinToString()
        }
        "LAB-085" -> {
            val minutes=choice.toIntOrNull() ?: 15
            "Managed policy preview • "+(minutes*60)+" seconds"
        }
        "LAB-112" -> {
            val caption=File(filesDir,"caption")
            if(choice=="Internal storage") {
                caption.writeText("Lake at dusk")
                "Private caption • "+caption.readText()
            } else {
                caption.delete()
                "Shared caption blocked"
            }
        }
        else -> return null
    }
    receipt.writeText(result)
    return result
}
