package app.silvea

import android.app.Application
import android.os.SystemClock
import android.webkit.CookieManager
import android.webkit.WebSettings
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import app.silvea.dentro.DaTela
import app.silvea.dentro.Menu
import app.silvea.dia.Dia
import app.silvea.dia.Linha
import app.silvea.dia.hoje
import app.silvea.dia.monta
import app.silvea.nucleo.Agenda
import app.silvea.nucleo.Cookies
import app.silvea.nucleo.Endereco
import app.silvea.nucleo.Eu
import app.silvea.nucleo.Falha
import app.silvea.nucleo.Guarda
import app.silvea.nucleo.Servidor
import app.silvea.nucleo.uuid7
import app.silvea.papel.Papel
import app.silvea.papel.Papeis
import java.time.Duration
import java.time.Instant
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Os cookies são os da própria tela: entrar nela abre o dia, e sair dela fecha tudo. */
private object DoAparelho : Cookies {
    override fun le(url: String): String? = CookieManager.getInstance().getCookie(url)
    override fun guarda(url: String, valor: String) = CookieManager.getInstance().setCookie(url, valor)
}

/** Tudo que o aplicativo sabe agora. Mora só na memória. */
class Casa(app: Application) : AndroidViewModel(app) {
    private val guarda = Guarda(app)
    val agente: String = WebSettings.getDefaultUserAgent(app) + " SilveaAndroid/" + BuildConfig.VERSION_NAME
    val papeis = Papeis(app)

    var endereco by mutableStateOf(guarda.clinica?.let(::endereco)); private set
    private var servidor = endereco?.let(::servidor)

    var procurando by mutableStateOf(false); private set
    var erroDaClinica by mutableStateOf<String?>(null); private set

    /** Falso até o servidor dizer quem é, ou que ninguém entrou. Segura a abertura, para a tela não piscar. */
    var sabe by mutableStateOf(endereco == null); private set
    var eu by mutableStateOf<Eu?>(null); private set
    private var agenda by mutableStateOf<Agenda?>(null)
    private var tutores by mutableStateOf(emptyMap<String, String>())
    var aviso by mutableStateOf<String?>(null); private set
    var abrindo by mutableStateOf<String?>(null); private set

    /** O relógio do servidor, que é o da clínica. */
    private var desvio = Duration.ZERO
    var agora: Instant by mutableStateOf(Instant.now()); private set

    var menu by mutableStateOf(Menu()); private set
    private var onde by mutableStateOf(DaTela.Onde("/hoje"))

    /** O dia aparece por cima da tela quando ela está em Hoje e sem janela aberta. */
    val noDia by derivedStateOf { eu?.atende == true && onde.noDia && papel == null && !tudoDeHoje }

    /** A pessoa pediu a tela Hoje inteira: o resumo de cada paciente, o que espera assinatura. */
    var tudoDeHoje by mutableStateOf(false); private set
    fun vejaTudo(sim: Boolean) { tudoDeHoje = sim }
    val temVoltar by derivedStateOf { !noDia && eu != null && !onde.travada }
    val janelaAberta get() = onde.aberto
    val dia: Dia? by derivedStateOf { val e = eu; agenda?.let { a -> e?.let { monta(a, it, agora, tutores) } } }

    var papel by mutableStateOf<Papel?>(null); private set

    var digital by mutableStateOf(guarda.digital); private set
    var pediuTrava by mutableStateOf(false); private set
    var trancada by mutableStateOf(endereco != null && guarda.digital == true); private set
    private var saiuEm: Long? = null

    /** Quem fala com a tela. A janela se apresenta quando existe. */
    var tela: Tela? = null
    interface Tela {
        fun vai(caminho: String)
        fun abre(q: String)
        fun mexeu()
        fun recarrega(raiz: String)
    }

    init {
        if (endereco != null) quemSou()
    }

    private fun endereco(nome: String) = Endereco.de(nome, BuildConfig.ESQUEMA, BuildConfig.DOMINIO)
    private fun servidor(e: Endereco) = Servidor(e.raiz, DoAparelho, agente)

    fun procura(digitado: String) {
        val e = endereco(digitado)
        if (e == null) {
            erroDaClinica = "Esse endereço não é de uma clínica da Silvea. Digite só o nome dela."
            return
        }
        procurando = true
        erroDaClinica = null
        viewModelScope.launch {
            try {
                val s = servidor(e)
                s.clinica()
                guarda.clinica = e.nome
                servidor = s
                endereco = e
                quemSou()
            } catch (f: Falha) {
                erroDaClinica = if (f.status == 404) "Não achei essa clínica. Confira o nome com quem cuida do sistema." else f.message
            }
            procurando = false
        }
    }

