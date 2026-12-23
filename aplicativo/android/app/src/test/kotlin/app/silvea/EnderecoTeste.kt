package app.silvea

import app.silvea.nucleo.Endereco
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EnderecoTeste {
    private fun de(s: String) = Endereco.de(s, "https", "silvea.exemplo")

    @Test fun `o nome basta, e o endereco copiado tambem serve`() {
        for (s in listOf("lumiar", " Lumiar ", "lumiar.silvea.exemplo", "https://lumiar.silvea.exemplo/agenda?dia=1", "HTTP://LUMIAR.SILVEA.EXEMPLO"))
            assertEquals(s, "https://lumiar.silvea.exemplo", de(s)?.raiz)
        assertEquals("http://lumiar.localhost:8081", Endereco.de("http://lumiar.localhost/hoje", "http", "localhost:8081")?.raiz)
    }

    @Test fun `a senha nao vai para endereco de fora`() {
        for (s in listOf("", "lumiar.outro.com", "https://lumiar.silvea.exemplo.outro.com", "lumiar@outro.com", "a.lumiar", "painel", "-lumiar", "lu miar", "lumiar.silvea.exemplo:9000", "silvea.exemplo"))
            assertNull(s, de(s))
    }

    @Test fun `so o endereco da clinica navega por dentro`() {
        val e = de("lumiar")!!
        for (s in listOf("https://lumiar.silvea.exemplo", "https://lumiar.silvea.exemplo/hoje", "https://lumiar.silvea.exemplo?x=1")) assertTrue(s, e.contem(s))
        for (s in listOf("http://lumiar.silvea.exemplo/", "https://lumiar.silvea.exemplo.outro.com/", "https://lumiar.silvea.exemplo@outro.com/", "https://aroeira.silvea.exemplo/", "javascript:1"))
            assertFalse(s, e.contem(s))
    }
}
