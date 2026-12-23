package app.silvea

import app.silvea.nucleo.Cookies
import app.silvea.nucleo.Falha
import app.silvea.nucleo.Servidor
import kotlinx.coroutines.runBlocking
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

class ServidorTeste {
    private val falso = MockWebServer()
    private val cookies = object : Cookies {
        var valor: String? = "silvea=abc"
        override fun le(url: String) = valor
        override fun guarda(url: String, valor: String) { this.valor = valor.substringBefore(';') }
    }
    private lateinit var s: Servidor

    @Before fun abre() {
        falso.start()
        s = Servidor(falso.url("").toString().trimEnd('/'), cookies, "teste")
    }
    @After fun fecha() = falso.close()

    private fun responde(codigo: Int, corpo: String, vararg cabecalhos: Pair<String, String>) =
        falso.enqueue(MockResponse.Builder().code(codigo).body(corpo).apply { cabecalhos.forEach { addHeader(it.first, it.second) } }.build())
    private fun falha(faz: suspend () -> Unit) = assertThrows(Falha::class.java) { runBlocking { faz() } }

    @Test fun `leva a sessao e guarda a nova`() = runBlocking {
        responde(200, """{"nome":"Lumiar","slug":"lumiar"}""", "Set-Cookie" to "silvea=def; HttpOnly")
        assertEquals("Lumiar", s.clinica().nome)
        val p = falso.takeRequest()
        assertEquals("/api/v1/clinica", p.target)
        assertEquals("silvea=abc", p.headers["Cookie"])
        assertEquals("1", p.headers["x-silvea"])
        assertEquals("silvea=def", cookies.valor)
    }

    @Test fun `nao mudou, nao desce de novo`() = runBlocking {
        responde(200, """{"agora":"2026-12-21T13:20:00Z","compromissos":[]}""", "ETag" to "\"7\"")
        responde(304, "")
        val um = s.agenda("2026-12-21")
        assertSame(um, s.agenda("2026-12-21"))
        assertNull(falso.takeRequest().headers["If-None-Match"])
        assertEquals("\"7\"", falso.takeRequest().headers["If-None-Match"])
    }

    @Test fun `abrir a consulta leva o horario e o id`() = runBlocking {
        responde(201, """{"id":"a1","outro":2}""")
        assertEquals("a1", s.abre("c1", "a1"))
        assertEquals("""{"id":"a1","compromisso_id":"c1"}""", falso.takeRequest().body?.utf8())
    }

    @Test fun `o erro do servidor chega em palavras`() {
        responde(409, """{"erro":{"codigo":"conflito","mensagem":"Outra pessoa já abriu."}}""")
        assertEquals("Outra pessoa já abriu.", falha { s.abre("c1", "a1") }.message)
        responde(401, """{"erro":{"codigo":"sessao"}}""")
        assertTrue(falha { s.eu() }.semSessao)
        responde(502, "<html>")
        assertEquals("Algo falhou aqui. Tente de novo.", falha { s.eu() }.message)
    }

    @Test fun `rede que responde no lugar da Silvea nao passa por ela`() {
        responde(200, "<html>Aceite os termos do Wi-Fi</html>")
        assertEquals("resposta_estranha", falha { s.eu() }.codigo)
    }

    @Test fun `sem internet e dito assim`() {
        falso.close()
        assertTrue(falha { s.eu() }.semInternet)
    }
}
