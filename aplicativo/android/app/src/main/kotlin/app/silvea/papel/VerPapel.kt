package app.silvea.papel

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.silvea.desenho.Botao
import app.silvea.desenho.Cor
import app.silvea.desenho.Jeito
import app.silvea.desenho.Letra
import app.silvea.desenho.Texto
import app.silvea.dia.plural

class Destinos(val imprime: () -> Unit, val envia: () -> Unit, val guarda: () -> Unit, val abre: () -> Unit, val fecha: () -> Unit)

/** O papel como sai na impressora, e para onde ele vai. Dois toques aproximam. */
@Composable
fun VerPapel(p: Papel, d: Destinos) {
    val folhas = remember(p) { if (p.pdf) runCatching { Folhas(p.arquivo) }.getOrNull() else null }
    DisposableEffect(folhas) { onDispose { folhas?.close() } }
    Column(Modifier.fillMaxSize().background(Cor.bandeja)) {
        Row(Modifier.fillMaxWidth().background(Color.White).padding(start = 20.dp, end = 8.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Texto(p.nome, Letra.forte, Modifier.semantics { heading() }, linhas = 1)
                Texto(if (folhas != null) plural(folhas.quantas, "folha", "folhas") else tamanho(p.peso), Letra.miudo)
            }
            Botao("Fechar", jeito = Jeito.SOLTO, faz = d.fecha)
        }
        if (folhas != null) Paginas(folhas, Modifier.weight(1f))
        else Column(Modifier.weight(1f).fillMaxWidth().padding(32.dp), Arrangement.Center, Alignment.CenterHorizontally) {
            Texto("O arquivo está pronto.", Letra.nome)
            Texto("Escolha para onde ele vai.", Letra.corpo.copy(color = Cor.tinta2), Modifier.padding(top = 6.dp))
        }
        Row(Modifier.fillMaxWidth().background(Color.White).padding(12.dp), Arrangement.spacedBy(8.dp)) {
            if (p.pdf) Botao("Imprimir", Modifier.weight(1.2f), Jeito.FORTE, faz = d.imprime) else Botao("Abrir", Modifier.weight(1.2f), Jeito.FORTE, faz = d.abre)
            Botao("Enviar", Modifier.weight(1f), faz = d.envia)
            Botao("Guardar", Modifier.weight(1f), faz = d.guarda)
        }
    }
}

private fun tamanho(n: Long) = if (n < 1024 * 1024) "${maxOf(1, n / 1024)} KB" else "%.1f MB".format(java.util.Locale.forLanguageTag("pt-BR"), n / 1024.0 / 1024)

@Composable
private fun Paginas(f: Folhas, modifier: Modifier) {
    var perto by remember { mutableStateOf(false) }
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val largura = (maxWidth - 24.dp).coerceAtMost(760.dp) * if (perto) 2f else 1f
        val px = with(LocalDensity.current) { largura.roundToPx() }.coerceIn(1, 2800)
        Box(
            Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures(onDoubleTap = { perto = !perto }) }
                .then(if (perto) Modifier.horizontalScroll(rememberScrollState()) else Modifier),
            Alignment.TopCenter,
        ) {
            LazyColumn(Modifier.width(largura + 24.dp).fillMaxHeight(), contentPadding = PaddingValues(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                items(f.quantas) { i ->
                    val b by produceState<Bitmap?>(null, i, px) { value = f.desenha(i, px) }
                    val folha = Modifier.fillMaxWidth().border(1.dp, Cor.linhaForte)
                    b?.let { Image(it.asImageBitmap(), "Folha ${i + 1} de ${f.quantas}", folha.aspectRatio(it.width / it.height.toFloat())) }
                        ?: Box(folha.aspectRatio(0.707f).background(Color.White))
                }
            }
        }
    }
}
