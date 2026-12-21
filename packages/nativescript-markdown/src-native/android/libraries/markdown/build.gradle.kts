plugins {
  alias(libs.plugins.android.library)
  alias(libs.plugins.kotlin.android)
  id("org.mozilla.rust-android-gradle.rust-android")
}

android {
  namespace = "io.github.triniwiz.plugins.markdown"
  compileSdk = 35
  ndkVersion = "28.2.13676358"

  defaultConfig {
    minSdk = 21
    consumerProguardFiles("consumer-rules.pro")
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
  kotlinOptions {
    jvmTarget = "17"
  }
}

val bench = project.hasProperty("markdownBench") ||
  gradle.startParameter.taskNames.any { it.startsWith(":app:") || it.startsWith("app:") }

val rustTargets = (project.findProperty("rustTargets") as String?)?.split(",") ?: listOf("arm", "arm64", "x86", "x86_64")

cargo {
  module = "../../../markdown-native"
  libname = "markdownnative"
  targets = rustTargets
  apiLevels = rustTargets.associateWith { 21 }
  profile = "release"
  exec = { spec, _ ->
    spec.environment("RUSTFLAGS", "-C link-arg=-Wl,--hash-style=sysv -C link-arg=-Wl,-z,max-page-size=16384")
  }
  extraCargoBuildArguments = listOf("-p", "markdown-android")
  if (bench) {
    features { defaultAnd(arrayOf("bench")) }
  }
}

dependencies {
  implementation(libs.androidx.core.ktx)
  implementation(libs.androidx.recyclerview)
}

tasks.named("preBuild") { dependsOn("cargoBuild") }

project.afterEvaluate {
  tasks.withType(com.nishtahir.CargoBuildTask::class).configureEach {
    outputs.dir(layout.buildDirectory.dir("rustJniLibs" + File.separatorChar + toolchain!!.folder))
    doNotTrackState("cargo tracks its own inputs")
  }
  tasks.withType(com.nishtahir.CargoBuildTask::class).forEach { buildTask ->
    tasks.withType(com.android.build.gradle.tasks.MergeSourceSetFolders::class).configureEach {
      this.inputs.dir(
        layout.buildDirectory.dir("rustJniLibs" + File.separatorChar + buildTask.toolchain!!.folder)
      )
      this.dependsOn(buildTask)
    }
  }
}
