package app.silvea.dentro

import app.silvea.nucleo.json
import kotlinx.serialization.Serializable

@Serializable
data class Aba(val raiz: String, val nome: String, val n: Int = 0)

@Serializable
data class Menu(val abas: List<Aba> = listOf(Aba("hoje", "Hoje"), Aba("agenda", "Agenda")), val mais: Boolean = true, val busca: Boolean = false)

/**
 * O que a tela conta ao aplicativo. Uma mensagem estranha é ignorada: a tela pode ser mais nova que o aplicativo.
 * O outro lado é `web/src/nucleo/noapp-liga.svelte.ts`.
 */
sealed interface DaTela {
    @Serializable data class Onde(val caminho: String, val aberto: Boolean = false, val travada: Boolean = false) : DaTela {
        val noDia get() = (caminho == "/" || caminho == "/hoje") && !aberto && !travada
    }
    data class OMenu(val menu: Menu) : DaTela
    data object Mudou : DaTela
    @Serializable class Arquivo(val nome: String, val tipo: String = "", val dados: String) : DaTela
    data object TemVoz : DaTela
    @Serializable data class Ouve(val aqui: Boolean = false) : DaTela
    data object Cala : DaTela
    data object QuerTrava : DaTela
    data object OutraClinica : DaTela

    companion object {
        @Serializable private data class Nome(val t: String)

        fun le(texto: String): DaTela? = runCatching {
            when (json.decodeFromString<Nome>(texto).t) {
                "onde" -> json.decodeFromString<Onde>(texto)
                "menu" -> OMenu(json.decodeFromString(texto))
                "mudou" -> Mudou
                "arquivo" -> json.decodeFromString<Arquivo>(texto)
                "temVoz" -> TemVoz
                "ouve" -> json.decodeFromString<Ouve>(texto)
                "cala" -> Cala
                "trava" -> QuerTrava
                "outraClinica" -> OutraClinica
                else -> null
            }
        }.getOrNull()
    }
}
