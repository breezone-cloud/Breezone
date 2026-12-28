# Libraries (Compose, Ktor, OkHttp, kotlinx.serialization, coroutines, Koin) ship their own
# consumer rules; only app-specific rules belong here.

# Keep file and line numbers so crash reports stay readable once deobfuscated.
-keepattributes SourceFile,LineNumberTable
-renamesourcefileattribute SourceFile

# Error messages show the exception class names (data/Errors.kt): keep them unobfuscated.
-keepnames class * extends java.lang.Throwable

# Widgets: Glance creates the callbacks of their buttons from their class names.
-keep class * implements androidx.glance.appwidget.action.ActionCallback { <init>(); }

# 3D home: the native renderer calls these by name, and its library ships no rule for them.
-keep class io.github.erkko68.filament.jni.FilaCallback { *; }
-keepclassmembers class * implements io.github.erkko68.filament.jni.FilaCallback { *; }
