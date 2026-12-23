package app.silvea.nucleo

import java.io.IOException
import java.net.InetAddress
import java.util.concurrent.TimeUnit
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import okhttp3.Call
import okhttp3.Callback
import okhttp3.Dns
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response

/** Onde moram os cookies. No aparelho é o lugar da própria tela: entrar numa vale para a outra, e sair também. */
interface Cookies {
    fun le(url: String): String?
    fun guarda(url: String, valor: String)
}

/** `status` zero é falta de internet. `message` já está pronta para a pessoa ler. */
class Falha(val status: Int, val codigo: String, mensagem: String) : Exception(mensagem) {
    val semInternet get() = status == 0
    val semSessao get() = status == 401
}

@Serializable
private data class CorpoDoErro(val erro: Erro) {
    @Serializable
    data class Erro(val codigo: String = "interno", val mensagem: String = "Algo falhou aqui. Tente de novo.")
}

/** O pedaço da API que o aplicativo usa sozinho. Todo o resto é da tela de sempre. */
class Servidor(private val raiz: String, private val cookies: Cookies, agente: String, cliente: OkHttpClient = CLIENTE) {
    private val cliente = cliente.newBuilder().addInterceptor { c ->
        val pedido = c.request().newBuilder().header("User-Agent", agente).header("x-silvea", "1")
        cookies.le(c.request().url.toString())?.let { pedido.header("Cookie", it) }
        c.proceed(pedido.build()).also { r -> r.headers("Set-Cookie").forEach { cookies.guarda(c.request().url.toString(), it) } }
    }.build()

    /** A última resposta de cada endereço, só na memória: o servidor diz "não mudou" e nada desce de novo. */
    private val vistas = HashMap<String, Pair<String, Any>>()

    suspend fun clinica(): Clinica = pede("/clinica", Clinica.serializer())
    suspend fun eu(): Eu = pede("/eu", Eu.serializer())
    suspend fun agenda(dia: String): Agenda = pede("/agenda?de=$dia&ate=$dia", Agenda.serializer())
    suspend fun bichos(ids: List<String>): List<Bicho> =
        pede("/animais?ids=${ids.joinToString(",")}", Lista.serializer(Bicho.serializer())).itens

    suspend fun abre(compromisso: String, id: String): String =
        pede("/atendimentos", Aberto.serializer(), """{"id":"$id","compromisso_id":"$compromisso"}""").id

    fun esquece() = synchronized(vistas) { vistas.clear() }

    private suspend fun <T : Any> pede(caminho: String, tipo: KSerializer<T>, corpo: String? = null): T {
        val url = "$raiz/api/v1$caminho"
        val antes = if (corpo == null) synchronized(vistas) { vistas[caminho] } else null
        val pedido = Request.Builder().url(url).apply {
            if (corpo != null) post(corpo.toRequestBody(JSON))
            antes?.let { header("If-None-Match", it.first) }
        }.build()
        val (r, texto) = try {
            cliente.newCall(pedido).espera()
        } catch (_: IOException) {
            throw Falha(0, "sem_conexao", "Sem internet. O que está na tela é de antes.")
        }
        if (r.code == 304 && antes != null) {
            @Suppress("UNCHECKED_CAST")
            return antes.second as T
        }
        if (!r.isSuccessful) {
            val e = runCatching { json.decodeFromString(CorpoDoErro.serializer(), texto).erro }.getOrDefault(CorpoDoErro.Erro())
            throw Falha(r.code, e.codigo, e.mensagem)
        }
        val lido = try {
            json.decodeFromString(tipo, texto)
        } catch (_: SerializationException) {
            // Wi-Fi de recepção que pede cadastro responde 200 com a página dele.
            throw Falha(502, "resposta_estranha", "A rede respondeu no lugar da Silvea. Confira o Wi-Fi.")
        }
        r.header("ETag")?.let { if (corpo == null) synchronized(vistas) { vistas[caminho] = it to lido } }
        return lido
    }

    companion object {
        private val JSON = "application/json".toMediaType()

        /** Endereço terminado em `localhost` é a própria máquina: só existe na versão de teste. */
        private val DNS = object : Dns {
            override fun lookup(hostname: String): List<InetAddress> =
                if (hostname.endsWith(".localhost")) listOf(InetAddress.getByAddress(hostname, byteArrayOf(127, 0, 0, 1)))
                else Dns.SYSTEM.lookup(hostname)
        }
        private val CLIENTE by lazy {
            OkHttpClient.Builder().dns(DNS).followRedirects(false)
                .connectTimeout(10, TimeUnit.SECONDS).readTimeout(20, TimeUnit.SECONDS).callTimeout(30, TimeUnit.SECONDS).build()
        }
    }
}

private suspend fun Call.espera(): Pair<Response, String> = suspendCancellableCoroutine { c ->
    c.invokeOnCancellation { cancel() }
    enqueue(object : Callback {
        override fun onFailure(call: Call, e: IOException) = c.resumeWithException(e)
        override fun onResponse(call: Call, response: Response) {
            // Lê fora da linha da tela, e o corpo pela metade também é falta de internet.
            val texto = try {
                response.use { it.body.string() }
            } catch (e: IOException) {
                return c.resumeWithException(e)
            }
            c.resume(response to texto)
        }
    })
}
