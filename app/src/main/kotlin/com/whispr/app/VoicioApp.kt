package com.whispr.app

import android.app.Application
import com.whispr.app.flow.CatalogSync

class VoicioApp : Application() {
    override fun onCreate() {
        super.onCreate()
        CatalogSync.loadSaved(this) // the saved model list, so every process (app, bubble, keyboard) knows the same models
    }
}
