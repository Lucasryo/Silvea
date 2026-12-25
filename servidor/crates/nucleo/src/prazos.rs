//! Os dias em que a regra de fora muda. Um lugar só: a nota, a receita e o aviso à gerência leem daqui.
//!
//! O que muda em cada um, com o endereço da fonte, está em `recibos::reforma` e em `clinico::farmacia`.

use time::{Date, macros::date};

/// IBS e CBS na nota de quem está no regime regular, e de quem é do Simples mas paga os dois por fora.
pub const IBSCBS_REGULAR: Date = date!(2026 - 10 - 01);
/// IBS e CBS na nota do Simples que paga tudo na guia única, MEI incluído.
pub const IBSCBS_SIMPLES: Date = date!(2027 - 03 - 01);
/// O último dia em que a receita eletrônica com retenção vale sem o número do SNCR. Conta o dia em que ela é assinada.
pub const RECEITA_SEM_NUMERO: Date = date!(2027 - 03 - 03);

/// A partir de que dia de serviço a nota precisa levar IBS e CBS.
#[must_use]
pub fn ibscbs_desde(simples: &str, regular: bool) -> Date {
    if simples == "nao" || regular { IBSCBS_REGULAR } else { IBSCBS_SIMPLES }
}
