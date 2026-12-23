package app.silvea.dentro

import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognitionSupport
import android.speech.RecognitionSupportCallback
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import androidx.core.content.ContextCompat

/**
 * A voz do Android no lugar da voz do navegador, que dentro de um aplicativo não funciona. Quando o português está no
 * aparelho, a fala não sai dele. O texto vai para a tela, que é quem escreve e quem avisa a pessoa.
 */
class Ditado(private val context: Context, private val conta: (q: String, texto: String) -> Unit) {
    private var ouvido: SpeechRecognizer? = null

    private fun pedido() = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
        .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
        .putExtra(RecognizerIntent.EXTRA_LANGUAGE, PT).putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true).apply {
            // Uma escuta comprida, sem o apito a cada frase.
            if (Build.VERSION.SDK_INT >= 33) {
                putExtra(RecognizerIntent.EXTRA_SEGMENTED_SESSION, RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS)
                putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, 8_000)
            }
        }

    /** O português já está neste aparelho? */
    fun temAqui(diz: (Boolean) -> Unit) {
        if (Build.VERSION.SDK_INT < 33 || !SpeechRecognizer.isOnDeviceRecognitionAvailable(context)) return diz(false)
        val o = SpeechRecognizer.createOnDeviceSpeechRecognizer(context)
        o.checkRecognitionSupport(pedido(), ContextCompat.getMainExecutor(context), object : RecognitionSupportCallback {
            override fun onSupportResult(s: RecognitionSupport) = fim(s.installedOnDeviceLanguages.any { it.replace('_', '-').equals(PT, true) })
            override fun onError(erro: Int) = fim(false)
            private fun fim(tem: Boolean) {
                o.destroy()
                diz(tem)
            }
        })
    }

    fun ouve(aqui: Boolean) {
        solta()
        if (!SpeechRecognizer.isRecognitionAvailable(context)) return conta("erro", "service-not-allowed")
        val o = if (aqui && Build.VERSION.SDK_INT >= 33) SpeechRecognizer.createOnDeviceSpeechRecognizer(context) else SpeechRecognizer.createSpeechRecognizer(context)
        ouvido = o
        o.setRecognitionListener(object : RecognitionListener {
            private fun texto(b: Bundle?) = b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
            private fun fim(b: Bundle?) { texto(b).let { if (it.isNotBlank()) conta("fim", "$it ") } }
            private fun parou() {
                if (ouvido === o) {
                    solta()
                    conta("parou", "")
                }
            }
            override fun onPartialResults(b: Bundle?) { if (ouvido === o) conta("meio", texto(b)) }
            override fun onSegmentResults(b: Bundle) = fim(b)
            override fun onEndOfSegmentedSession() = parou()
            override fun onResults(b: Bundle?) {
                fim(b)
                parou()
            }
            override fun onError(erro: Int) {
                if (ouvido !== o) return
                conta("erro", ERROS[erro] ?: "aborted")
                parou()
            }
            override fun onReadyForSpeech(b: Bundle?) = Unit
            override fun onBeginningOfSpeech() = Unit
            override fun onRmsChanged(db: Float) = Unit
            override fun onBufferReceived(b: ByteArray?) = Unit
            override fun onEndOfSpeech() = Unit
            override fun onEvent(t: Int, b: Bundle?) = Unit
        })
        o.startListening(pedido())
    }

    /** Parar não joga fora o que estava no meio da frase: o último texto ainda chega. */
    fun cala() { ouvido?.stopListening() }
    fun solta() {
        ouvido?.destroy()
        ouvido = null
    }

    private companion object {
        const val PT = "pt-BR"
        /** Os nomes que `web/src/atendimento/voz.svelte.ts` já sabe explicar. */
        val ERROS = mapOf(
            SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS to "not-allowed",
            SpeechRecognizer.ERROR_AUDIO to "audio-capture",
            SpeechRecognizer.ERROR_NETWORK to "network",
            SpeechRecognizer.ERROR_NETWORK_TIMEOUT to "network",
            SpeechRecognizer.ERROR_SERVER to "network",
            SpeechRecognizer.ERROR_NO_MATCH to "no-speech",
            SpeechRecognizer.ERROR_SPEECH_TIMEOUT to "no-speech",
        )
    }
}
