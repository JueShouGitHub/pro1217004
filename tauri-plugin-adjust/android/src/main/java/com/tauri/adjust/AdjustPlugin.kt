package com.tauri.adjust

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.Settings
import android.telephony.TelephonyManager
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.activity.ComponentActivity
import androidx.activity.OnBackPressedCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.JSObject
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import com.adjust.sdk.Adjust
import com.adjust.sdk.AdjustConfig
import com.adjust.sdk.AdjustEvent
import com.android.installreferrer.api.InstallReferrerClient
import com.android.installreferrer.api.InstallReferrerStateListener
import java.util.Locale
import java.util.TimeZone
import kotlin.concurrent.thread

@TauriPlugin
class AdjustPlugin(private val activity: Activity) : Plugin(activity) {
  private var initialized = false
  private var backCallbackInstalled = false

  override fun load(webView: WebView) {
    super.load(webView)
    // 
    //
    if (!backCallbackInstalled) {
      backCallbackInstalled = true
      val componentActivity = activity as ComponentActivity
      componentActivity.onBackPressedDispatcher.addCallback(
        object : OnBackPressedCallback(true) {
          override fun handleOnBackPressed() {
            if (webView.canGoBack()) {
              webView.goBack()
            }
          }
        }
      )
    }
  }

  @Command
  fun init(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(InitArgs::class.java)
      if (!initialized) {
        val environment = if (args.environment == "production") {
          AdjustConfig.ENVIRONMENT_PRODUCTION
        } else {
          AdjustConfig.ENVIRONMENT_SANDBOX
        }
        val config = AdjustConfig(activity.applicationContext, args.appToken, environment)
        Adjust.initSdk(config)
        initialized = true
      }
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message)
    }
  }

  @Command
  fun openActivity(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(OpenActivityArgs::class.java)
      val intent = Intent()
      intent.setClassName(activity, args.className)
      args.extras?.forEach { (k, v) -> intent.putExtra(k, v) }
      activity.startActivity(intent)
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message)
    }
  }

  @Command
  fun setWebViewUA(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(UaArgs::class.java)
      val wv = findWebView(activity.window.decorView)
      if (wv == null) {
        invoke.reject("webview not found")
        return
      }
      val current = wv.settings.userAgentString ?: ""
      val newUa = "$current/${Build.BRAND}/${args.suffix} UUID/${args.adid}"
      wv.settings.userAgentString = newUa
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message)
    }
  }

  private fun findWebView(view: View): WebView? {
    if (view is WebView) return view
    if (view is ViewGroup) {
      for (i in 0 until view.childCount) {
        findWebView(view.getChildAt(i))?.let { return it }
      }
    }
    return null
  }

  @Command
  fun androidId(invoke: Invoke) {
    try {
      val id = Settings.Secure.getString(activity.contentResolver, Settings.Secure.ANDROID_ID) ?: ""
      val ret = JSObject()
      ret.put("value", id)
      invoke.resolve(ret)
    } catch (e: Exception) {
      invoke.reject(e.message)
    }
  }

  // 设备区域信息：时区/语言/地区 + SIM/网络国家码（均为系统缓存值，同步返回即可）
  @Command
  fun deviceInfo(invoke: Invoke) {
    try {
      val locale = Locale.getDefault()
      val tz = TimeZone.getDefault()
      val tm = activity.getSystemService(Context.TELEPHONY_SERVICE) as? TelephonyManager
      val ret = JSObject()
      ret.put("timezone", tz.id)
      ret.put("language", locale.language)
      ret.put("region", locale.country)
      ret.put("simCountryIso", tm?.simCountryIso ?: "")
      ret.put("country", tm?.networkCountryIso ?: "")
      invoke.resolve(ret)
    } catch (e: Exception) {
      invoke.reject(e.message)
    }
  }

  @Command
  fun gpsAdid(invoke: Invoke) {
    thread {
      try {
        Adjust.getGoogleAdId(activity.applicationContext) { id ->
          activity.runOnUiThread {
            val ret = JSObject()
            ret.put("value", id ?: "")
            invoke.resolve(ret)
          }
        }
      } catch (e: Exception) {
        activity.runOnUiThread { invoke.reject(e.message) }
      }
    }
  }

  @Command
  fun installReferrer(invoke: Invoke) {
    thread {
      var done = false
      fun resolve(ref: String) {
        if (done) return
        done = true
        activity.runOnUiThread {
          val ret = JSObject()
          ret.put("value", ref)
          invoke.resolve(ret)
        }
      }
      try {
        val client = InstallReferrerClient.newBuilder(activity.applicationContext).build()
        client.startConnection(object : InstallReferrerStateListener {
          override fun onInstallReferrerSetupFinished(responseCode: Int) {
            val ref = if (responseCode == InstallReferrerClient.InstallReferrerResponse.OK) {
              try { client.installReferrer.installReferrer ?: "" } catch (_: Exception) { "" }
            } else {
              ""
            }
            try { client.endConnection() } catch (_: Exception) {}
            resolve(ref)
          }
          override fun onInstallReferrerServiceDisconnected() {}
        })
      } catch (e: Exception) {
        resolve("")
      }
    }
  }

  @Command
  fun adid(invoke: Invoke) {
    try {
      Adjust.getAdid { value ->
        activity.runOnUiThread {
          val ret = JSObject()
          ret.put("value", value ?: "")
          invoke.resolve(ret)
        }
      }
    } catch (e: Exception) {
      invoke.reject(e.message)
    }
  }

  @Command
  fun trackEvent(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(TrackEventArgs::class.java)
      Adjust.trackEvent(AdjustEvent(args.eventToken))
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message)
    }
  }
}

@InvokeArg
class InitArgs {
  lateinit var appToken: String
  var environment: String = "sandbox"
}

@InvokeArg
class TrackEventArgs {
  lateinit var eventToken: String
}

@InvokeArg
class OpenActivityArgs {
  lateinit var className: String
  var extras: Map<String, String>? = null
}

@InvokeArg
class UaArgs {
  lateinit var suffix: String
  var adid: String = ""
}
