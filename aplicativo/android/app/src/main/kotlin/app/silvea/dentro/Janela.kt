package app.silvea.dentro

import android.Manifest.permission.CAMERA
import android.Manifest.permission.RECORD_AUDIO
import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.view.ViewGroup
import android.webkit.PermissionRequest
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.core.net.toUri
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import app.silvea.BuildConfig
import app.silvea.Casa
import app.silvea.nucleo.Endereco
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** O que só a atividade consegue fazer pela tela. */
interface Mundo {
    /** Pede ao Android o que falta. Responde com o que a pessoa deixou. */
    fun permissao(quais: Array<String>, deixou: (Set<String>) -> Unit)
    fun escolheArquivo(p: WebChromeClient.FileChooserParams, veio: (Array<Uri>?) -> Unit)
    fun abreFora(i: Intent)
}

/**
 * As telas de sempre, por dentro do aplicativo. Só navega no endereço da própria clínica: qualquer outro abre no
 * navegador do aparelho. A ponte também só responde a esse endereço.
 */
@SuppressLint("ViewConstructor")
class Janela(context: Context, private val casa: Casa, private val endereco: Endereco, private val mundo: Mundo) : WebView(context), Casa.Tela {
    private var volta: JavaScriptReplyProxy? = null
    private var pendente: String? = null
    private val ditado = Ditado(context) { q, texto -> diz("fala", "q" to q, "texto" to texto) }
    var falhou: (Boolean) -> Unit = {}
    var morreu: () -> Unit = {}

    init {
        // Sem tamanho dito, o Android conta a altura da tela como zero para a página, e todo pop-out abre fora da vista.
        layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
        @SuppressLint("SetJavaScriptEnabled")
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.userAgentString = casa.agente
        settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
        settings.allowFileAccess = false
        settings.allowContentAccess = false
        settings.setGeolocationEnabled(false)
        settings.setSupportZoom(false)
        // O tamanho de letra do aparelho vale aqui dentro também, até onde a tela aguenta sem quebrar.
        settings.textZoom = (resources.configuration.fontScale * 100).toInt().coerceIn(100, 130)
        isVerticalScrollBarEnabled = false
        overScrollMode = OVER_SCROLL_NEVER
        // A margem das barras e do teclado já é do aplicativo. Contada de novo aqui, sobraria um vão.
        ViewCompat.setOnApplyWindowInsetsListener(this) { _, _ -> WindowInsetsCompat.CONSUMED }
        setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        webViewClient = Navega()
        webChromeClient = Pede()
        if (WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) {
            WebViewCompat.addWebMessageListener(this, "silveaApp", setOf(endereco.raiz)) { _, m, _, principal, proxy ->
                if (principal) m.data?.let { ouve(it, proxy) }
            }
        }
        loadUrl(endereco.raiz + "/")
    }

    private fun ouve(texto: String, proxy: JavaScriptReplyProxy) {
        when (val m = DaTela.le(texto)) {
            null -> return
            DaTela.TemVoz -> ditado.temAqui { diz("voz", "aqui" to it) }
            is DaTela.Ouve -> mundo.permissao(arrayOf(RECORD_AUDIO)) {
                if (RECORD_AUDIO in it) ditado.ouve(m.aqui) else diz("fala", "q" to "erro", "texto" to "not-allowed")
            }
            DaTela.Cala -> ditado.cala()
            is DaTela.Onde -> {
                volta = proxy
                casa.ouviu(m)
                pendente?.let { pendente = null; vai(it) }
            }
            else -> casa.ouviu(m)
        }
    }

    private fun diz(t: String, vararg campos: Pair<String, Any>): Boolean {
        val v = volta ?: return false
        if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return false
        val m = JsonObject(mapOf("t" to JsonPrimitive(t)) + campos.associate { (k, x) -> k to if (x is Boolean) JsonPrimitive(x) else JsonPrimitive(x.toString()) })
        v.postMessage(m.toString())
        return true
    }
    /** Antes de a tela se apresentar, o pedido espera: ela abre já no lugar certo. */
    override fun vai(caminho: String) { if (!diz("vai", "caminho" to caminho)) pendente = caminho }
    override fun abre(q: String) { diz("abre", "q" to q) }
    override fun mexeu() { diz("mexeu") }
    override fun recarrega(raiz: String) = loadUrl(raiz)

    fun volta() {
        if (casa.janelaAberta) diz("volta") else if (canGoBack()) goBack() else vai("/hoje")
    }
    fun solta() {
        ditado.solta()
        volta = null
        destroy()
    }

    private inner class Navega : WebViewClient() {
        override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest): Boolean {
            val url = r.url.toString()
            if (endereco.contem(url)) return false
            // Só o toque de uma pessoa abre outro lugar.
            if (r.isForMainFrame && r.hasGesture() && r.url.scheme in FORA) {
                val i = Intent(if (r.url.scheme == "tel") Intent.ACTION_DIAL else Intent.ACTION_VIEW, r.url)
                try { mundo.abreFora(i) } catch (_: ActivityNotFoundException) { /* aparelho sem telefone ou sem navegador */ }
            }
            return true
        }
        override fun onPageStarted(v: WebView, url: String, icone: Bitmap?) {
            volta = null
            falhou(false)
            if (url.toUri().path == "/entrar") casa.saiu()
        }
        override fun onReceivedError(v: WebView, r: WebResourceRequest, e: WebResourceError) { if (r.isForMainFrame) falhou(true) }
        override fun onRenderProcessGone(v: WebView, d: RenderProcessGoneDetail): Boolean {
            morreu()
            return true
        }
    }

    private inner class Pede : WebChromeClient() {
        override fun onPermissionRequest(r: PermissionRequest) {
            if (r.origin.toString().trimEnd('/') != endereco.raiz) return r.deny()
            val pede = r.resources.mapNotNull { SENTIDOS[it]?.let { p -> it to p } }
            if (pede.isEmpty()) return r.deny()
            mundo.permissao(pede.map { it.second }.toTypedArray()) { deixou ->
                val sim = pede.filter { it.second in deixou }.map { it.first }
                if (sim.isEmpty()) r.deny() else r.grant(sim.toTypedArray())
            }
        }
        override fun onShowFileChooser(v: WebView, veio: ValueCallback<Array<Uri>>, p: FileChooserParams): Boolean {
            mundo.escolheArquivo(p) { veio.onReceiveValue(it) }
            return true
        }
    }

    private companion object {
        val FORA = setOf("https", "http", "tel", "mailto", "whatsapp")
        val SENTIDOS = mapOf(PermissionRequest.RESOURCE_VIDEO_CAPTURE to CAMERA, PermissionRequest.RESOURCE_AUDIO_CAPTURE to RECORD_AUDIO)
    }
}
