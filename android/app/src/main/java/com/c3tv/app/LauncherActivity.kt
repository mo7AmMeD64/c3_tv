package com.c3tv.app

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.os.Bundle
import com.kodastream.app.MainActivity

/**
 * The Leanback launcher entry. The Rust shell only exists in 64-bit builds;
 * every other device gets the Compose app, so the app always opens instead of
 * finishing when the native library is missing.
 */
class LauncherActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val tv = (resources.configuration.uiMode and Configuration.UI_MODE_TYPE_MASK) ==
            Configuration.UI_MODE_TYPE_TELEVISION ||
            packageManager.hasSystemFeature(PackageManager.FEATURE_LEANBACK)
        val native = tv && runCatching { System.loadLibrary("c3_app") }.isSuccess
        val target = if (native) TvActivity::class.java else MainActivity::class.java
        startActivity(Intent(this, target))
        finish()
    }
}
