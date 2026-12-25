//! O que a farmácia aceita, e em que dia. É o único lugar das regras da receita com retenção. A data mora em
//! `nucleo::prazos`, que o aviso à gerência também lê.
//!
//! Fontes, lidas em 25/12/2026:
//! - RDC 1.000/2025, artigo 18, com o prazo da RDC 1.046/2026 (DOU de 03/11/2026): receita de controle especial e
//!   receita sujeita à retenção, em meio eletrônico, vão sem o número do SNCR até 03/03/2027. De 04/03/2027 em diante,
//!   só com ele. <https://www.in.gov.br/web/dou/-/resolucao-da-diretoria-colegiada-anvisa-n-1.046-de-29-de-outubro-de-2026-741186261>
//! - Vale o dia em que a receita foi feita: a de antes é aceita até acabar a validade dela, e o papel não leva número.
//!   <https://www.gov.br/anvisa/pt-br/assuntos/medicamentos/controlados/sncr/cartilha_sncr_farmacias_vf.pdf>
//! - Situação do SNCR: <https://www.gov.br/anvisa/pt-br/assuntos/medicamentos/controlados/sncr/situacao-do-sncr-ocorrencias-e-orientacoes>
//! - Duas vias no papel, a segunda fica na farmácia: RDC 471/2021, artigos 6º e 9º.
//! - Agonistas de GLP-1, duas vias e 90 dias: perguntas e respostas da Anvisa sobre a RDC 973/2025.
//!   <https://www.gov.br/anvisa/pt-br/centraisdeconteudo/publicacoes/monitoramento/farmacovigilancia/perguntas-e-respostas/perguntas-respostas-mudancas-na-comercializacao-e-escrituracao-dos-medicamentos-inibidores-glp-1>
//! - Produto de uso veterinário controlado: Portaria MAPA 837/2025, notificação numerada pelo cadastro do profissional.
//!   <https://www.gov.br/agricultura/pt-br/assuntos/insumos-agropecuarios/insumos-pecuarios/produtos-veterinarios/cadastro-de-medicos-veterinarios/arquivos/PerguntaserespostasNOVAREGULAMENTAODECONTROLADOS.pdf>
//!
//! Quando a Silvea receber o número pelo SNCR, é aqui que a folha volta a sair eletrônica.

pub use nucleo::prazos::RECEITA_SEM_NUMERO as ULTIMO_DIA_SEM_NUMERO;
use serde::Serialize;
use time::Date;

use crate::{papel::TipoFolha, texto::palavras};

time::serde::format_description!(dia, Date, "[year]-[month]-[day]");

/// As substâncias que a Anvisa nomeia, e os nomes com que elas são vendidas aqui.
const GLP1: [&str; 14] = [
    "semaglutida",
    "liraglutida",
    "dulaglutida",
    "tirzepatida",
    "lixisenatida",
    "ozempic",
    "wegovy",
    "rybelsus",
    "victoza",
    "saxenda",
    "trulicity",
    "mounjaro",
    "soliqua",
    "xultophy",
];

/// O que a tela diz sobre a folha antes e depois de assinar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Farmacia {
    /// Assinada com certificado, a farmácia aceita pelo celular.
    pub eletronica: bool,
    /// O último dia de assinar assim. Vazio é sem data marcada.
    #[serde(with = "dia::option")]
    pub ate: Option<Date>,
    pub texto: String,
}

/// Emagrecedor e remédio de diabetes que fica retido na farmácia desde a RDC 973/2025.
#[must_use]
pub fn retido(nome: &str) -> bool {
    palavras(nome).iter().any(|p| GLP1.contains(&p.as_str()))
}

fn pede_numero(t: TipoFolha) -> bool {
    matches!(t, TipoFolha::Antimicrobiano | TipoFolha::Retida | TipoFolha::ControleEspecial)
}

