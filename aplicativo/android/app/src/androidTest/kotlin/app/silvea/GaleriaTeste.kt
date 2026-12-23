package app.silvea

import android.content.Context
import android.content.Intent
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebStorage
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import app.silvea.dentro.Janela
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.regex.Pattern
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Uma foto de cada tela que importa, com cada pessoa de cada tipo de clínica, no celular simulado. O roteiro está em
 * `assets/galeria.json`. Uma tela que não abre não para as outras: a lista do que faltou sai no fim. Só roda quando o
 * commit pede, com `[galeria]`.
 */
@RunWith(AndroidJUnit4::class)
class GaleriaTeste {
    private val teste = InstrumentationRegistry.getInstrumentation()
    private val celular = UiDevice.getInstance(teste)
    private val casa = teste.targetContext
    private val toque = asset("toca.js").replace(Regex("(?m)^\\s*//.*$"), "")
    private val faltou = mutableListOf<String>()
    private var quem = ""
    private var n = 0

    private fun asset(nome: String) = teste.context.assets.open(nome).bufferedReader().readText()
    private fun espera(s: BySelector, ms: Long = 20_000): UiObject2? = celular.wait(Until.findObject(s), ms)
    private fun toca(s: BySelector, ms: Long = 20_000) {
        val o = espera(s, ms)
        if (o == null) faltou += "$quem: $s" else o.click()
    }
    private fun foto(nome: String) {
        celular.waitForIdle(1200)
        // Pop-out aberto tem de caber na tela: escurecer o fundo sem mostrar o cartão já passou uma vez.
        val fora = pergunta("[...document.querySelectorAll('dialog[open] .carta-pop')].filter((c) => { const r = c.getBoundingClientRect(); return r.height < 60 || r.top < -1 || r.bottom > innerHeight + 1 }).length")
        if (fora.isNotEmpty() && fora != "0") faltou += "$quem: $nome abriu fora da tela"
        // Página mais larga que a tela empurra a barra de baixo para fora.
        val larga = pergunta("(() => { const p = document.scrollingElement.scrollWidth - document.documentElement.clientWidth, b = document.querySelector('.barra')?.getBoundingClientRect().bottom ?? 0; return p > 1 || b > visualViewport.height + 2 ? 'sobra ' + p + ', barra em ' + Math.round(b) + ' de ' + Math.round(visualViewport.height) : '' })()")
        if (larga.isNotEmpty()) faltou += "$quem: $nome, $larga"
        celular.executeShellCommand("screencap -p /data/local/tmp/passos/$quem-%02d-${nome.replace(' ', '-')}.png".format(++n))
    }

