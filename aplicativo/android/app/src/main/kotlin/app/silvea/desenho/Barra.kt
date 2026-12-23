package app.silvea.desenho

import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.silvea.dentro.Menu

/** A mesma barra de baixo da tela, com os itens que a tela mandou: cada profissão tem o seu menu. */
@Composable
fun Barra(menu: Menu, vai: (String) -> Unit, abre: (String) -> Unit) {
    // Seis palavras lado a lado: aqui a letra cresce até onde todas cabem.
    val d = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(d.density, d.fontScale.coerceAtMost(1.1f))) { Itens(menu, vai, abre) }
}

@Composable
private fun Itens(menu: Menu, vai: (String) -> Unit, abre: (String) -> Unit) {
    Row(
        Modifier.fillMaxWidth().background(Color.White)
            .drawBehind { drawLine(Cor.linha, Offset.Zero, Offset(size.width, 0f), 1.dp.toPx()) }
            .padding(horizontal = 4.dp),
    ) {
        menu.abas.forEach { a -> Item(a.nome, a.raiz == "hoje", a.n, Modifier.weight(a.nome.length + 3f)) { if (a.raiz != "hoje") vai("/${a.raiz}") } }
        if (menu.mais) Item("Mais", false, 0, Modifier.weight(7f)) { abre("mais") }
        Item(if (menu.busca) "Buscar" else "Criar", false, 0, Modifier.weight(9f)) { abre(if (menu.busca) "busca" else "criar") }
        Item("Eu", false, 0, Modifier.weight(6f)) { abre("perfil") }
    }
}

@Composable
private fun Item(nome: String, aqui: Boolean, n: Int, modifier: Modifier, faz: () -> Unit) {
    Box(
        modifier.height(56.dp).toque()
            .selectable(aqui, remember { MutableInteractionSource() }, null, role = Role.Tab, onClick = faz),
        Alignment.Center,
    ) {
        if (aqui) Box(Modifier.align(Alignment.TopCenter).width(44.dp).height(3.dp).background(Cor.cor, RoundedCornerShape(2.dp)))
        Texto(nome, letra(12.5.sp, if (aqui) 650 else 550, if (aqui) Cor.tinta else Cor.tinta3), linhas = 1)
        if (n > 0) Box(
            Modifier.align(Alignment.TopEnd).offset((-4).dp, 6.dp).background(Cor.bandeja, RoundedCornerShape(8.dp)).padding(horizontal = 5.dp),
        ) { Texto("$n", letra(11.sp, 650)) }
    }
}
