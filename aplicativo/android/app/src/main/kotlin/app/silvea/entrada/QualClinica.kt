package app.silvea.entrada

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.maxLengthTrim
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.silvea.R
import app.silvea.desenho.Botao
import app.silvea.desenho.Canto
import app.silvea.desenho.Cor
import app.silvea.desenho.Jeito
import app.silvea.desenho.Letra
import app.silvea.desenho.Texto
import app.silvea.desenho.letra

/** A primeira vez: em que clínica a pessoa trabalha. Depois daqui a tela de entrar é a de sempre. */
@Composable
fun QualClinica(dominio: String, procurando: Boolean, erro: String?, procura: (String) -> Unit) {
    val campo = rememberTextFieldState()
    val nome = campo.text.toString()
    val foco = remember { FocusRequester() }
    LaunchedEffect(Unit) { foco.requestFocus() }
    val vai = { if (nome.isNotBlank() && !procurando) procura(nome) }
    Column(Modifier.fillMaxSize().background(Color.White).verticalScroll(rememberScrollState()).padding(24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Column(Modifier.widthIn(max = 420.dp).fillMaxWidth()) {
            Spacer(Modifier.height(48.dp))
            Image(painterResource(R.drawable.gota), null, Modifier.size(56.dp))
            Spacer(Modifier.height(24.dp))
            Texto("Em que clínica você atende?", Letra.titulo, Modifier.semantics { heading() })
            Texto("É o começo do endereço que você usa no computador.", Letra.corpo.copy(color = Cor.tinta2), Modifier.padding(top = 6.dp))
            Spacer(Modifier.height(24.dp))
            BasicTextField(
                campo,
                Modifier.fillMaxWidth().focusRequester(foco).testTag("clinica").semantics { contentDescription = "Endereço da clínica" },
                inputTransformation = InputTransformation.maxLengthTrim(120), textStyle = letra(19.sp, 600), lineLimits = TextFieldLineLimits.SingleLine, cursorBrush = SolidColor(Cor.corFunda),
                keyboardOptions = KeyboardOptions(KeyboardCapitalization.None, autoCorrectEnabled = false, KeyboardType.Uri, ImeAction.Go),
                onKeyboardAction = { vai() },
                decorator = { dentro ->
                    Row(
                        Modifier.heightIn(min = 58.dp).background(Cor.nevoa, Canto).border(1.dp, if (erro != null) Cor.atencao else Cor.linhaForte, Canto).padding(horizontal = 16.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Box(Modifier.weight(1f, false).width(IntrinsicSize.Min)) { dentro() }
                        // Some quando a pessoa cola o endereço inteiro.
                        if ('.' !in nome) Texto(".$dominio", letra(19.sp, cor = Cor.tinta3), linhas = 1)
                    }
                },
            )
            AnimatedVisibility(erro != null) {
                Texto(erro.orEmpty(), letra(14.sp, 500, Cor.atencao), Modifier.padding(top = 10.dp).semantics { liveRegion = LiveRegionMode.Polite })
            }
            Spacer(Modifier.height(16.dp))
            Botao(if (procurando) "Procurando" else "Continuar", Modifier.fillMaxWidth(), Jeito.FORTE, nome.isNotBlank() && !procurando, 54.dp) { vai() }
        }
    }
}
