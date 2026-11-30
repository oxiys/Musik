# Keep Rust JNI entrypoints
-keep class com.musik.app.core.MusikNative { *; }

# Keep Android system TLS verifier invoked via JNI from rustls-platform-verifier
-keep, includedescriptorclasses class org.rustls.platformverifier.** { *; }

# Keep kotlinx.serialization models
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.AnnotationsKt
-keepclassmembers class kotlinx.serialization.json.** {
    *** Companion;
}
-keepclasseswithmembers class kotlinx.serialization.json.** {
    kotlinx.serialization.KSerializer serializer(...);
}
-keep,includedescriptorclasses class com.musik.app.data.**$$serializer { *; }
-keepclassmembers class com.musik.app.data.** {
    *** Companion;
}
