# JNA and the generated UniFFI bindings are called through reflection.
-keep class com.sun.jna.** { *; }
-keep class uniffi.crossdesk_ffi.** { *; }
-dontwarn java.awt.**
