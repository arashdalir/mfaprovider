package dev.area51.android.mfaprovider

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.util.Base64
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.ByteArrayOutputStream
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException

@InvokeArg
class PickArgs {
  lateinit var purpose: String
}

@InvokeArg
class ReadArgs {
  lateinit var uri: String
  var limit: Int = 0
}

@InvokeArg
class WriteArgs {
  lateinit var uri: String
  lateinit var bytes: String
}

/**
 * ADR-0029: the sync file as a document of the system's Storage Access Framework. The page
 * never sees a document address; only the Rust side does. What passes through here is the
 * encrypted sync file.
 */
@TauriPlugin
class DocumentsPlugin(private val host: Activity) : Plugin(host) {
  /** purpose: "create" a file, or "open" one. */
  @Command
  fun pick(invoke: Invoke) {
    val purpose = invoke.parseArgs(PickArgs::class.java).purpose
    val intent = when (purpose) {
      "create" -> Intent(Intent.ACTION_CREATE_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType("application/octet-stream")
        .putExtra(Intent.EXTRA_TITLE, SUGGESTED_NAME)
      else -> Intent(Intent.ACTION_OPEN_DOCUMENT)
        .addCategory(Intent.CATEGORY_OPENABLE)
        .setType("*/*")
    }
    intent.addFlags(
      Intent.FLAG_GRANT_READ_URI_PERMISSION or
        Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
        Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION,
    )
    startActivityForResult(invoke, intent, "pickResult")
  }

  @ActivityCallback
  fun pickResult(invoke: Invoke, result: ActivityResult) {
    val uri = result.data?.data
    if (result.resultCode != Activity.RESULT_OK || uri == null) {
      invoke.reject("nothing was chosen", "cancelled")
      return
    }
    try {
      host.contentResolver.takePersistableUriPermission(
        uri,
        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
      )
      invoke.resolve(JSObject().put("uri", uri.toString()))
    } catch (failure: Exception) {
      invoke.reject("the permission could not be kept", "unavailable", failure)
    }
  }

  /** Answers `found: false` for a document that is gone; an empty one is read as empty. */
  @Command
  fun read(invoke: Invoke) {
    val args = invoke.parseArgs(ReadArgs::class.java)
    try {
      val bytes = readUpTo(Uri.parse(args.uri), args.limit + 1)
      invoke.resolve(
        JSObject()
          .put("found", true)
          .put("bytes", Base64.encodeToString(bytes, Base64.NO_WRAP)),
      )
    } catch (gone: FileNotFoundException) {
      invoke.resolve(JSObject().put("found", false).put("bytes", ""))
    } catch (failure: Exception) {
      invoke.reject("the document cannot be read", "unavailable", failure)
    }
  }

  /**
   * Truncates, then writes: not atomic, which the Rust side knows (ADR-0029). A provider may
   * ignore the truncation (ADR-0040), so what is read back only has to start with what was
   * written.
   */
  @Command
  fun write(invoke: Invoke) {
    val args = invoke.parseArgs(WriteArgs::class.java)
    try {
      val bytes = Base64.decode(args.bytes, Base64.NO_WRAP)
      val uri = Uri.parse(args.uri)
      replaceContent(uri, bytes)
      if (!readUpTo(uri, bytes.size).contentEquals(bytes)) {
        throw IOException("the document does not read back as written")
      }
      invoke.resolve()
    } catch (failure: Exception) {
      invoke.reject("the document cannot be written", "unavailable", failure)
    }
  }

  private fun replaceContent(uri: Uri, bytes: ByteArray) {
    val output = host.contentResolver.openOutputStream(uri, "wt")
      ?: throw FileNotFoundException("no output stream")
    output.use { stream ->
      // A stream onto a real file can be cut explicitly; one onto a pipe cannot.
      val file = (stream as? FileOutputStream)?.channel
      runCatching { file?.truncate(0) }
      stream.write(bytes)
      stream.flush()
      runCatching { file?.truncate(bytes.size.toLong()) }
    }
  }

  private fun readUpTo(uri: Uri, limit: Int): ByteArray {
    val input = host.contentResolver.openInputStream(uri) ?: throw FileNotFoundException("no input stream")
    input.use { stream ->
      val collected = ByteArrayOutputStream()
      val buffer = ByteArray(BUFFER_BYTES)
      while (collected.size() < limit) {
        val wanted = minOf(buffer.size, limit - collected.size())
        val got = stream.read(buffer, 0, wanted)
        if (got < 0) break
        collected.write(buffer, 0, got)
      }
      return collected.toByteArray()
    }
  }

  private companion object {
    const val SUGGESTED_NAME = "mfa-provider.mfasync"
    const val BUFFER_BYTES = 8192
  }
}
