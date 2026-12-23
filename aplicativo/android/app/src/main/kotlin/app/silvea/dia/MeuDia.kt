package app.silvea.dia

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.silvea.desenho.Botao
import app.silvea.desenho.Canto
import app.silvea.desenho.CantoGrande
import app.silvea.desenho.Cor
import app.silvea.desenho.Jeito
import app.silvea.desenho.Letra
import app.silvea.desenho.Rosto
import app.silvea.desenho.Texto
import app.silvea.desenho.letra
import app.silvea.desenho.liquido
import app.silvea.desenho.toque

/** O que a pessoa pode fazer a partir do dia. */
class Gestos(val atende: (Linha) -> Unit, val ficha: (Linha) -> Unit, val eu: () -> Unit, val deNovo: () -> Unit, val tudo: () -> Unit)

/**
 * O dia de quem atende, para uma mão só, no corredor. Quem está aqui abre a tela inteiro, com Atender ao alcance do
 * polegar. Quem ainda vem desce por um fio, e a gota marca o agora no meio dele.
 */
@Composable
fun MeuDia(dia: Dia?, nome: String, aviso: String?, abrindo: String?, agora: String, gestos: Gestos, modifier: Modifier = Modifier) {
    var aberta by rememberSaveable { mutableStateOf<String?>(null) }
    var verFeitos by rememberSaveable { mutableStateOf(false) }
    LazyColumn(modifier.fillMaxSize().background(Color.White), contentPadding = PaddingValues(bottom = 24.dp)) {
        item("alto") { Alto(dia, nome, gestos.eu) }
        if (aviso != null) item("aviso") { Aviso(aviso, gestos.deNovo) }
        if (dia == null) {
            if (aviso == null) items(3) { Vulto(it) }
            return@LazyColumn
        }
        dia.vazio?.let { item("vazio") { Texto(it, Letra.corpo.copy(color = Cor.tinta2), Modifier.padding(20.dp, 4.dp, 20.dp, 20.dp)) } }
        dia.agora?.let { l -> item(l.id) { Agora(l, abrindo, gestos, Modifier.animateItem()) } }
        if (dia.depois.isNotEmpty()) item("gota") { Gota(agora, Modifier.animateItem()) }
        itemsIndexed(dia.depois, { _, l -> l.id }) { i, l ->
            NoFio(l, i, i == dia.depois.lastIndex, aberta == l.id, abrindo, { aberta = if (aberta == l.id) null else l.id }, gestos, Modifier.animateItem())
        }
        item("tudo") { Botao("Ver tudo de hoje", Modifier.padding(start = 4.dp, top = 12.dp), Jeito.SOLTO, faz = gestos.tudo) }
        if (dia.feitos.isNotEmpty()) {
            item("feitos") {
                Botao(
                    (if (verFeitos) "Esconder " else "Ver ") + plural(dia.feitos.size, "já atendido", "já atendidos"),
                    Modifier.padding(start = 4.dp), Jeito.SOLTO,
                ) { verFeitos = !verFeitos }
            }
            if (verFeitos) itemsIndexed(dia.feitos, { _, l -> l.id }) { i, l ->
                NoFio(l, i, i == dia.feitos.lastIndex, aberta == l.id, abrindo, { aberta = if (aberta == l.id) null else l.id }, gestos, Modifier.animateItem())
            }
        }
    }
}

@Composable
private fun Alto(dia: Dia?, nome: String, eu: () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(20.dp, 18.dp, 12.dp, 18.dp), verticalAlignment = Alignment.Top) {
        Column(Modifier.weight(1f)) {
            Texto(dia?.data ?: "Hoje", Letra.miudo)
            Spacer(Modifier.height(2.dp))
            Texto(dia?.titulo ?: "Seu dia", Letra.titulo, Modifier.semantics { heading() })
        }
        Box(
            Modifier.size(48.dp).clip(CircleShape).toque()
                .clickable(remember { MutableInteractionSource() }, null, role = Role.Button, onClick = eu)
                .semantics { contentDescription = "Eu, $nome" },
            Alignment.Center,
        ) { Rosto(nome, 40.dp) }
    }
}

@Composable
private fun Aviso(texto: String, deNovo: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(16.dp, 0.dp, 16.dp, 14.dp).clip(Canto).background(Cor.bandeja).padding(start = 14.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Texto(texto, Letra.miudo.copy(color = Cor.tinta), Modifier.weight(1f).padding(vertical = 10.dp))
        Botao("Tentar", jeito = Jeito.SOLTO, faz = deNovo)
    }
}

/** Quem já está na clínica: nome grande, há quanto tempo, e o botão do tamanho do gesto. */
@Composable
private fun Agora(l: Linha, abrindo: String?, gestos: Gestos, modifier: Modifier) {
    Column(
        modifier.padding(horizontal = 16.dp).fillMaxWidth().clip(CantoGrande).background(Cor.suave).animateContentSize(liquido()).padding(18.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            Rosto(l.nome, 52.dp, vivo = true)
            Column(Modifier.weight(1f)) {
                Texto(l.nome, Letra.nome, linhas = 2)
                Texto(listOf(l.hora, l.oque).filter { it.isNotEmpty() }.joinToString(", "), Letra.apoio)
            }
        }
        Texto(l.estado, letra(15.sp, 600), Modifier.padding(top = 12.dp))
        l.nota?.let { Texto(it, Letra.corpo, Modifier.padding(top = 4.dp)) }
        Row(Modifier.padding(top = 16.dp), Arrangement.spacedBy(8.dp)) {
            Botao(verbo(l, abrindo), Modifier.weight(1f).nomeDoBotao(l), Jeito.FORTE, abrindo == null, 54.dp) { gestos.atende(l) }
            Botao("Ficha", alto = 54.dp) { gestos.ficha(l) }
        }
    }
}

