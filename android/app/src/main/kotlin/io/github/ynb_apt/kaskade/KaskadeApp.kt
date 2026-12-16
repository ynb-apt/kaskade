package io.github.ynb_apt.kaskade

import android.app.Application

class KaskadeApp : Application() {
    override fun onCreate() {
        super.onCreate()
        EventLog.installCrashHandler(filesDir)
    }
}
