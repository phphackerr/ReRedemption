import org.gradle.api.tasks.Copy
import org.gradle.api.tasks.Exec
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "com.reredemption.launcher"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.reredemption.app"
        minSdk = 23
        targetSdk = 35
        versionCode = 16777473
        versionName = "0.1.0"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDir(layout.buildDirectory.dir("generated/rustJniLibs"))
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = true
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.10.00")
    implementation(composeBom)
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    debugImplementation("androidx.compose.ui:ui-tooling")
}

val repoRoot = rootProject.layout.projectDirectory.dir("../..").asFile
val rustTargetDir = repoRoot.resolve("target-android-launcher")
val rustLibrary = rustTargetDir.resolve("aarch64-linux-android/release/libre_app.so")
val generatedJniLibDir = layout.buildDirectory.dir("generated/rustJniLibs/arm64-v8a")

tasks.register<Exec>("buildRustArm64") {
    workingDir = repoRoot
    commandLine(
        "cargo",
        "apk",
        "--",
        "build",
        "-p",
        "re_app",
        "--release",
        "--target",
        "aarch64-linux-android",
        "--target-dir",
        rustTargetDir.absolutePath,
    )
    outputs.file(rustLibrary)
}

tasks.register<Copy>("copyRustArm64") {
    dependsOn("buildRustArm64")
    from(rustLibrary)
    into(generatedJniLibDir)
}

tasks.named("preBuild") {
    dependsOn("copyRustArm64")
}
