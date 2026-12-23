package app.silvea

import androidx.compose.ui.graphics.toArgb
import app.silvea.desenho.Cor
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test

/** As cores do aplicativo são as da tela. Mudou lá, muda aqui. */
class TemaTeste {
    private val css = File("../../../web/src/app.css").readText()
    private fun daTela(nome: String) = Regex("--$nome:\\s*(#[0-9a-fA-F]{6})").find(css)?.groupValues?.get(1)?.uppercase()

    @Test fun `mesmas cores da tela`() {
        val iguais = mapOf(
            "tinta" to Cor.tinta, "tinta-2" to Cor.tinta2, "tinta-3" to Cor.tinta3, "nevoa" to Cor.nevoa, "bandeja" to Cor.bandeja,
            "linha" to Cor.linha, "linha-forte" to Cor.linhaForte, "cor" to Cor.cor, "sobre-cor" to Cor.sobreCor, "suave" to Cor.suave, "atencao" to Cor.atencao,
        )
        for ((nome, cor) in iguais) assertEquals(nome, daTela(nome), "#%06X".format(cor.toArgb() and 0xFFFFFF))
    }
}
