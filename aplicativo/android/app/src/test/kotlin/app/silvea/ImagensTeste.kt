package app.silvea

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.onNodeWithTag
import app.silvea.desenho.Barra
import app.silvea.dentro.Aba
import app.silvea.dentro.Menu
import app.silvea.dia.Dia
import app.silvea.dia.Gestos
import app.silvea.dia.MeuDia
import app.silvea.dia.monta
import app.silvea.entrada.QualClinica
import app.silvea.papel.Destinos
import app.silvea.papel.Papel
import app.silvea.papel.VerPapel
import app.silvea.trava.QuerDigital
import app.silvea.trava.Trancada
import com.github.takahirom.roborazzi.captureRoboImage
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Desenha cada tela nativa e confere o que se toca. As imagens saem em `app/build/imagens`. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w390dp-h844dp-420dpi")
class ImagensTeste {
    @get:Rule val tela = createComposeRule()
    private val dia = monta(Exemplo.agenda, Exemplo.eu, Exemplo.agora)
    private val foi = mutableListOf<String>()
    private val menu = Menu(listOf(Aba("hoje", "Hoje"), Aba("agenda", "Agenda", 1), Aba("pacientes", "Pacientes")), true, true)

    @Composable
    private fun ODia(d: Dia?, aviso: String? = null) = Column {
        MeuDia(d, "Dra. Marina Falcão", aviso, null, "10:20", Gestos({ foi += "atende ${it.id}" }, { foi += "ficha ${it.paciente}" }, { foi += "eu" }, { foi += "de novo" }, { foi += "tudo" }), Modifier.weight(1f))
        Barra(menu, { foi += it }, { foi += it })
    }
    private fun guarda(nome: String) = tela.onRoot().captureRoboImage("build/imagens/$nome.png")

    @Test fun dia() {
        tela.setContent { ODia(dia) }
        guarda("dia")
        tela.onNodeWithContentDescription("Continuar com Nair Coelho").performClick()
        tela.onNodeWithContentDescription("Atender Rosa Amaral").performClick()
        tela.onNodeWithText("Agenda").performClick()
        tela.onNodeWithText("Buscar").performClick()
        tela.onNodeWithText("Tereza Nunes").performClick()
        tela.onNodeWithText("Avisou que atrasa 10 min").assertExists()
        guarda("dia-aberto")
        tela.onNodeWithText("Abrir a ficha").performClick()
        assertEquals(listOf("atende 3", "atende 4", "/agenda", "busca", "ficha pac-6"), foi)
    }

    @Test fun vazio() {
        tela.setContent { ODia(monta(Exemplo.agenda.copy(compromissos = emptyList()), Exemplo.eu, Exemplo.agora)) }
        guarda("dia-livre")
    }

    @Test fun semInternet() {
        tela.setContent { ODia(dia, "Sem internet. O que está na tela é de antes.") }
        guarda("dia-sem-internet")
        tela.onNodeWithText("Tentar").performClick()
        assertEquals(listOf("de novo"), foi)
    }

    @Test @Config(qualifiers = "w320dp-h640dp-320dpi") fun letraGrandeNoCelularPequeno() {
        RuntimeEnvironment.setFontScale(1.5f)
        tela.setContent { ODia(dia) }
        guarda("dia-320-letra-grande")
    }

    @Test fun clinica() {
        tela.setContent { QualClinica("silvea.exemplo", false, null) { foi += it } }
        guarda("clinica")
        tela.onNodeWithTag("clinica").performTextInput("lumiar")
        guarda("clinica-escrita")
        tela.onNodeWithText("Continuar").performClick()
        assertEquals(listOf("lumiar"), foi)
    }

    @Test fun clinicaErrada() {
        tela.setContent { QualClinica("silvea.exemplo", false, "Não achei essa clínica. Confira o nome com quem cuida do sistema.") {} }
        guarda("clinica-errada")
    }

    @Test fun trancada() {
        tela.setContent { Trancada { foi += "pede" } }
        guarda("trancada")
        tela.onNodeWithText("Abrir a Silvea").performClick()
        assertEquals(listOf("pede", "pede"), foi)
    }

    @Test fun querDigital() {
        tela.setContent { QuerDigital(Modifier) { foi += "$it" } }
        guarda("quer-digital")
        tela.onNodeWithText("Usar").performClick()
        assertEquals(listOf("true"), foi)
    }

    @Test fun arquivo() {
        val f = File.createTempFile("agenda", ".csv").apply { writeText("a;b\n".repeat(2000)) }
        val g = f.resolveSibling("Agenda de dezembro.csv").also { f.renameTo(it) }
        tela.setContent { VerPapel(Papel(g, "text/csv"), Destinos({}, { foi += "envia" }, { foi += "guarda" }, { foi += "abre" }, { foi += "fecha" })) }
        guarda("arquivo")
        for (b in listOf("Abrir", "Enviar", "Guardar", "Fechar")) tela.onNodeWithText(b).performClick()
        assertEquals(listOf("abre", "envia", "guarda", "fecha"), foi)
    }
}
