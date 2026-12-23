package app.silvea.trava

import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_WEAK
import androidx.biometric.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import androidx.biometric.BiometricPrompt
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import app.silvea.R
import app.silvea.desenho.Botao
import app.silvea.desenho.CantoGrande
import app.silvea.desenho.Cor
import app.silvea.desenho.Jeito
import app.silvea.desenho.Letra
import app.silvea.desenho.Texto

/** O dedo, o rosto ou a senha do próprio celular. Quem confere é o Android; a Silvea só fica sabendo que passou. */
private const val VALE = BIOMETRIC_WEAK or DEVICE_CREDENTIAL

fun temTrava(a: FragmentActivity) = BiometricManager.from(a).canAuthenticate(VALE) == BiometricManager.BIOMETRIC_SUCCESS

fun pedeDigital(a: FragmentActivity, passou: () -> Unit) {
    val p = BiometricPrompt(a, ContextCompat.getMainExecutor(a), object : BiometricPrompt.AuthenticationCallback() {
        override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = passou()
    })
    p.authenticate(BiometricPrompt.PromptInfo.Builder().setTitle("Abrir a Silvea").setAllowedAuthenticators(VALE).setConfirmationRequired(false).build())
}

/** Cobre tudo. Nada da clínica fica desenhado embaixo. */
@Composable
fun Trancada(pede: () -> Unit) {
    LaunchedEffect(Unit) { pede() }
    Column(Modifier.fillMaxSize().background(Color.White), Arrangement.Center, Alignment.CenterHorizontally) {
        Image(painterResource(R.drawable.gota), "Silvea", Modifier.size(64.dp))
        Botao("Abrir a Silvea", Modifier.padding(top = 28.dp), Jeito.FORTE) { pede() }
    }
}

/** Uma vez, depois da primeira entrada. A escolha muda em Eu. */
@Composable
fun QuerDigital(modifier: Modifier, escolhe: (Boolean) -> Unit) {
    Column(modifier.padding(12.dp).fillMaxWidth().clip(CantoGrande).background(Cor.tinta).padding(18.dp)) {
        Texto("Abrir com a digital ou o rosto?", Letra.forte.copy(color = Color.White))
        Texto("Se o celular ficar aberto na mesa, ninguém vê seus pacientes.", Letra.apoio.copy(color = Cor.linhaForte), Modifier.padding(top = 4.dp))
        Row(Modifier.padding(top = 14.dp), Arrangement.spacedBy(8.dp)) {
            Botao("Usar", Modifier.weight(1f), Jeito.FORTE) { escolhe(true) }
            Botao("Agora não", Modifier.weight(1f)) { escolhe(false) }
        }
    }
}
