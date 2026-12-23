package app.silvea

import android.content.Intent
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.Direction
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import java.io.File
import java.util.regex.Pattern
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * O caminho inteiro num celular simulado, contra o servidor de exemplo de verdade: achar a clínica, entrar, ver o dia,
 * atender, imprimir e sair. Olha e toca só por fora, como uma pessoa: o relógio do aplicativo anda sozinho. Roda no GitHub. As imagens de cada passo saem com o resultado.
 */
@RunWith(AndroidJUnit4::class)
class CaminhoTeste {
    private val celular = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
    private val casa = InstrumentationRegistry.getInstrumentation().targetContext
    private val fotos = File(casa.getExternalFilesDir(null), "passos").apply { mkdirs() }
    private var n = 0

    private fun foto(nome: String) {
        celular.waitForIdle(1500)
        celular.executeShellCommand("screencap -p /data/local/tmp/passos/%02d-$nome.png".format(++n))
        celular.dumpWindowHierarchy(File(fotos, "%02d-$nome.xml".format(n)))
    }
    private fun acha(s: BySelector, espera: Long = 30_000): UiObject2 {
        val o = celular.wait(Until.findObject(s), espera)
        if (o == null) foto("nao-achei")
        assertNotNull("não achei $s", o)
        return o
    }
    private fun toca(s: BySelector, espera: Long = 30_000) = acha(s, espera).click()
    /** Num dia curto tudo cabe e não há o que rolar. */
    private fun rolaAte(s: BySelector, para: Direction) {
        repeat(8) {
            if (celular.wait(Until.hasObject(s), 2_000) == true) return
            celular.findObject(By.scrollable(true))?.scroll(para, 0.7f)
        }
    }
    private val entrar = By.text("Entrar").clazz("android.widget.Button")
    private val dia = By.textContains("pela frente")
    private val continuar = By.descStartsWith("Continuar com")

    @Test fun doComecoAoFim() {
        casa.startActivity(Intent(casa, Porta::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK))
        acha(By.textContains("Em que clínica"))
        foto("clinica")
        acha(By.clazz("android.widget.EditText")).text = "lumiar"
        toca(By.text("Continuar"))

        // A entrada é a tela de sempre.
        acha(entrar, 60_000)
        assertTrue("quem abre pela primeira vez não volta para lugar nenhum", !celular.hasObject(By.textStartsWith("Entre de novo")))
        val campos = celular.findObjects(By.clazz("android.widget.EditText"))
        campos[0].text = "marina@lumiar.exemplo"
        campos[1].text = "silvea-exemplo"
        foto("entrar")
        toca(entrar)

        // O dia nativo aparece por cima, com quem já está com ela.
        acha(dia, 60_000)
        acha(continuar)
        foto("dia")

        // Tudo de Hoje e de volta, pelo gesto de voltar do aparelho.
        val tudo = By.text("Ver tudo de hoje")
        rolaAte(tudo, Direction.DOWN)
        toca(tudo)
        acha(By.textContains("Seu dia"))
        foto("tudo-de-hoje")
        celular.pressBack()
        acha(dia)

        // Atender abre a consulta de verdade.
        rolaAte(continuar, Direction.UP)
        toca(continuar)
        // Na tela de dentro o nome do campo sai como dica, e o do botão como texto.
        val evolucao = acha(By.clazz("android.widget.EditText").hint(Pattern.compile("Evolução.*")), 60_000)
        foto("consulta")
        evolucao.click()
        evolucao.text = "Melhora da dor. Mantida a conduta."
        acha(By.textContains("Mantida a conduta"))
        foto("consulta-teclado")
        celular.pressBack()

        // Pela barra, a agenda e o papel dela. O PDF abre no aplicativo.
        if (celular.wait(Until.findObject(By.text("Agenda")), 5_000) == null) celular.pressBack()
        toca(By.text("Agenda"))
        acha(By.textStartsWith("Ver: "))
        foto("agenda")
        toca(By.textStartsWith("Ver: "))
        // Logo depois de trocar de tela, um toque pode cair antes de ela responder.
        if (celular.wait(Until.hasObject(By.text("Imprimir a agenda")), 8_000) != true) toca(By.textStartsWith("Ver: "))
        toca(By.text("Imprimir a agenda"))
        toca(By.text("Abrir, imprimir ou guardar").enabled(true), 60_000)
        // Com a máquina sem fôlego, o toque vira toque longo: o botão ganha o foco e não abre.
        if (celular.wait(Until.hasObject(By.textContains("folha")), 20_000) != true) toca(By.text("Abrir, imprimir ou guardar"))
        acha(By.textContains("folha"), 60_000)
        acha(By.text("Imprimir"))
        foto("papel")
        toca(By.text("Fechar"))
        celular.pressBack()

        // Sair vale para os dois lados: o dia some junto.
        toca(By.text("Eu"))
        acha(By.textContains("PIN"))
        foto("eu")
        rolaAte(By.text("Sair"), Direction.DOWN)
        toca(By.text("Sair"))
        acha(entrar, 60_000)
        foto("saiu")
        assertTrue(celular.wait(Until.gone(dia), 5_000))
    }
}
