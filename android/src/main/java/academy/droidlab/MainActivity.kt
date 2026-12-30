package academy.droidlab

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject
import java.io.File

class MainActivity : ComponentActivity() {
    private val permissions = listOf("CAMERA","RECORD_AUDIO","READ_CONTACTS","ACCESS_COARSE_LOCATION")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme(colorScheme = darkColorScheme(primary = androidx.compose.ui.graphics.Color(0xff55e5ed))) {
                Surface(Modifier.fillMaxSize()) {
                    Column(Modifier.safeDrawingPadding().verticalScroll(rememberScrollState()).padding(24.dp),
                        verticalArrangement=Arrangement.spacedBy(14.dp)) {
                        Text("DROIDLAB   /   TRAINING", color=MaterialTheme.colorScheme.primary)
                        Text(applicationInfo.loadLabel(packageManager).toString(), fontSize=32.sp)
                        if(packageName.endsWith(".calcplus") && (intent.getStringExtra("lab") ?: "LAB-001")=="LAB-001") calculator() else exercise()
                    }
                }
            }
        }
    }
    @Composable
    fun calculator() {
        var input by remember { mutableStateOf("") }
        var result by remember { mutableStateOf("") }
        Text(input.ifEmpty { "0" },fontSize=42.sp)
        Text(result, fontSize=26.sp)
        for(row in listOf("789÷","456×","123−","C0=+")) {
            Row(horizontalArrangement=Arrangement.spacedBy(6.dp)) {
                for(key in row) Button(modifier=Modifier.weight(1f).height(66.dp),contentPadding=PaddingValues(0.dp),onClick={
                    if(key=='C') {input="";result=""}
                    else if(key=='=') {
                        val parts=Regex("([0-9]{1,8})([+−×÷])([0-9]{1,8})").matchEntire(input)?.groupValues
                        if(parts==null) result="Enter two numbers"
                        else {
                            val a=parts[1].toLong()
                            val b=parts[3].toLong()
                            val value=when(parts[2]){
                                "+" -> a+b
                                "−" -> a-b
                                "×" -> a*b
                                else -> if(b==0L) null else a.toDouble()/b
                            }
                            result=value?.let{"= $it"} ?: "Cannot divide by zero"
                            if(value!=null && permissions.all { checkSelfPermission("android.permission.$it")==-1 })
                                File(filesDir,"solved").writeText("ok")
                        }
                    } else {
                        if(result!=""){input="";result=""}
                        if(Regex("[0-9]{1,8}([+−×÷][0-9]{0,8})?").matches(input+key)) input+=key
                    }
                }) { Text(key.toString(),fontSize=24.sp) }
            }
        }
        Text("Local arithmetic • No sensor or contact data is read.")
    }
    @Composable
    fun exercise() {
        val id=intent.getStringExtra("lab") ?: ""
        val lesson=remember { JSONObject(assets.open("cases.json").bufferedReader().use {it.readText()}).optJSONObject(id) }
        if(lesson==null || lesson.getString("app").lowercase()!=packageName.substringAfterLast(".")){
            Text("Start an assigned case from DroidLab.");return
        }
        Text("Simulation   •   $id")
        Text(lesson.getString("scene"), fontSize=20.sp)
        var pick by remember { mutableStateOf(-1) }
        var value by remember { mutableStateOf(-1) }
        val receipt=File(filesDir,"result")
        var preview by remember { mutableStateOf(if(receipt.exists()) receipt.readText() else null) }
        val fixture=lesson.getJSONObject("fixture")
        val options=fixture.getJSONArray("options")
        Text(fixture.getString("prompt"))
        for(i in 0 until options.length()) {
            OutlinedButton(onClick={
                value=i
                preview=applyPractice(id,options.getString(i))
                File(filesDir,"decision").writeText("$id:$i:$pick")
            }) { Text((if(value==i) "✓ " else "")+options.getString(i)) }
        }
        preview?.let {
            Card(Modifier.fillMaxWidth()) {
                Column(Modifier.padding(16.dp)){
                    Text("APPLICATION OUTPUT",color=MaterialTheme.colorScheme.primary)
                    Text(it)
                }
            }
        }
        Text("Choose your response")
        val choices=lesson.getJSONArray("choices")
        for(i in 0 until choices.length()) {
            OutlinedButton(onClick={
                pick=i
                File(filesDir,"decision").writeText("$id:$value:$i")
            }) { Text((if(pick==i) "✓ " else "")+choices.getString(i)) }
        }
        if(pick>=0 && value>=0) Text("Decision recorded. Check your answer in DroidLab.")
    }
}
