plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "io.github.triniwiz.plugins.webrtc"
    compileSdk = 35

    defaultConfig {
        minSdk = 21
        consumerProguardFiles("proguard-rules.pro")
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    // Provided to the app by platforms/android/include.gradle so the plugin and the
    // app always resolve the same libwebrtc build.
    compileOnly(libs.webrtc)
    compileOnly(libs.gson)
    compileOnly(libs.androidx.core)
    implementation(libs.androidx.annotation)
}

// Copies the release aar into the plugin's platforms/android folder.
tasks.register<Copy>("copyAarToPlugin") {
    dependsOn("assembleRelease")
    from(layout.buildDirectory.file("outputs/aar/webrtc-release.aar"))
    into(rootProject.file("../../platforms/android"))
}
