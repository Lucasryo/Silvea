package app.silvea.dia

import app.silvea.nucleo.Agenda
import app.silvea.nucleo.Compromisso
import app.silvea.nucleo.Eu
import java.time.Duration
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/** Uma pessoa do dia, já em palavras. */
data class Linha(
    val id: String,
    val paciente: String,
    val nome: String,
    val inicio: Instant,
    val hora: String,
    /** O tipo do horário. Em clínica de animal, com o nome do tutor. */
    val oque: String,
    val estado: String,
    val nota: String?,
    val situacao: Situacao,
) {
    /** Já está na clínica: é quem abre a tela. */
    val aqui get() = situacao == Situacao.COM_VOCE || situacao == Situacao.ESPERANDO
}

enum class Situacao { COM_VOCE, ESPERANDO, CONFIRMOU, MARCADO, FEITO }

/** O dia de quem atende. A ordem é a mesma da tela do computador: com você, quem espera há mais tempo, quem ainda vem. */
data class Dia(val titulo: String, val data: String, val fila: List<Linha>, val feitos: List<Linha>, val vazio: String?) {
    val agora get() = fila.firstOrNull()?.takeIf { it.aqui }
    val depois get() = if (agora == null) fila else fila.drop(1)
}

private val BR: Locale = Locale.forLanguageTag("pt-BR")
private val HORA = DateTimeFormatter.ofPattern("HH:mm", BR)
private val DATA = DateTimeFormatter.ofPattern("EEEE, d 'de' MMMM", BR)

fun plural(n: Int, um: String, varios: String) = if (n == 1) "1 $um" else "$n $varios"

fun duracao(min: Long): String = when {
    min < 60 -> "$min min"
    min % 60 == 0L -> "${min / 60} h"
    else -> "${min / 60} h ${min % 60}"
}

fun hoje(agora: Instant, fuso: String): String = agora.atZone(ZoneId.of(fuso)).toLocalDate().toString()

fun monta(a: Agenda, eu: Eu, agora: Instant, tutores: Map<String, String> = emptyMap()): Dia {
    val zona = ZoneId.of(eu.clinica.fuso)
    val bicho = eu.area == "veterinaria"
    val espera = if (eu.jeito == "sozinho") "esperando" else "na recepção"
    val tipos = a.tipos.associate { it.id to it.nome }
    val dia = agora.atZone(zona).toLocalDate()

    fun ha(q: Instant?, senao: Instant) = Duration.between(q ?: senao, agora).toMinutes().coerceAtLeast(0)
    fun linha(c: Compromisso, s: Situacao): Linha {
        val estado = when (s) {
            Situacao.COM_VOCE -> ha(c.comecou, c.inicio).let { if (it > 0) "Com você há ${duracao(it)}" else "Acabou de entrar" }
            Situacao.ESPERANDO -> ha(c.chegou, c.inicio).let { if (it > 0) "${espera.replaceFirstChar { x -> x.uppercase(BR) }} há ${duracao(it)}" else "Acabou de chegar" }
            Situacao.FEITO -> "Atendido"
            else -> c.atraso?.takeIf { it > 0 }?.let { "Avisou que atrasa $it min" } ?: if (s == Situacao.CONFIRMOU) "Confirmou" else "Ainda não confirmou"
        }
        val oque = listOfNotNull(tipos[c.tipo], tutores[c.paciente.id]?.let { "de $it" }).joinToString(", ")
        return Linha(c.id, c.paciente.id, c.paciente.nome, c.inicio, HORA.format(c.inicio.atZone(zona)), oque, estado, c.nota?.takeIf { it.isNotBlank() }, s)
    }

    val meus = a.compromissos.filter { it.profissional == eu.usuario.profissional && it.inicio.atZone(zona).toLocalDate() == dia }.sortedBy { it.inicio }
    fun com(situacao: String, s: Situacao) = meus.filter { it.situacao == situacao }.map { linha(it, s) }
    val esperando = meus.filter { it.situacao == "chegou" }.sortedBy { it.chegou ?: it.inicio }.map { linha(it, Situacao.ESPERANDO) }
    val vem = (com("confirmado", Situacao.CONFIRMOU) + com("marcado", Situacao.MARCADO)).sortedBy { it.inicio }
    val fila = com("atendimento", Situacao.COM_VOCE) + esperando + vem
    val feitos = com("finalizado", Situacao.FEITO)
    val um = if (bicho) "animal" else "paciente"
    val uns = if (bicho) "animais" else "pacientes"
    return Dia(
        titulo = when {
            fila.isNotEmpty() -> plural(fila.size, "$um pela frente", "$uns pela frente")
            feitos.isNotEmpty() -> "Todos atendidos"
            else -> "Dia livre"
        },
        data = DATA.format(dia).replaceFirstChar { it.uppercase(BR) },
        fila = fila,
        feitos = feitos,
        vazio = when {
            fila.isNotEmpty() -> null
            feitos.isNotEmpty() -> "Você atendeu todo mundo de hoje. Se alguém encaixar, aparece aqui na hora."
            else -> "Ninguém marcado para hoje. Quando marcarem, aparece aqui."
        },
    )
}
