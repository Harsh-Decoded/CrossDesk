import java.io.File

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.detekt)
    alias(libs.plugins.ktlint)
}

val repoRoot: File = rootDir.parentFile.parentFile
val generatedBindings: File =
    layout.buildDirectory
        .dir("generated/uniffi")
        .get()
        .asFile
val jniLibsDir: File =
    layout.buildDirectory
        .dir("generated/jniLibs")
        .get()
        .asFile

android {
    namespace = "com.crossdesk.android"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "com.crossdesk.android"
        minSdk = 29
        targetSdk = 36
        // Every release build needs a higher number than the last, or Android refuses to update.
        versionCode = System.getenv("GITHUB_RUN_NUMBER")?.toIntOrNull() ?: 1
        versionName = "1.2.0"
        ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
    }

    // Release signing keys come from CI secrets and are never stored in the repository.
    val releaseKeystore = System.getenv("ANDROID_KEYSTORE_PATH")
    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = System.getenv("ANDROID_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("ANDROID_KEY_ALIAS")
                keyPassword = System.getenv("ANDROID_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release")
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    buildFeatures { compose = true }

    sourceSets["main"].kotlin.directories.add(generatedBindings.path)
    sourceSets["main"].jniLibs.directories.add(jniLibsDir.path)
}

kotlin { jvmToolchain(21) }

/** Builds the Rust core for Android and generates its Kotlin bindings. */
val buildRustCore =
    tasks.register<Exec>("buildRustCore") {
        group = "build"
        description = "Compiles cdrp-ffi with cargo-ndk and generates Kotlin bindings."
        workingDir = repoRoot
        val profile = if (gradle.startParameter.taskNames.any { it.contains("Release") }) "release" else "debug"
        val releaseFlag = if (profile == "release") "--release" else ""
        commandLine(
            "bash",
            "-c",
            """
            set -euo pipefail
            cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o "${jniLibsDir.path}" build -p cdrp-ffi $releaseFlag
            cargo build -p cdrp-ffi
            cargo run -q -p cdrp-ffi --features cli --bin uniffi-bindgen -- generate \
              --library target/debug/libcrossdesk_ffi.so --language kotlin --no-format \
              --out-dir "${generatedBindings.path}"
            """.trimIndent(),
        )
    }

tasks.named("preBuild") { dependsOn(buildRustCore) }

detekt {
    buildUponDefaultConfig = true
    config.setFrom(files("$rootDir/detekt.yml"))
}

ktlint {
    filter { exclude { it.file.path.contains("generated") } }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.kotlinx.coroutines.android)
    implementation("${libs.jna.get()}@aar")
    testImplementation(libs.junit)
}
