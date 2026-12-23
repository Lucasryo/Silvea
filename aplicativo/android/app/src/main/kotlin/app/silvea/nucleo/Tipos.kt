package app.silvea.nucleo

import java.time.Instant
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json

/** O servidor pode ganhar campo novo sem quebrar o aplicativo que já está no celular das pessoas. */
val json = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
}

object Momento : KSerializer<Instant> {
    override val descriptor = PrimitiveSerialDescriptor("Momento", PrimitiveKind.STRING)
    override fun serialize(encoder: Encoder, value: Instant) = encoder.encodeString(value.toString())
    override fun deserialize(decoder: Decoder): Instant = Instant.parse(decoder.decodeString())
}
typealias Hora = @Serializable(with = Momento::class) Instant

@Serializable
data class Clinica(val nome: String, val slug: String, val fuso: String = "America/Sao_Paulo", val suspensa: Boolean = false)

@Serializable
data class Usuario(val id: String, val nome: String, @SerialName("profissional_id") val profissional: String? = null)

/** Quem entrou: o mesmo `GET /eu` da tela do computador. */
@Serializable
data class Eu(
    val usuario: Usuario,
    val clinica: Clinica,
    val permissoes: Set<String> = emptySet(),
    val modulos: Set<String> = emptySet(),
    val area: String = "medica",
    val jeito: String = "equipe",
    @SerialName("senha_provisoria") val provisoria: Boolean = false,
) {
    fun pode(o: String) = o in permissoes

    /** O dia nativo é de quem atende. Recepção, financeiro e gerência usam as telas de sempre. */
    val atende get() = usuario.profissional != null && pode("EditarProntuario") && pode("VerAgenda") && !provisoria
}

@Serializable
data class Curto(val id: String, val nome: String)

@Serializable
data class Compromisso(
    val id: String,
    val paciente: Curto,
    @SerialName("profissional_id") val profissional: String,
    @SerialName("tipo_id") val tipo: String,
    val inicio: Hora,
    val fim: Hora,
    val situacao: String,
    val nota: String? = null,
    @SerialName("chegou_em") val chegou: Hora? = null,
    @SerialName("comecou_em") val comecou: Hora? = null,
    @SerialName("atraso_min") val atraso: Int? = null,
)

@Serializable
data class Agenda(val agora: Hora, val tipos: List<Curto> = emptyList(), val compromissos: List<Compromisso> = emptyList())

@Serializable
data class Aberto(val id: String)

@Serializable
data class Bicho(@SerialName("paciente_id") val paciente: String, val tutor: Curto)

@Serializable
data class Lista<T>(val itens: List<T> = emptyList())
