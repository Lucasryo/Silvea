package app.silvea.desenho

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.hypot
import kotlinx.coroutines.launch

val Canto = RoundedCornerShape(9.dp)
val CantoGrande = RoundedCornerShape(14.dp)

@Composable
fun Texto(t: String, estilo: TextStyle, modifier: Modifier = Modifier, linhas: Int = Int.MAX_VALUE) =
    BasicText(t, modifier, estilo, overflow = TextOverflow.Ellipsis, maxLines = linhas)

/** A gota cai onde o dedo tocou e se abre dentro da peça. É o toque de toda a Silvea. */
fun Modifier.toque(cor: Color = Cor.cor.copy(alpha = 0.28f)): Modifier = composed {
    val raio = remember { Animatable(0f) }
    val some = remember { Animatable(0f) }
    var ponto by remember { mutableStateOf(Offset.Zero) }
    val escopo = rememberCoroutineScope()
    pointerInput(Unit) {
        awaitEachGesture {
            ponto = awaitFirstDown(requireUnconsumed = false).position
            escopo.launch {
                some.snapTo(1f)
                raio.snapTo(0f)
                launch { raio.animateTo(1f, liquido(420)) }
                some.animateTo(0f, liquido(520, 120))
            }
        }
    }.drawWithContent {
        if (some.value > 0f) drawCircle(cor.copy(alpha = cor.alpha * some.value), raio.value * hypot(size.width, size.height), ponto)
        drawContent()
    }
}

enum class Jeito { FORTE, COMUM, SOLTO }

@Composable
fun Botao(texto: String, modifier: Modifier = Modifier, jeito: Jeito = Jeito.COMUM, ativo: Boolean = true, alto: Dp = 48.dp, faz: () -> Unit) {
    val fundo = when {
        jeito != Jeito.FORTE -> Color.White
        ativo -> Cor.cor
        else -> Cor.linha
    }
    Box(
        modifier
            .defaultMinSize(minWidth = 48.dp, minHeight = alto)
            .clip(Canto)
            .background(if (jeito == Jeito.SOLTO) Color.Transparent else fundo)
            .then(if (jeito == Jeito.COMUM) Modifier.border(1.dp, Cor.linhaForte, Canto) else Modifier)
            .toque(if (jeito == Jeito.FORTE) Cor.corFunda else Cor.cor.copy(alpha = 0.28f))
            .clickable(remember { MutableInteractionSource() }, null, enabled = ativo, role = Role.Button, onClick = faz)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        Alignment.Center,
    ) {
        Texto(texto, letra(15.sp, 600, if (!ativo) Cor.tinta3 else if (jeito == Jeito.FORTE) Cor.sobreCor else Cor.tinta), linhas = 1)
    }
}

fun iniciais(nome: String): String {
    val p = nome.split(' ').filter { it.isNotBlank() && !it.endsWith('.') }
    return listOfNotNull(p.firstOrNull(), p.drop(1).lastOrNull()).joinToString("") { it.take(1).uppercase() }
}

@Composable
fun Rosto(nome: String, t: Dp = 40.dp, vivo: Boolean = false) {
    // As iniciais repetem o nome que está ao lado: o leitor de tela não precisa delas.
    Box(Modifier.size(t).clearAndSetSemantics {}) {
        Box(Modifier.size(t).clip(CircleShape).background(Cor.bandeja), Alignment.Center) {
            Texto(iniciais(nome), letra((t.value * 0.36f).sp, 600, Cor.tinta2), linhas = 1)
        }
        if (vivo) Box(Modifier.align(Alignment.BottomEnd).size(12.dp).background(Color.White, CircleShape).padding(2.dp).background(Cor.cor, CircleShape))
    }
}
