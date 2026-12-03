package app.songnotes.drummachine

import android.os.Bundle
import io.flutter.embedding.android.FlutterActivity

class MainActivity : FlutterActivity() {
    private external fun nativeInit(context: android.content.Context)

    override fun onCreate(savedInstanceState: Bundle?) {
        // Load the Rust library through the JVM so its JNI entry points are bound, then hand it the Context.
        System.loadLibrary("drummachine_bridge")
        nativeInit(applicationContext)
        super.onCreate(savedInstanceState)
    }
}
