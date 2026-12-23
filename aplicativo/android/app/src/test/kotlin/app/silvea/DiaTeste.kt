package app.silvea

import app.silvea.dia.duracao
import app.silvea.dia.hoje
import app.silvea.dia.monta
import app.silvea.nucleo.Eu
import app.silvea.nucleo.json
import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DiaTeste {
    private val dia = monta(Exemplo.agenda, Exemplo.eu, Exemplo.agora)

    @Test fun `quem esta com voce, quem espera, quem ainda vem`() {
        assertEquals(listOf("3", "4", "5", "6", "7"), dia.fila.map { it.id })
        assertEquals("Nair Coelho", dia.agora?.nome)
        assertEquals(listOf("1", "2"), dia.feitos.map { it.id })
        assertEquals("5 pacientes pela frente", dia.titulo)
        assertEquals("Segunda-feira, 21 de dezembro", dia.data)
    }

    @Test fun `o que se le de cada um`() {
        assertEquals(listOf("Com você há 18 min", "Na recepção há 5 min", "Confirmou", "Avisou que atrasa 10 min", "Ainda não confirmou"), dia.fila.map { it.estado })
        assertEquals("10:00", dia.fila[0].hora)
        assertEquals("Consulta", dia.fila[0].oque)
    }

    @Test fun `dia de outra pessoa nao aparece, nem quem faltou`() {
        assertFalse((dia.fila + dia.feitos).any { it.id == "9" || it.id == "8" })
    }

    @Test fun `sozinha nao tem recepcao, e animal tem tutor`() {
        val eu = Exemplo.eu.copy(jeito = "sozinho", area = "veterinaria")
        val d = monta(Exemplo.agenda, eu, Exemplo.agora, mapOf("pac-4" to "Célia"))
        assertEquals("Esperando há 5 min", d.fila[1].estado)
        assertEquals("Consulta, de Célia", d.fila[1].oque)
        assertEquals("5 animais pela frente", d.titulo)
    }

    @Test fun `dia vazio e dia terminado dizem coisas diferentes`() {
        val livre = monta(Exemplo.agenda.copy(compromissos = emptyList()), Exemplo.eu, Exemplo.agora)
        assertEquals("Dia livre", livre.titulo)
        val fim = monta(Exemplo.agenda.copy(compromissos = Exemplo.agenda.compromissos.filter { it.situacao == "finalizado" }), Exemplo.eu, Exemplo.agora)
        assertEquals("Todos atendidos", fim.titulo)
        assertNull(fim.agora)
    }

    @Test fun `o dia e o da clinica, nao o do celular`() {
        val noite = Instant.parse("2026-12-22T01:30:00Z")
        assertEquals("2026-12-21", hoje(noite, "America/Sao_Paulo"))
        assertEquals("2026-12-22", hoje(noite, "UTC"))
        assertEquals("1 h 5", duracao(65))
        assertEquals("2 h", duracao(120))
    }

    @Test fun `so quem atende tem o dia nativo`() {
        assertTrue(Exemplo.eu.atende)
        assertFalse(Exemplo.eu.copy(provisoria = true).atende)
        assertFalse(Exemplo.eu.copy(permissoes = setOf("VerAgenda")).atende)
        assertFalse(Exemplo.eu.copy(usuario = Exemplo.eu.usuario.copy(profissional = null)).atende)
    }

    @Test fun `campo novo do servidor nao quebra o aplicativo velho`() {
        val eu = json.decodeFromString(Eu.serializer(), """{"usuario":{"id":"1","nome":"Lia","novo":1},"clinica":{"nome":"Horta","slug":"horta","fuso":"America/Sao_Paulo"},"permissoes":["X"],"coisa":{"a":[]}}""")
        assertEquals("Lia", eu.usuario.nome)
        assertFalse(eu.atende)
    }
}
