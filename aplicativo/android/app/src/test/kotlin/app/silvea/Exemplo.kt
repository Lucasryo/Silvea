package app.silvea

import app.silvea.nucleo.Agenda
import app.silvea.nucleo.Clinica
import app.silvea.nucleo.Compromisso
import app.silvea.nucleo.Curto
import app.silvea.nucleo.Eu
import app.silvea.nucleo.Usuario
import java.time.Instant

/** O dia dos dados de exemplo: segunda, 21/12/2026, 10:20 em São Paulo. */
object Exemplo {
    val agora: Instant = Instant.parse("2026-12-21T13:20:00Z")
    val eu = Eu(Usuario("u1", "Dra. Marina Falcão", "p1"), Clinica("Lumiar", "lumiar"), setOf("EditarProntuario", "VerAgenda", "VerFichaPaciente"))
    fun hora(h: String): Instant = Instant.parse("2026-12-21T$h:00-03:00".let { java.time.OffsetDateTime.parse(it).toInstant().toString() })
    fun marca(id: String, nome: String, h: String, situacao: String, de: String = "p1", nota: String? = null, chegou: String? = null, comecou: String? = null, atraso: Int? = null) =
        Compromisso(id, Curto("pac-$id", nome), de, "t1", hora(h), hora(h).plusSeconds(1800), situacao, nota, chegou?.let(::hora), comecou?.let(::hora), atraso)

    val agenda = Agenda(
        agora,
        listOf(Curto("t1", "Consulta")),
        listOf(
            marca("6", "Tereza Nunes", "11:30", "marcado", atraso = 10),
            marca("1", "Otávio Senna", "08:30", "finalizado"),
            marca("2", "Alice Bandeira", "09:00", "finalizado"),
            marca("3", "Nair Coelho", "10:00", "atendimento", nota = "Trouxe os exames de sangue.", comecou = "10:02"),
            marca("5", "Bruno Lacerda", "11:00", "confirmado"),
            marca("4", "Rosa Amaral", "10:30", "chegou", chegou = "10:15"),
            marca("9", "Pedro Vidal", "10:30", "confirmado", de = "p2"),
            marca("8", "Rui Sampaio", "15:00", "faltou"),
            marca("7", "Joana Tavares", "14:00", "marcado"),
        ),
    )
}
