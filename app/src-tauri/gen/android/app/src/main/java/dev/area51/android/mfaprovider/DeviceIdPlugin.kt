package dev.area51.android.mfaprovider

import android.app.Activity
import android.provider.Settings
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/**
 * ADR-0021: the Android ID, which needs no permission and survives a reinstall. Only the Rust
 * side asks for it, and only a short hash of it goes further.
 */
@TauriPlugin
class DeviceIdPlugin(private val host: Activity) : Plugin(host) {
  @Command
  fun read(invoke: Invoke) {
    val id = Settings.Secure.getString(host.contentResolver, Settings.Secure.ANDROID_ID)
    invoke.resolve(JSObject().put("id", id ?: ""))
  }
}
