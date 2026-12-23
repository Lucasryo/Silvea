package app.silvea

import app.silvea.dentro.DaTela
import app.silvea.nucleo.uuid7
import app.silvea.papel.Papeis
import java.util.UUID
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PonteTeste {
    @Test fun `o dia so aparece em Hoje, sem janela e sem trava`() {
        fun noDia(m: String) = (DaTela.le(m) as DaTela.Onde).noDia
        assertTrue(noDia("""{"t":"onde","caminho":"/hoje","aberto":false,"travada":false}"""))
        assertTrue(noDia("""{"t":"onde","caminho":"/"}"""))
        assertFalse(noDia("""{"t":"onde","caminho":"/agenda"}"""))
        assertFalse(noDia("""{"t":"onde","caminho":"/hoje","aberto":true}"""))
        assertFalse(noDia("""{"t":"onde","caminho":"/hoje","travada":true}"""))
    }

    @Test fun `o menu vem da tela`() {
        val m = (DaTela.le("""{"t":"menu","abas":[{"raiz":"hoje","nome":"Hoje","n":0},{"raiz":"agenda","nome":"Agenda","n":3}],"mais":true,"busca":true}""") as DaTela.OMenu).menu
        assertEquals(listOf("Hoje", "Agenda"), m.abas.map { it.nome })
        assertEquals(3, m.abas[1].n)
        assertTrue(m.busca)
    }

    @Test fun `mensagem estranha e ignorada`() {
        for (m in listOf("", "{", "[]", "{}", """{"t":"nova"}""", """{"t":"onde"}""", """{"t":"arquivo","nome":"x"}""")) assertNull(m, DaTela.le(m))
    }

    @Test fun `nome de arquivo nao anda de pasta`() {
        assertEquals("receita.pdf", Papeis.limpo("../../databases/receita.pdf"))
        assertEquals("a.csv", Papeis.limpo("C:\\x\\a.csv"))
        assertEquals("arquivo", Papeis.limpo(".."))
        assertEquals("arquivo", Papeis.limpo(""))
        assertEquals("Atestado de Nair.pdf", Papeis.limpo("Atestado de Nair.pdf"))
    }

    @Test fun `o id da consulta e da versao 7 e carrega a hora`() {
        val u = UUID.fromString(uuid7(1_797_859_200_000))
        assertEquals(7, u.version())
        assertEquals(2, u.variant())
        assertEquals(1_797_859_200_000, u.mostSignificantBits ushr 16)
        assertEquals(1000, List(1000) { uuid7() }.toSet().size)
    }
}
