package app.silvea

import android.Manifest.permission.CAMERA
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color.TRANSPARENT
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.view.WindowManager
import android.webkit.WebChromeClient
import android.widget.Toast
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import app.silvea.dentro.Janela
import app.silvea.dentro.Mundo
import app.silvea.desenho.Barra
import app.silvea.desenho.Botao
import app.silvea.desenho.Jeito
import app.silvea.desenho.Letra
import app.silvea.desenho.Texto
import app.silvea.desenho.liquido
import app.silvea.dia.Gestos
import app.silvea.dia.MeuDia
import app.silvea.entrada.QualClinica
import app.silvea.nucleo.Endereco
import app.silvea.papel.Destinos
import app.silvea.papel.VerPapel
import app.silvea.papel.imprime
import app.silvea.trava.QuerDigital
import app.silvea.trava.Trancada
import app.silvea.trava.pedeDigital
import app.silvea.trava.temTrava
import java.io.File
import java.time.ZoneId
import java.time.format.DateTimeFormatter

class Porta : FragmentActivity(), Mundo {
    private val casa: Casa by viewModels()

    private var deixou: ((Set<String>) -> Unit)? = null
    private val pede = registerForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { r ->
        deixou?.also { deixou = null }?.invoke(r.filterValues { it }.keys)
    }
    private var veio: ((Array<Uri>?) -> Unit)? = null
    private var foto: Uri? = null
    private val escolhe = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val escolhidos = WebChromeClient.FileChooserParams.parseResult(r.resultCode, r.data)
        // A câmera devolve sem endereço: a foto está onde pedimos.
        val tirada = foto?.takeIf { r.resultCode == RESULT_OK && escolhidos.isNullOrEmpty() }?.let { arrayOf(it) }
        veio?.also { veio = null }?.invoke(tirada ?: escolhidos)
        foto = null
    }
    private val guarda = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val para = r.data?.data
        val p = casa.papel
        if (r.resultCode == RESULT_OK && para != null && p != null) {
            val foi = runCatching { contentResolver.openOutputStream(para)!!.use { s -> p.arquivo.inputStream().use { it.copyTo(s) } } }.isSuccess
            Toast.makeText(this, if (foi) "Guardado" else "Não deu para guardar. Tente em outra pasta.", Toast.LENGTH_SHORT).show()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        installSplashScreen().setKeepOnScreenCondition { !casa.sabe && !casa.trancada }
        enableEdgeToEdge(SystemBarStyle.light(TRANSPARENT, TRANSPARENT), SystemBarStyle.light(TRANSPARENT, TRANSPARENT))
        super.onCreate(savedInstanceState)
        // Na lista de aplicativos abertos, a Silvea aparece sem mostrar paciente nenhum.
        if (Build.VERSION.SDK_INT >= 33) setRecentsScreenshotEnabled(false)
        else window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        setContent { Tudo() }
    }
    override fun onStart() {
        super.onStart()
        casa.voltou()
    }
    override fun onStop() {
        casa.foi()
        super.onStop()
    }

    @Composable
    private fun Tudo() {
        Box(Modifier.fillMaxSize().background(Color.White).safeDrawingPadding()) {
            val e = casa.endereco
            when {
                e == null -> QualClinica(BuildConfig.DOMINIO, casa.procurando, casa.erroDaClinica, casa::procura)
                else -> Dentro(e)
            }
        }
    }

    @Composable
    private fun BoxScope.Dentro(e: Endereco) {
        val eu = this@Porta
        var vez by remember { mutableIntStateOf(0) }
        var falhou by remember { mutableStateOf(false) }
        // Quando o Android mata a tela por falta de memória, outra nasce no lugar.
        val janela = remember(e, vez) {
            Janela(eu, casa, e, eu).also { casa.tela = it; it.falhou = { x -> falhou = x }; it.morreu = { vez++ } }
        }
        DisposableEffect(janela) { onDispose { if (casa.tela === janela) casa.tela = null; janela.solta() } }
        // Em tela larga o menu fica ao lado e a tela de sempre já mostra o dia inteiro.
        val estreita = LocalWindowInfo.current.containerDpSize.width < 900.dp
        val noDia = casa.noDia && estreita
        BackHandler(!casa.trancada && casa.papel == null && !noDia && casa.temVoltar) { if (casa.tudoDeHoje && !casa.janelaAberta) casa.vejaTudo(false) else janela.volta() }
        BackHandler(casa.papel != null) { casa.fechaPapel() }

        // Trancada ou coberta, a tela de baixo não recebe toque nem leitor de tela.
        val coberta = casa.trancada || casa.papel != null || falhou
        key(janela) {
            AndroidView({ janela }, Modifier.fillMaxSize()) { it.visibility = if (coberta || noDia) android.view.View.INVISIBLE else android.view.View.VISIBLE }
        }
        AnimatedVisibility(noDia && !casa.trancada, enter = fadeIn(liquido(180)), exit = fadeOut(liquido(140))) { ODia() }
        if (falhou && !noDia) SemTela { falhou = false; janela.reload() }
        casa.papel?.let { p ->
            VerPapel(p, Destinos(
                imprime = { imprime(eu, p) },
                envia = { startActivity(casa.papeis.envia(p)) },
                guarda = { guarda.launch(Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType(p.tipo).putExtra(Intent.EXTRA_TITLE, p.nome)) },
                abre = {
                    runCatching { startActivity(casa.papeis.abre(p)) }
                        .onFailure { Toast.makeText(eu, "Nenhum aplicativo aqui abre este arquivo. Envie ou guarde.", Toast.LENGTH_LONG).show() }
                },
                fecha = casa::fechaPapel,
            ))
        }
        if (casa.eu != null && casa.digital == null && !coberta) {
            if (remember(casa.pediuTrava) { temTrava(eu) }) QuerDigital(Modifier.align(Alignment.BottomCenter).padding(bottom = 56.dp)) { sim ->
                if (sim) pedeDigital(eu) { casa.escolheDigital(true) } else casa.escolheDigital(false)
            } else if (casa.pediuTrava) LaunchedEffect(Unit) {
                Toast.makeText(eu, "Este celular está sem senha de tela. Ponha uma nas configurações dele.", Toast.LENGTH_LONG).show()
                casa.semTrava()
            }
        }
        // Quem tirou a senha do celular já provou que é o dono dele: não fica preso do lado de fora.
        if (casa.trancada) Trancada { if (temTrava(eu)) pedeDigital(eu, casa::abriu) else casa.semTrava() }
    }

    @Composable
    private fun ODia() {
        val vida = LocalLifecycleOwner.current
        LaunchedEffect(vida) { vida.repeatOnLifecycle(Lifecycle.State.RESUMED) { casa.acompanha() } }
        Column(
            Modifier.fillMaxSize().background(Color.White).pointerInput(Unit) {
                awaitPointerEventScope { while (true) { awaitPointerEvent(PointerEventPass.Initial); casa.tela?.mexeu() } }
            },
        ) {
            val eu = casa.eu
            val relogio = eu?.let { HORA.format(casa.agora.atZone(ZoneId.of(it.clinica.fuso))) }.orEmpty()
            MeuDia(
                casa.dia, eu?.usuario?.nome.orEmpty(), casa.aviso, casa.abrindo, relogio,
                Gestos(casa::atende, { casa.tela?.vai("/pacientes/${it.paciente}") }, { casa.tela?.abre("perfil") }, casa::leDeNovo, { casa.vejaTudo(true) }),
                Modifier.weight(1f),
            )
            Barra(casa.menu, { casa.tela?.vai(it) }, { casa.tela?.abre(it) })
        }
    }

    @Composable
    private fun SemTela(deNovo: () -> Unit) {
        Column(Modifier.fillMaxSize().background(Color.White).padding(32.dp), Arrangement.Center, Alignment.CenterHorizontally) {
            Texto("Sem internet", Letra.nome)
            Texto("A Silvea abre assim que ela voltar.", Letra.apoio, Modifier.padding(top = 6.dp, bottom = 20.dp))
            Botao("Tentar de novo", jeito = Jeito.FORTE, faz = deNovo)
        }
    }

    override fun permissao(quais: Array<String>, deixou: (Set<String>) -> Unit) {
        val tem = quais.filter { ContextCompat.checkSelfPermission(this, it) == PackageManager.PERMISSION_GRANTED }.toSet()
        if (tem.size == quais.size) return deixou(tem)
        this.deixou = { deixou(tem + it) }
        pede.launch(quais.filter { it !in tem }.toTypedArray())
    }

    override fun escolheArquivo(p: WebChromeClient.FileChooserParams, veio: (Array<Uri>?) -> Unit) {
        this.veio?.invoke(null)
        this.veio = veio
        // O pedido do navegador só leva o primeiro tipo: quem aceita PDF e foto precisa dos dois.
        val tipos = p.acceptTypes.flatMap { it.split(',') }.map { it.trim() }.filter { '/' in it }.toTypedArray()
        val abre = Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).setType(tipos.singleOrNull() ?: "*/*")
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, p.mode == WebChromeClient.FileChooserParams.MODE_OPEN_MULTIPLE)
        if (tipos.size > 1) abre.putExtra(Intent.EXTRA_MIME_TYPES, tipos)
        if (tipos.none { it.startsWith("image/") }) return mostra(abre, null)
        permissao(arrayOf(CAMERA)) { mostra(abre, if (CAMERA in it) camera() else null) }
    }
    private fun camera(): Intent {
        val f = File(File(cacheDir, "papeis/fotos").apply { mkdirs() }, "foto-${System.currentTimeMillis()}.jpg")
        foto = FileProvider.getUriForFile(this, BuildConfig.APPLICATION_ID + ".papeis", f)
        return Intent(MediaStore.ACTION_IMAGE_CAPTURE).putExtra(MediaStore.EXTRA_OUTPUT, foto).addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
    }
    private fun mostra(abre: Intent, camera: Intent?) {
        val i = Intent.createChooser(abre, null)
        if (camera != null) i.putExtra(Intent.EXTRA_INITIAL_INTENTS, arrayOf(camera))
        runCatching { escolhe.launch(i) }.onFailure { veio?.invoke(null); veio = null }
    }
    override fun abreFora(i: Intent) = startActivity(i)

    private companion object { val HORA: DateTimeFormatter = DateTimeFormatter.ofPattern("HH:mm") }
}
