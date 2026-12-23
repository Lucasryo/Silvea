package app.silvea.papel

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.pdf.PdfRenderer
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.print.PageRange
import android.print.PrintAttributes
import android.print.PrintDocumentAdapter
import android.print.PrintDocumentInfo
import android.print.PrintManager
import android.util.Base64
import androidx.core.content.FileProvider
import androidx.core.graphics.createBitmap
import app.silvea.BuildConfig
import app.silvea.dentro.DaTela
import java.io.File
import java.io.FileOutputStream
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** Um arquivo que saiu da Silvea. Fica no lugar reservado do aplicativo até a pessoa dizer para onde vai. */
class Papel(val arquivo: File, val tipo: String) {
    val nome: String get() = arquivo.name
    val pdf get() = tipo == PDF
    val peso get() = arquivo.length()

    companion object { const val PDF = "application/pdf" }
}

class Papeis(private val context: Context) {
    private val pasta = File(context.cacheDir, "papeis")

    init { limpa() }

    fun limpa() { pasta.deleteRecursively() }

    suspend fun recebe(m: DaTela.Arquivo): Papel = withContext(Dispatchers.IO) {
        // O nome vem de fora: só a última parte, e sem nada que ande de pasta.
        val nome = limpo(m.nome)
        val f = File(File(pasta, UUID.randomUUID().toString()).apply { mkdirs() }, nome)
        val bytes = Base64.decode(m.dados, Base64.DEFAULT)
        f.writeBytes(bytes)
        // O tipo sai do conteúdo: um PDF é o que começa como PDF.
        val pdf = bytes.size > 4 && String(bytes, 0, 5, Charsets.US_ASCII) == "%PDF-"
        Papel(f, if (pdf) Papel.PDF else m.tipo.substringBefore(';').ifEmpty { "application/octet-stream" })
    }

    private fun lugar(p: Papel) = FileProvider.getUriForFile(context, BuildConfig.APPLICATION_ID + ".papeis", p.arquivo)

    fun envia(p: Papel): Intent = Intent.createChooser(
        Intent(Intent.ACTION_SEND).setType(p.tipo).putExtra(Intent.EXTRA_STREAM, lugar(p)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            .apply { clipData = ClipData.newRawUri(p.nome, lugar(p)) },
        null,
    )
    fun abre(p: Papel): Intent = Intent(Intent.ACTION_VIEW).setDataAndType(lugar(p), p.tipo).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)

    companion object {
        fun limpo(nome: String): String =
            nome.substringAfterLast('/').substringAfterLast('\\').replace(Regex("[\\p{Cntrl}:*?\"<>|]"), "").trim().trimStart('.').takeLast(120).ifEmpty { "arquivo" }
    }
}

/** As folhas do PDF. O Android só abre uma por vez: quem pede junto espera. */
class Folhas(arquivo: File) : AutoCloseable {
    private val fd = ParcelFileDescriptor.open(arquivo, ParcelFileDescriptor.MODE_READ_ONLY)
    private val leitor = PdfRenderer(fd)
    private val vez = Mutex()
    private var fechado = false
    val quantas = leitor.pageCount

    suspend fun desenha(i: Int, largura: Int): Bitmap? = withContext(Dispatchers.IO) {
        vez.withLock {
            if (fechado) return@withLock null
            leitor.openPage(i).use { p ->
                createBitmap(largura, (largura.toLong() * p.height / p.width).toInt()).also {
                    it.eraseColor(android.graphics.Color.WHITE)
                    p.render(it, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                }
            }
        }
    }
    override fun close() {
        fechado = true
        // Uma folha ainda sendo desenhada termina antes.
        Thread { while (!vez.tryLock()) Thread.sleep(5); leitor.close(); fd.close() }.start()
    }
}

fun imprime(activity: Context, p: Papel) {
    (activity.getSystemService(Context.PRINT_SERVICE) as PrintManager).print(p.nome, object : PrintDocumentAdapter() {
        override fun onLayout(antes: PrintAttributes?, novo: PrintAttributes, sinal: CancellationSignal, r: LayoutResultCallback, e: Bundle?) {
            if (sinal.isCanceled) r.onLayoutCancelled()
            else r.onLayoutFinished(PrintDocumentInfo.Builder(p.nome).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build(), antes != novo)
        }
        override fun onWrite(folhas: Array<out PageRange>, destino: ParcelFileDescriptor, sinal: CancellationSignal, r: WriteResultCallback) {
            try {
                p.arquivo.inputStream().use { de -> FileOutputStream(destino.fileDescriptor).use { de.copyTo(it) } }
                r.onWriteFinished(arrayOf(PageRange.ALL_PAGES))
            } catch (e: java.io.IOException) {
                r.onWriteFailed(e.message)
            }
        }
    }, null)
}