    /** Troca de clínica: nada da anterior continua no aparelho. */
    fun esqueceClinica() {
        saiu()
        CookieManager.getInstance().removeAllCookies(null)
        guarda.clinica = null
        guarda.digital = null
        digital = null
        endereco = null
        servidor = null
        menu = Menu()
        onde = DaTela.Onde("/hoje")
    }

    private var perguntando: Job? = null
    private fun quemSou() {
        val s = servidor ?: return
        if (perguntando?.isActive == true) return
        perguntando = viewModelScope.launch {
            try {
                eu = s.eu()
                aviso = null
                le()
            } catch (f: Falha) {
                // Sem internet, a tela por baixo já diz isso do jeito dela.
                if (f.semSessao) {
                    // Sem ninguém dentro não há o que trancar: a tela de entrar já pede a senha.
                    if (!sabe) trancada = false
                    saiu()
                }
            }
            sabe = true
        }
    }

    private suspend fun le() {
        val s = servidor ?: return
        val e = eu?.takeIf { it.atende } ?: return
        try {
            val a = s.agenda(hoje(Instant.now().plus(desvio), e.clinica.fuso))
            desvio = Duration.between(Instant.now(), a.agora).takeIf { it.abs().seconds > 5 } ?: Duration.ZERO
            agora = Instant.now().plus(desvio)
            agenda = a
            aviso = null
            if (e.area == "veterinaria" && e.pode("VerFichaPaciente")) {
                val faltam = a.compromissos.filter { it.profissional == e.usuario.profissional }.map { it.paciente.id }.distinct().filter { it !in tutores }
                if (faltam.isNotEmpty()) tutores = tutores + s.bichos(faltam.take(60)).associate { it.paciente to it.tutor.nome }
            }
        } catch (f: Falha) {
            if (f.semSessao) caiu() else aviso = f.message
        }
    }
    private var lendo: Job? = null
    fun leDeNovo() {
        if (eu == null) return quemSou()
        // Vários horários mudam juntos quando alguém arruma a agenda: uma pergunta só, logo depois.
        lendo?.cancel()
        lendo = viewModelScope.launch {
            delay(250)
            le()
        }
    }

    /** Enquanto o dia está à vista. A tela avisa cada mudança; o minuto é para o relógio e para quando o fio dela caiu. */
    suspend fun acompanha() {
        while (true) {
            le()
            repeat(3) {
                delay(20_000)
                agora = Instant.now().plus(desvio)
            }
        }
    }

    fun atende(l: Linha) {
        val s = servidor ?: return
        if (abrindo != null) return
        abrindo = l.id
        viewModelScope.launch {
            try {
                tela?.vai("/atendimento/" + s.abre(l.id, uuid7()))
                delay(600)
            } catch (f: Falha) {
                if (f.semSessao) caiu() else aviso = f.message
            }
            abrindo = null
        }
    }

    fun ouviu(m: DaTela) {
        when (m) {
            is DaTela.Onde -> {
                onde = m
                if (m.caminho != "/" && m.caminho != "/hoje") tudoDeHoje = false
                // Quem trocou a senha provisória agora já pode ver o dia.
                if (eu?.provisoria != false) quemSou()
            }
            is DaTela.OMenu -> menu = m.menu
            DaTela.Mudou -> leDeNovo()
            DaTela.QuerTrava -> {
                digital = null
                pediuTrava = true
            }
            DaTela.OutraClinica -> esqueceClinica()
            is DaTela.Arquivo -> viewModelScope.launch { papel = papeis.recebe(m) }
            else -> Unit
        }
    }
    fun fechaPapel() { papel = null }

    /** A sessão acabou, aqui ou no servidor. A tela mostra a entrada, e o dia some da memória. */
    fun saiu() {
        eu = null
        agenda = null
        tutores = emptyMap()
        papel = null
        abrindo = null
        aviso = null
        tudoDeHoje = false
        servidor?.esquece()
        papeis.limpa()
    }

    /** O servidor encerrou a sessão enquanto o dia estava por cima: a tela de baixo ainda não sabe. */
    private fun caiu() {
        saiu()
        endereco?.let { tela?.recarrega(it.raiz + "/entrar") }
    }

    fun escolheDigital(sim: Boolean) {
        guarda.digital = sim
        digital = sim
        pediuTrava = false
    }
    fun semTrava() {
        guarda.digital = null
        digital = null
        pediuTrava = false
        trancada = false
    }
    fun abriu() { trancada = false }
    fun foi() {
        saiuEm = SystemClock.elapsedRealtime()
        CookieManager.getInstance().flush()
    }
    fun voltou() {
        val fora = saiuEm?.let { SystemClock.elapsedRealtime() - it } ?: return
        saiuEm = null
        // Atender o telefone e voltar não pede o dedo de novo.
        if (digital == true && eu != null && fora > TOLERA) trancada = true
        if (eu != null) leDeNovo()
    }

    private companion object { const val TOLERA = 60_000L }
}
