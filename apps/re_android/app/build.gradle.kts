import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

val workspace: File = rootProject.projectDir.resolve("../..").canonicalFile

/** The version is that of the whole workspace. */
val version: String = workspace.resolve("Cargo.toml").readLines()
    .first { it.startsWith("version = ") }
    .substringAfter('"').substringBefore('"')

/** The key the releases are signed with is each maker's own: see the README. */
val signing = Properties().apply {
    rootProject.file("keystore.properties").takeIf { it.isFile }?.inputStream()?.use(::load)
}

android {
    namespace = "com.reredemption.launcher"
    compileSdk = 35
    ndkVersion = "29.0.14206865"

    defaultConfig {
        applicationId = "com.reredemption.app"
        minSdk = 26
        targetSdk = 35
        val (major, minor, patch) = version.split('.').map { it.toInt() }
        versionCode = major * 1_000_000 + minor * 1_000 + patch
        versionName = version
        ndk { abiFilters += "arm64-v8a" }
    }

    signingConfigs {
        if (!signing.isEmpty) {
            create("release") {
                storeFile = rootProject.file(signing.getProperty("storeFile"))
                storePassword = signing.getProperty("storePassword")
                keyAlias = signing.getProperty("keyAlias")
                keyPassword = signing.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging { jniLibs.useLegacyPackaging = true }
}

val sdk = androidComponents.sdkComponents.sdkDirectory

val buildRust by tasks.registering(Exec::class) {
    description = "Builds the game as a library for the phone."
    workingDir(workspace)
    commandLine(
        "cargo", "ndk", "-t", "arm64-v8a", "-P", android.defaultConfig.minSdk.toString(),
        "build", "-p", "re_app", "--lib", "--release",
    )
    doFirst {
        val ndk = System.getenv("ANDROID_NDK_HOME") ?: sdk.get().asFile.resolve("ndk/${android.ndkVersion}").path
        environment("ANDROID_NDK_HOME", ndk)
    }
}

/** Puts files made or kept elsewhere where the build looks for them. */
abstract class Stage : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val files: ConfigurableFileCollection

    @get:Internal
    abstract val from: DirectoryProperty

    /** The folder they go to in the output; empty for the output itself. */
    @get:Input
    abstract val into: Property<String>

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @TaskAction
    fun stage() {
        val root = output.get().asFile
        root.deleteRecursively()
        val base = from.get().asFile
        for (file in files) {
            file.copyTo(root.resolve(into.get()).resolve(file.relativeTo(base)), overwrite = true)
        }
    }
}

val stageLibrary by tasks.registering(Stage::class) {
    dependsOn(buildRust)
    from.set(workspace.resolve("target/aarch64-linux-android/release"))
    files.from(from.file("libre_app.so"))
    into.set("arm64-v8a")
}

val stageIcons by tasks.registering(Stage::class) {
    from.set(workspace.resolve("icons/android"))
    files.from(from.map { it.asFileTree.matching { include("mipmap-*/*") } })
    into.set("")
}

val stageLicences by tasks.registering(Stage::class) {
    from.set(workspace)
    files.from(from.file("LICENSE"), from.file("THIRD_PARTY_LICENSES.txt"))
    into.set("licences")
}

androidComponents.onVariants { variant ->
    variant.sources.jniLibs?.addGeneratedSourceDirectory(stageLibrary, Stage::output)
    variant.sources.res?.addGeneratedSourceDirectory(stageIcons, Stage::output)
    variant.sources.assets?.addGeneratedSourceDirectory(stageLicences, Stage::output)
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.08.00"))
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.9.2")
}
