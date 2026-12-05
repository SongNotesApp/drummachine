import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// Release signing, in this order: android/key.properties (storeFile, storePassword, keyAlias, keyPassword), or the
// SONGNOTES_ANDROID_KEYSTORE, SONGNOTES_ANDROID_KEYSTORE_PASSWORD, SONGNOTES_ANDROID_KEY_ALIAS and
// SONGNOTES_ANDROID_KEY_PASSWORD environment variables. Neither is ever in git. With neither, a release build is
// signed with the debug key and is only good for local testing (scripts/dist-android.sh says which one it used).
val keyProps = Properties().apply {
    val f = rootProject.file("key.properties")
    if (f.exists()) {
        f.inputStream().use { load(it) }
    } else if (System.getenv("SONGNOTES_ANDROID_KEYSTORE") != null) {
        setProperty("storeFile", System.getenv("SONGNOTES_ANDROID_KEYSTORE"))
        setProperty("storePassword", System.getenv("SONGNOTES_ANDROID_KEYSTORE_PASSWORD") ?: "")
        setProperty("keyAlias", System.getenv("SONGNOTES_ANDROID_KEY_ALIAS") ?: "upload")
        setProperty("keyPassword", System.getenv("SONGNOTES_ANDROID_KEY_PASSWORD") ?: "")
    }
}

android {
    namespace = "app.songnotes.drummachine"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "app.songnotes.drummachine"
        minSdk = 26 // cpal's AAudio host needs API 26 (libaaudio is not in the NDK sysroot below it)
        targetSdk = flutter.targetSdkVersion
        // versionCode and versionName come from version: in pubspec.yaml (Flutter adds 1000 * ABI when splitting).
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    signingConfigs {
        if (keyProps.containsKey("storeFile")) {
            create("release") {
                storeFile = rootProject.file(keyProps.getProperty("storeFile"))
                storePassword = keyProps.getProperty("storePassword")
                keyAlias = keyProps.getProperty("keyAlias")
                keyPassword = keyProps.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }
}

// libdrummachine_bridge.so is linked against libc++_shared.so (signalsmith-stretch is C++), so every APK has to carry it next to the
// bridge or the app dies in MainActivity.onCreate with `library "libc++_shared.so" not found`. It used to be copied by hand into
// the git-ignored src/main/jniLibs (app/copy-libcxx.sh), which a build from a clean checkout never had: the published 1.0.1 and
// 1.1.0 apks shipped without it. Now the build copies it from the NDK it compiles with, for every ABI, as a generated jniLibs
// directory of every variant (Variant API), and fails if the NDK does not have it. A copy already in jniLibs is the same file.
abstract class CopyLibcxx : DefaultTask() {
    @get:Input
    abstract val ndk: Property<String>

    @get:OutputDirectory
    abstract val out: DirectoryProperty

    @TaskAction
    fun copy() {
        val triples = mapOf(
            "arm64-v8a" to "aarch64-linux-android",
            "x86_64" to "x86_64-linux-android",
            "x86" to "i686-linux-android",
            "armeabi-v7a" to "arm-linux-androideabi",
        )
        val prebuilt = File(ndk.get(), "toolchains/llvm/prebuilt")
        for ((abi, triple) in triples) {
            val src = prebuilt.listFiles().orEmpty().map { File(it, "sysroot/usr/lib/$triple/libc++_shared.so") }.firstOrNull { it.exists() }
                ?: throw GradleException("libc++_shared.so for $abi not found in the NDK at ${ndk.get()}")
            val dst = File(out.get().asFile, "$abi/libc++_shared.so")
            dst.parentFile.mkdirs()
            src.copyTo(dst, overwrite = true)
        }
    }
}

androidComponents {
    onVariants { variant ->
        val copy = tasks.register<CopyLibcxx>("copyLibcxx${variant.name.replaceFirstChar { it.uppercase() }}") {
            ndk.set(sdkComponents.ndkDirectory.map { it.asFile.absolutePath })
        }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(copy, CopyLibcxx::out)
    }
}
android.packaging.jniLibs.pickFirsts.add("**/libc++_shared.so")

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}