    private fun janela(): Janela? {
        var achada: Janela? = null
        fun procura(v: View) {
            if (v is Janela) achada = v else if (v is ViewGroup) for (i in 0 until v.childCount) procura(v.getChildAt(i))
        }
        teste.runOnMainSync { ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).forEach { procura(it.window.decorView) } }
        return achada
    }
    private fun pergunta(js: String): String {
        val j = janela() ?: return ""
        val veio = CountDownLatch(1)
        var r = ""
        teste.runOnMainSync { j.evaluateJavascript(js) { r = it.orEmpty().trim('"'); veio.countDown() } }
        veio.await(15, TimeUnit.SECONDS)
        return r
    }
    /** A tela parou de carregar e o texto dela não muda mais. */
    private fun assenta() {
        var antes = ""
        repeat(20) {
            Thread.sleep(400)
            val agora = pergunta("(document.querySelector('main .ossos, main [aria-busy=true]') ? 'indo' : 'pronta') + (document.querySelector('main')?.innerText.length ?? 0)")
            if (agora.startsWith("pronta") && agora == antes) return
            antes = agora
        }
    }
    private fun tocaDentro(texto: String): Boolean = pergunta("$toque(${JsonPrimitive(texto)})").isNotEmpty()

    private fun entra(email: String, atende: Boolean) {
        val (nome, clinica) = email.split('@')
        quem = "$clinica-$nome"
        n = 0
        teste.runOnMainSync {
            CookieManager.getInstance().removeAllCookies(null)
            WebStorage.getInstance().deleteAllData()
        }
        casa.getSharedPreferences("silvea", Context.MODE_PRIVATE).edit().clear().putString("clinica", clinica).commit()
        casa.startActivity(Intent(casa, Porta::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK))
        val entrar = By.text("Entrar").clazz("android.widget.Button")
        espera(entrar, 60_000)
        // Entre uma pessoa e outra a tela recomeça: os campos somem por um instante depois de aparecer.
        val campo = By.clazz("android.widget.EditText")
        (1..40).any { celular.findObjects(campo).size >= 2 || run { Thread.sleep(500); false } }
        val campos = celular.findObjects(campo)
        campos[0].text = "$email.exemplo"
        campos[1].text = "silvea-exemplo"
        toca(entrar)
        // Celular simulado cansado às vezes segura o dedo demais: se a tela não saiu do lugar, toca de novo.
        if (!celular.wait(Until.gone(entrar), 10_000)) toca(entrar)
        if (atende) { if (espera(By.textContains("pela frente"), 60_000) == null) faltou += "$quem: o dia" }
        else (1..40).any { pergunta("location.pathname") !in listOf("", "/entrar") || run { Thread.sleep(500); false } }
        assenta()
    }

    private fun passo(p: JsonObject) {
        val nome = p.getValue("foto").jsonPrimitive.content
        // As janelas fecham com o gesto de voltar do aparelho, como a pessoa faz.
        repeat(3) {
            if (pergunta("document.querySelector('dialog[open]') ? 'sim' : ''") == "sim") {
                celular.pressBack()
                Thread.sleep(500)
            }
        }
        val caminho = p["vai"]?.jsonPrimitive?.content
        if (caminho != null) {
            val j = janela()
            teste.runOnMainSync { j?.vai(caminho) }
            Thread.sleep(600)
            assenta()
        }
        if ("consulta" in p) {
            if (caminho == null) toca(By.desc(Pattern.compile("(Continuar com|Atender) .*")))
            else if (!tocaDentro("Continuar com")) faltou += "$quem: $nome, continuar"
            Thread.sleep(1500)
            assenta()
        }
        p["toca"]?.jsonArray?.forEach {
            val t = it.jsonPrimitive.content
            if (!tocaDentro(t)) faltou += "$quem: $nome, $t"
            // As peças em 3D ainda baixam o modelo.
            Thread.sleep(if (t.startsWith("#") || nome == "corpo" || nome.startsWith("boca")) 5_000 else 900)
            assenta()
        }
        foto(nome)
    }

    @Test fun cadaPessoa() {
        val filtro = Regex(InstrumentationRegistry.getArguments().getString("quem") ?: ".*")
        Json.parseToJsonElement(asset("galeria.json")).jsonArray.map { it.jsonObject }.forEach { g ->
            val email = g.getValue("quem").jsonPrimitive.content
            if (!filtro.containsMatchIn(email)) return@forEach
            val passos = g.getValue("passos").jsonArray.map { it.jsonObject }
            runCatching {
                entra(email, passos.any { "dia" in it })
                passos.forEach(::passo)
            }.onFailure { faltou += "$quem: parou, ${it.javaClass.simpleName} ${it.message}" }
        }
        assertEquals("", faltou.joinToString("\n"))
    }

    /** O que é do próprio Android: a digital, a permissão do microfone, o papel e a impressão. */
    @Test fun oQueEDoAparelho() {
        if (!Regex(InstrumentationRegistry.getArguments().getString("quem") ?: ".*").containsMatchIn("aparelho")) return
        celular.executeShellCommand("locksettings set-pin 2468")
        try {
            entra("davi@lumiar", true)
            quem = "aparelho"
            espera(By.text("Usar"))
            foto("usar a digital")
            toca(By.text("Agora não"))

            passo(JsonObject(mapOf("foto" to JsonPrimitive("consulta"), "consulta" to JsonPrimitive(true))))
            tocaDentro("Ditar")
            Thread.sleep(1500)
            foto("aviso do ditado")
            tocaDentro("Entendi, ditar")
            Thread.sleep(3_000)
            foto("pede o microfone")
            celular.pressBack()

            val j = janela()
            teste.runOnMainSync { j?.vai("/agenda") }
            assenta()
            tocaDentro("Ver: ")
            Thread.sleep(700)
            tocaDentro("Imprimir a agenda")
            assenta()
            foto("imprimir a agenda")
            (1..20).any { tocaDentro("Abrir, imprimir ou guardar") || run { Thread.sleep(500); false } }
            espera(By.textContains("folha"), 40_000)
            foto("papel")
            toca(By.text("Imprimir"))
            Thread.sleep(4_000)
            foto("impressora")
            celular.pressBack()

            // Fechado e aberto de novo com a digital ligada: nada da clínica aparece antes do dedo.
            casa.getSharedPreferences("silvea", Context.MODE_PRIVATE).edit().putBoolean("digital", true).commit()
            casa.startActivity(Intent(casa, Porta::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK))
            Thread.sleep(3_000)
            foto("pede a digital")
            celular.pressBack()
            espera(By.text("Abrir a Silvea"))
            foto("trancada")
        } finally {
            celular.executeShellCommand("locksettings clear --old 2468")
        }
        assertEquals("", faltou.joinToString("\n"))
    }
}
