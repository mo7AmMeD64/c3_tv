package com.c3tv.app

import android.app.NativeActivity
import android.os.Bundle
import android.view.View
import android.view.WindowManager
import com.lagradost.cloudstream3.CommonActivity

/**
 * Hosts the Rust/Slint UI. NativeActivity loads libc3_app.so, which runs
 * `android_main` on its own thread.
 */
class TvActivity : NativeActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        // Extensions ask CommonActivity for the current activity; set it before
        // the native library starts so an extension loaded at startup sees it.
        CommonActivity.setActivityInstance(this)
        Bridge.init(this)
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        hideSystemUi()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemUi()
    }

    @Suppress("DEPRECATION")
    private fun hideSystemUi() {
        window.decorView.systemUiVisibility =
            View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or
            View.SYSTEM_UI_FLAG_FULLSCREEN or
            View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
            View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
            View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
            View.SYSTEM_UI_FLAG_LAYOUT_STABLE
    }
}
