package app.silvea

import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import java.io.File
import java.util.regex.Pattern
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * O caminho inteiro num celular simulado, contra o servidor de exemplo de verdade: achar a clínica, entrar, ver o dia,
 * atender, imprimir e sair. Roda no GitHub. As imagens de cada passo saem com o resultado.
 */
@RunWith(AndroidJUnit4::class)
class CaminhoTeste {
    @get:Rule val app = createAndroidComposeRule<Porta>()
    private val celular = UiDevice.getInstance(InstrumentationRegistry.getInstrumentation())
    private val fotos = File(InstrumentationRegistry.getInstrumentation().targetContext.getExternalFilesDir(null), "passos").apply { mkdirs() }
    private var n = 0

    private fun foto(nome: String) {
        celular.waitForIdle(1500)
        celular.takeScreenshot(File(fotos, "%02d-$nome.png".format(++n)))
    }
    /** O que está na tela da Silvea, por dentro do aplicativo. */
    private fun acha(s: BySelector, espera: Long = 30_000): UiObject2 {
        val o = celular.wait(Until.findObject(s), espera)
        if (o == null) foto("nao-achei")
        assertNotNull("não achei $s", o)
        return o
    }
    private fun espera(texto: String, tempo: Long = 30_000) =
        app.waitUntil(tempo) { app.onAllNodesWithText(texto, substring = true).fetchSemanticsNodes().isNotEmpty() }

    @Test fun doComecoAoFim() {
        espera("Em que clínica")
        foto("clinica")
        app.onNodeWithTag("clinica").performTextInput("lumiar")
        app.onNodeWithText("Continuar").performClick()

        // A entrada é a tela de sempre.
        acha(By.text("Entrar").clazz("android.widget.Button"), 60_000)
        val campos = celular.findObjects(By.clazz("android.widget.EditText"))
        campos[0].text = "marina@lumiar.exemplo"
        campos[1].text = "silvea-exemplo"
        foto("entrar")
        acha(By.text("Entrar").clazz("android.widget.Button")).click()

        // O dia nativo aparece por cima, com quem já está com ela.
        espera("pela frente", 60_000)
        app.onNode(hasContentDescription("Continuar com", substring = true)).assertExists()
        foto("dia")

        // Tudo de Hoje e de volta, pelo gesto de voltar do aparelho.
        app.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("Ver tudo de hoje"))
        app.onNodeWithText("Ver tudo de hoje").performClick()
        acha(By.textContains("Seu dia"))
        foto("tudo-de-hoje")
        celular.pressBack()
        espera("pela frente")

        // Atender abre a consulta de verdade.
        app.onNode(hasContentDescription("Continuar com", substring = true)).performClick()
        val evolucao = acha(By.clazz("android.widget.EditText").desc(Pattern.compile("Evolução.*")))
        foto("consulta")
        evolucao.click()
        foto("consulta-teclado")
        celular.pressBack()

        // Pela barra, a agenda e o papel dela. O PDF abre no aplicativo.
        if (celular.wait(Until.findObject(By.text("Agenda")), 5_000) == null) celular.pressBack()
        acha(By.text("Agenda")).click()
        acha(By.desc(Pattern.compile("Ver: .*"))).click()
        acha(By.text("Imprimir a agenda")).click()
        acha(By.text("Abrir, imprimir ou guardar").enabled(true), 60_000).click()
        espera("folha", 60_000)
        app.onNodeWithText("Imprimir").assertExists()
        foto("papel")
        app.onNodeWithText("Fechar").performClick()
        celular.pressBack()

        // Sair vale para os dois lados: o dia some junto.
        acha(By.text("Eu")).click()
        foto("eu")
        acha(By.text("Sair")).click()
        acha(By.text("Entrar").clazz("android.widget.Button"), 60_000)
        foto("saiu")
        assertNull(celular.findObject(By.textContains("pela frente")))
    }
}
