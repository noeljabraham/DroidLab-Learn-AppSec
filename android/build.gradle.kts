plugins {
    id("com.android.application") version "9.0.1"
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.10"
}
android {
    namespace="academy.droidlab"
    compileSdk=36
    defaultConfig {
        minSdk=30
        targetSdk=36
        testInstrumentationRunner="androidx.test.runner.AndroidJUnitRunner"
    }
    buildFeatures { compose=true }
    flavorDimensions+="lesson"
    productFlavors {
        listOf("CalcPlus","VaultNotes","PocketBank","CampusConnect","PhotoBox","ChatSpace","HealthRecord","ShopEasy","LocationMate","SecureFiles","DeviceCare","Agent").forEach { app ->
            create(app.lowercase()) {
                dimension="lesson"
                applicationId="academy.droidlab."+app.lowercase()
                manifestPlaceholders["label"]=app
            }
        }
    }
}
dependencies {
    testImplementation("junit:junit:4.13.2")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.compose.material3:material3:1.3.2")
    androidTestImplementation("androidx.test:runner:1.6.2")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
}