/// Assinada neste dia, a folha só vale no papel, com a assinatura à mão?
#[must_use]
pub fn so_no_papel(t: TipoFolha, dia: Date) -> bool {
    t == TipoFolha::Notificacao || (pede_numero(t) && dia > ULTIMO_DIA_SEM_NUMERO)
}

/// `None` na prescrição sem remédio, que não vai à farmácia.
#[must_use]
pub fn diz(t: TipoFolha, dia: Date, animal: bool) -> Option<Farmacia> {
    let ate = (pede_numero(t) && dia <= ULTIMO_DIA_SEM_NUMERO).then_some(ULTIMO_DIA_SEM_NUMERO);
    let mut texto = match t {
        TipoFolha::Cuidado => return None,
        TipoFolha::Simples => "Com o seu certificado, a farmácia aceita pelo celular.",
        TipoFolha::Notificacao => "Vai no talonário oficial, à mão. A Silvea só guarda o número.",
        _ if ate.is_some() => {
            "Com o seu certificado, a farmácia aceita pelo celular se você assinar até 03/03/2027. Depois desse dia, sai em papel."
        }
        _ => {
            "Sai em papel, em duas vias, para você assinar à mão. Desde 04/03/2027 a farmácia só aceita pelo celular com o número da Anvisa, que a Silvea ainda não recebe."
        }
    }
    .to_owned();
    if animal && matches!(t, TipoFolha::ControleEspecial | TipoFolha::Notificacao) {
        texto += " Isto é para remédio de gente. Produto veterinário controlado pede a notificação do Ministério da Agricultura, com o número do seu cadastro.";
    }
    Some(Farmacia { eletronica: !so_no_papel(t, dia), ate, texto })
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    const DIA: Date = ULTIMO_DIA_SEM_NUMERO;
    const COM_RETENCAO: [TipoFolha; 3] =
        [TipoFolha::Antimicrobiano, TipoFolha::Retida, TipoFolha::ControleEspecial];

    #[test]
    fn o_dia_3_de_marco_ainda_vale_e_o_dia_4_vai_para_o_papel() {
        let quatro = DIA.next_day().unwrap_or(DIA);
        assert_eq!(quatro, date!(2027 - 03 - 04));
        for t in COM_RETENCAO {
            assert!(!so_no_papel(t, DIA) && so_no_papel(t, quatro), "{t:?}");
            let (antes, depois) = (diz(t, DIA, false), diz(t, quatro, false));
            assert!(
                antes.is_some_and(|f| f.eletronica && f.ate == Some(DIA) && f.texto.contains("03/03/2027"))
            );
            assert!(
                depois.is_some_and(|f| !f.eletronica && f.ate.is_none() && f.texto.contains("duas vias"))
            );
        }
        let fio = diz(TipoFolha::Retida, DIA, false).map(|f| serde_json::to_value(f).unwrap_or_default());
        assert_eq!(fio.map(|v| v["ate"].clone()), Some("2027-03-03".into()));
        for dia in [DIA, quatro] {
            assert!(!so_no_papel(TipoFolha::Simples, dia) && so_no_papel(TipoFolha::Notificacao, dia));
            assert!(diz(TipoFolha::Cuidado, dia, false).is_none());
        }
    }

    #[test]
    fn animal_ouve_da_regra_da_agricultura_so_no_controlado() {
        let fala = |t, animal| diz(t, DIA, animal).is_some_and(|f| f.texto.contains("Agricultura"));
        assert!(fala(TipoFolha::ControleEspecial, true) && fala(TipoFolha::Notificacao, true));
        assert!(!fala(TipoFolha::Antimicrobiano, true) && !fala(TipoFolha::ControleEspecial, false));
    }

    #[test]
    fn glp1_pelo_nome_do_remedio_ou_da_caixa() {
        assert!(retido("Semaglutida 1 mg") && retido("Mounjaro 5 mg, caneta"));
        assert!(!retido("Metformina 850 mg") && !retido("Insulina glargina"));
    }
}
