package app.silvea.desenho

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontVariation
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import app.silvea.R

/** As mesmas cores de `web/src/app.css`. O teste `TemaTeste` acusa se uma mudar sem a outra. */
object Cor {
    val tinta = Color(0xFF17181A)
    val tinta2 = Color(0xFF54565A)
    val tinta3 = Color(0xFF6C6E72)
    val nevoa = Color(0xFFF8F8F7)
    val bandeja = Color(0xFFF5F5F4)
    val linha = Color(0xFFECECEA)
    val linhaForte = Color(0xFFDCDCD9)
    val cor = Color(0xFFF9B52B)
    val corFunda = Color(0xFFF2A60F)
    val sobreCor = Color(0xFF1D1608)
    val suave = Color(0xFFFFF7E4)
    val atencao = Color(0xFFA5430B)
}

val Curva = CubicBezierEasing(0.22f, 1f, 0.36f, 1f)
fun <T> liquido(ms: Int = 280, espera: Int = 0) = tween<T>(ms, espera, Curva)

private fun peso(p: Int) = Font(R.font.inter, FontWeight(p), variationSettings = FontVariation.Settings(FontVariation.weight(p)))
val Inter = FontFamily(peso(400), peso(500), peso(600), peso(700))

fun letra(t: TextUnit, p: Int = 400, cor: Color = Cor.tinta) = TextStyle(
    fontFamily = Inter,
    fontWeight = FontWeight(p),
    fontSize = t,
    color = cor,
    lineHeight = t * if (t.value >= 20) 1.18f else 1.4f,
    letterSpacing = if (t.value >= 20) (-0.028).em else (-0.006).em,
    fontFeatureSettings = "tnum",
)

object Letra {
    val titulo = letra(27.sp, 700)
    val nome = letra(22.sp, 700)
    val forte = letra(16.sp, 600)
    val corpo = letra(15.sp)
    val apoio = letra(14.sp, cor = Cor.tinta2)
    val miudo = letra(13.sp, cor = Cor.tinta2)
}