private fun verbo(l: Linha, abrindo: String?) = when {
    abrindo == l.id -> "Abrindo"
    l.situacao == Situacao.COM_VOCE -> "Continuar"
    else -> "Atender"
}
private fun Modifier.nomeDoBotao(l: Linha) = semantics { contentDescription = "${if (l.situacao == Situacao.COM_VOCE) "Continuar com" else "Atender"} ${l.nome}" }

/** Onde passa o fio. Letra maior no aparelho empurra o fio para a hora continuar inteira. */
@Composable
private fun fio() = 78.dp * LocalDensity.current.fontScale.coerceIn(1f, 1.6f)

/** O agora: uma gota no fio, entre quem está aqui e quem ainda vem. */
@Composable
private fun Gota(agora: String, modifier: Modifier) {
    val cai = remember { Animatable(0f) }
    val fio = fio()
    LaunchedEffect(Unit) { cai.animateTo(1f, liquido(640)) }
    Row(modifier.fillMaxWidth().height(46.dp).semantics(mergeDescendants = true) { contentDescription = "Agora, $agora" }, verticalAlignment = Alignment.CenterVertically) {
        Texto(agora, letra(13.sp, 700), Modifier.width(fio - 14.dp).padding(start = 20.dp), linhas = 1)
        Box(
            Modifier.width(28.dp).height(46.dp).drawBehind {
                val x = size.width / 2
                val y = size.height / 2
                drawLine(Cor.linhaForte, Offset(x, y), Offset(x, size.height), 2.dp.toPx())
                drawCircle(Cor.cor, 6.dp.toPx() * cai.value, Offset(x, y - (1 - cai.value) * 26.dp.toPx()))
            },
        )
        Texto("Agora", letra(13.sp, 600), Modifier.padding(start = 8.dp))
    }
}

/** Uma pessoa no fio. Tocar abre a linha nela mesma, com a observação e a ficha. */
@Composable
private fun NoFio(l: Linha, i: Int, ultima: Boolean, aberta: Boolean, abrindo: String?, toca: () -> Unit, gestos: Gestos, modifier: Modifier) {
    val entra = remember { Animatable(0f) }
    LaunchedEffect(Unit) { entra.animateTo(1f, liquido(320, minOf(i, 8) * 28)) }
    val feito = l.situacao == Situacao.FEITO
    val fio = fio()
    val letraGrande = LocalDensity.current.fontScale > 1.25f
    val botao = @Composable { m: Modifier -> Botao(verbo(l, abrindo), m.nomeDoBotao(l), alto = 48.dp, ativo = abrindo == null) { gestos.atende(l) } }
    Row(
        modifier.fillMaxWidth()
            .graphicsLayer { alpha = entra.value; translationY = (1 - entra.value) * 10.dp.toPx() }
            .toque()
            .clickable(remember { MutableInteractionSource() }, null, onClickLabel = if (aberta) "Fechar" else "Ver mais", onClick = toca)
            .semantics { stateDescription = if (aberta) "Aberto" else "Fechado" }
            .drawBehind {
                val x = fio.toPx()
                val meio = 30.dp.toPx()
                drawLine(Cor.linhaForte, Offset(x, 0f), Offset(x, if (ultima) meio else size.height), 2.dp.toPx())
                drawCircle(Color.White, 6.dp.toPx(), Offset(x, meio))
                drawCircle(if (l.aqui) Cor.cor else Cor.linhaForte, (if (l.aqui) 5 else 4).dp.toPx(), Offset(x, meio))
            }
            .padding(start = 20.dp, end = 16.dp),
    ) {
        Box(Modifier.width(fio - 20.dp).height(60.dp), Alignment.CenterStart) { Texto(l.hora, letra(14.sp, if (feito) 400 else 600, if (feito) Cor.tinta2 else Cor.tinta), linhas = 1) }
        Column(Modifier.weight(1f).padding(start = 22.dp)) {
            Row(Modifier.heightIn(min = 60.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f).padding(vertical = 8.dp)) {
                    Texto(l.nome, letra(16.sp, if (feito) 500 else 600, if (feito) Cor.tinta2 else Cor.tinta), linhas = if (aberta || letraGrande) 3 else 1)
                    Texto(if (l.aqui) l.estado else l.oque, Letra.miudo, linhas = if (aberta || letraGrande) 3 else 1)
                }
                if (!feito && !letraGrande) botao(Modifier.padding(start = 8.dp))
            }
            if (!feito && letraGrande) botao(Modifier.padding(bottom = 14.dp))
            AnimatedVisibility(aberta, enter = expandVertically(liquido()) + fadeIn(liquido()), exit = shrinkVertically(liquido(140)) + fadeOut(liquido(140))) {
                Column(Modifier.padding(bottom = 14.dp)) {
                    if (!feito) Texto(if (l.aqui) l.oque else l.estado, Letra.corpo)
                    l.nota?.let { Texto(it, Letra.corpo, Modifier.padding(top = 2.dp)) }
                    Botao("Abrir a ficha", Modifier.padding(top = 10.dp)) { gestos.ficha(l) }
                }
            }
        }
    }
}

/** O lugar de quem vai aparecer, enquanto a resposta não chega. */
@Composable
private fun Vulto(i: Int) {
    Box(
        Modifier.padding(16.dp, 0.dp, 16.dp, 10.dp).fillMaxWidth().height(if (i == 0) 168.dp else 60.dp).clip(if (i == 0) CantoGrande else Canto)
            .background(Cor.nevoa).border(1.dp, Cor.linha, if (i == 0) CantoGrande else Canto),
    )
}
