package app.silvea.nucleo

/** Onde uma clínica atende. A pessoa digita só o nome; o resto do endereço já vem no aplicativo. */
data class Endereco(val nome: String, val raiz: String) {
    /** Este endereço é desta clínica? Outro nome, outra porta ou sem https não é. */
    fun contem(url: String): Boolean = url == raiz || url.startsWith("$raiz/") || url.startsWith("$raiz?")

    companion object {
        private val NOME = Regex("[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?")

        /**
         * Aceita `lumiar`, `Lumiar ` e o endereço inteiro copiado do navegador. Endereço de outro lugar volta nulo:
         * é para lá que a senha iria.
         */
        fun de(digitado: String, esquema: String, dominio: String): Endereco? {
            val limpo = digitado.trim().lowercase()
                .removePrefix("https://").removePrefix("http://")
                .substringBefore('/').substringBefore('?').substringBefore('#')
            val nome = when {
                limpo.endsWith(".$dominio") -> limpo.removeSuffix(".$dominio")
                // Quem copia do navegador pode trazer o domínio sem a porta.
                limpo.endsWith("." + dominio.substringBefore(':')) -> limpo.removeSuffix("." + dominio.substringBefore(':'))
                else -> limpo
            }
            // `painel` é da equipe da Silvea, não é clínica.
            if (nome == "painel" || !NOME.matches(nome)) return null
            return Endereco(nome, "$esquema://$nome.$dominio")
        }
    }
}
