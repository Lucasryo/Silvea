package app.silvea.nucleo

import java.security.SecureRandom
import java.util.UUID

private val sorte = SecureRandom()

/** UUID versão 7: a hora na frente e o resto sorteado. Repetir o pedido com o mesmo id não abre duas consultas. */
fun uuid7(agora: Long = System.currentTimeMillis()): String {
    val alto = (agora shl 16) or 0x7000L or (sorte.nextLong() and 0x0FFF)
    val baixo = (sorte.nextLong() and 0x3FFF_FFFF_FFFF_FFFFL) or Long.MIN_VALUE
    return UUID(alto, baixo).toString()
}
