package dev.area51.android.mfaprovider

import android.os.Bundle
import android.os.SystemClock
import android.widget.Toast
import android.view.WindowManager
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  private var lastBackAt = 0L

  /**
   * The page handles back while it has screens open; when it has none this is reached. Closing
   * needs a second press soon after the first, so one stray press does not leave the app.
   */
  @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
  override fun onBackPressed() {
    val now = SystemClock.elapsedRealtime()
    if (now - lastBackAt <= BACK_AGAIN_MS) {
      super.onBackPressed()
      return
    }
    lastBackAt = now
    Toast.makeText(this, "Press back once more to close…", Toast.LENGTH_SHORT).show()
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    window.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    keepContentClearOfSystemBars()
  }

  private fun keepContentClearOfSystemBars() {
    val content = findViewById<android.view.View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val clear = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      view.setPadding(clear.left, clear.top, clear.right, clear.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  private companion object {
    const val BACK_AGAIN_MS = 2000L
  }
}
