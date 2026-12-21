import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.util.Properties

plugins {
  alias(libs.plugins.android.application)
  alias(libs.plugins.compose.compiler)
  alias(libs.plugins.kotlin.serialization)
}

val keystoreProps = Properties().apply {
  val f = rootProject.file("keystore.properties")
  if (f.isFile) f.inputStream().use(::load)
}

fun signingProp(envKey: String, propKey: String): String? =
  System.getenv(envKey)?.takeIf(String::isNotBlank)
    ?: keystoreProps.getProperty(propKey)?.takeIf(String::isNotBlank)

val releaseStorePath = signingProp("RELEASE_KEYSTORE_PATH", "storeFile")
val releaseStorePassword = signingProp("RELEASE_KEYSTORE_PASSWORD", "storePassword")
val releaseKeyAlias = signingProp("RELEASE_KEY_ALIAS", "keyAlias")
val releaseKeyPassword = signingProp("RELEASE_KEY_PASSWORD", "keyPassword")
val hasReleaseSigning =
  releaseStorePath != null &&
    file(releaseStorePath).isFile &&
    releaseStorePassword != null &&
    releaseKeyAlias != null &&
    releaseKeyPassword != null
val allowDebugReleaseSigning = System.getenv("ALLOW_DEBUG_RELEASE_SIGNING") == "true"

android {
  namespace = "com.musik.app"
  compileSdk = 36

  defaultConfig {
    applicationId = "com.musik.app"
    minSdk = 26
    targetSdk = 36
    versionCode = 14
    versionName = "0.1.13"

    ndk {
      abiFilters += listOf("arm64-v8a")
    }
  }

  signingConfigs {
    if (hasReleaseSigning) {
      create("release") {
        storeFile = file(releaseStorePath!!)
        storePassword = releaseStorePassword
        keyAlias = releaseKeyAlias
        keyPassword = releaseKeyPassword
      }
    }
  }

  buildTypes {
    release {
      isMinifyEnabled = true
      isShrinkResources = true
      signingConfig = if (hasReleaseSigning) {
        signingConfigs.getByName("release")
      } else {
        signingConfigs.getByName("debug")
      }
      proguardFiles(
        getDefaultProguardFile("proguard-android-optimize.txt"),
        "proguard-rules.pro",
      )
    }
  }

  compileOptions {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
  }

  buildFeatures {
    compose = true
    aidl = false
    buildConfig = false
    shaders = false
  }

  packaging {
    resources {
      excludes += "/META-INF/{AL2.0,LGPL2.1}"
    }
    jniLibs {
      useLegacyPackaging = false
    }
  }
}

gradle.taskGraph.whenReady {
  val buildsRelease = allTasks.any {
    it.project == project && (it.name.contains("assembleRelease") || it.name.contains("bundleRelease"))
  }
  if (buildsRelease && System.getenv("CI") == "true" && !hasReleaseSigning && !allowDebugReleaseSigning) {
    throw GradleException(
      "Release signing keystore is required in CI. Configure RELEASE_KEYSTORE_* secrets (or legacy DEBUG_KEYSTORE_BASE64).",
    )
  }
}

kotlin {
  compilerOptions {
    jvmTarget.set(JvmTarget.JVM_17)
  }
}

dependencies {
  val composeBom = platform(libs.androidx.compose.bom)
  implementation(composeBom)
  androidTestImplementation(composeBom)

  // Core Android + Lifecycle
  implementation(libs.androidx.core.ktx)
  implementation(libs.androidx.lifecycle.runtime.ktx)
  implementation(libs.androidx.activity.compose)
  implementation(libs.androidx.lifecycle.runtime.compose)
  implementation(libs.androidx.lifecycle.viewmodel.compose)

  // Jetpack Compose (minimal footprint — custom vector icons instead of 30 MB icons-extended)
  implementation(libs.androidx.compose.ui)
  implementation(libs.androidx.compose.ui.tooling.preview)
  implementation(libs.androidx.compose.material3)
  debugImplementation(libs.androidx.compose.ui.tooling)
  debugImplementation(libs.androidx.compose.ui.test.manifest)

  // Media3 / ExoPlayer (audio playback + LRU disk cache + MediaSession background service)
  implementation(libs.androidx.media3.exoplayer)
  implementation(libs.androidx.media3.datasource.okhttp)
  implementation(libs.androidx.media3.database)
  implementation(libs.androidx.media3.session)
  implementation(libs.androidx.media3.common)
  implementation(libs.jellyfin.media3.ffmpeg.decoder)

  // Low-RAM Coil 3 + shared OkHttp client (covers + Musik Connect WebSocket)
  implementation(libs.coil.compose)
  implementation(libs.coil.network.okhttp)
  implementation(libs.okhttp)

  // JSON + Rust TLS platform verifier + lightweight QR code scanner
  implementation(libs.kotlinx.serialization.json)
  implementation(libs.rustls.platform.verifier)
  implementation(libs.zxing.android.embedded)

  // Tests
  testImplementation(libs.junit)
  testImplementation(libs.kotlinx.coroutines.test)
  androidTestImplementation(libs.androidx.compose.ui.test.junit4)
  androidTestImplementation(libs.androidx.test.core)
  androidTestImplementation(libs.androidx.test.ext.junit)
  androidTestImplementation(libs.androidx.test.runner)
  androidTestImplementation(libs.androidx.test.espresso.core)
}
