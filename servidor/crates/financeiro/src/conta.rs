//! A conta do repasse, linha a linha. Uma função só decide qual regra vale e quanto rende: a tela, a soma do
//! mês e o fechamento usam a mesma.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::Date;
use uuid::Uuid;

use crate::{
    dinheiro::{por_extenso, porcento, reais},
    tipos::{Dia, Mes},
};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Regra {
    pub id: Uuid,
    pub profissional_id: Uuid,
    /// Vazio é qualquer procedimento.
    pub procedimento_id: Option<Uuid>,
    pub convenio_id: Option<Uuid>,
    /// Só particular. Sem isto e sem convênio, vale para qualquer um que pague.
    pub particular: bool,
    /// `percentual` ou `fixo`.
    pub tipo: String,
    /// Centésimos de porcento ou centavos, conforme o tipo.
    pub valor: i64,
    pub de: Dia,
    pub ate: Option<Dia>,
}

/// O que a conta precisa saber de um atendimento.
#[derive(Debug, Clone, FromRow)]
pub struct Linha {
    pub id: Uuid,
    pub profissional_id: Uuid,
    pub procedimento_id: Uuid,
    pub convenio_id: Option<Uuid>,
    pub dia: Dia,
    /// Quando o dinheiro conta.
    pub mes: Mes,
    /// O mês do atendimento, ou o primeiro que estava aberto depois dele.
    pub mes_feito: Mes,
    /// O mês do atendimento já fechou e esta linha não foi repassada nele.
    pub feito_fechou: bool,
    pub valor: i64,
    pub desconto: i64,
    pub taxa: i64,
    pub situacao: String,
    /// Pedaço de um atendimento que a pessoa paga em parcelas. O atendimento é um só.
    pub em_parte: bool,
    /// O dinheiro voltou inteiro para quem pagou, e ninguém espera outro.
    pub devolvida: bool,
}

impl Linha {
    /// O dinheiro já entrou, e conta neste mês.
    pub fn entrou(&self, mes: Mes) -> bool {
        self.situacao == "recebido" && self.mes == mes
    }
    /// Valor fixo aparece só no mês do atendimento, mesmo que o dinheiro venha depois. Se aquele mês fechou sem
    /// repassar a linha, porque a regra fixa nasceu mais tarde, vale o mês do dinheiro. Devolvida inteira, só o valor
    /// fixo fica: ele é pelo atendimento feito.
    pub fn cabe(&self, regra: Option<&Regra>, mes: Mes) -> bool {
        if regra.is_some_and(Regra::fixa) {
            self.mes_feito == mes || (self.feito_fechou && self.mes == mes)
        } else {
            !self.devolvida
        }
    }
    fn liquido(&self) -> i64 {
        self.valor - self.desconto - self.taxa
    }
}

impl Regra {
    /// Procedimento pesa mais que quem paga. Sem nenhum dos dois, é o resto.
    fn peso(&self) -> u8 {
        2 * u8::from(self.procedimento_id.is_some()) + u8::from(self.convenio_id.is_some() || self.particular)
    }
    fn vale(&self, l: &Linha) -> bool {
        let dia: Date = l.dia.0;
        self.profissional_id == l.profissional_id
            && self.de.0 <= dia
            && self.ate.is_none_or(|a| dia <= a.0)
            && self.procedimento_id.is_none_or(|p| p == l.procedimento_id)
            && self.convenio_id.is_none_or(|c| Some(c) == l.convenio_id)
            && !(self.particular && l.convenio_id.is_some())
    }
    pub fn fixa(&self) -> bool {
        self.tipo == "fixo"
    }
    pub fn rende(&self, liquido: i64) -> i64 {
        if self.fixa() { self.valor } else { porcento(liquido, self.valor) }
    }
    /// `40%` ou `R$ 45 por atendimento`.
    pub fn em_palavras(&self) -> String {
        if self.fixa() { format!("{} por atendimento", reais(self.valor)) } else { por_extenso(self.valor) }
    }
}

/// A regra mais específica ganha. O banco não deixa duas iguais valerem no mesmo dia; se um dia deixasse,
/// ganharia a que começou por último.
pub fn acha<'a>(regras: &'a [Regra], l: &Linha) -> Option<&'a Regra> {
    regras.iter().filter(|r| r.vale(l)).max_by_key(|r| (r.peso(), r.de))
}

/// Quanto a linha rende agora e quanto vai render quando o dinheiro entrar. Só o percentual espera: o valor
/// fixo é pelo atendimento feito.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Parte {
    pub base: i64,
    pub repasse: i64,
    pub retido: i64,
}

pub fn parte(l: &Linha, regra: Option<&Regra>, mes: Mes) -> Parte {
    // O valor fixo é pelo atendimento, e a primeira parte já o levou.
    let rende = regra.map_or(0, |r| if r.fixa() && l.em_parte { 0 } else { r.rende(l.liquido()) });
    let entrou = l.entrou(mes);
    let base = if entrou { l.liquido() } else { 0 };
    if entrou || regra.is_some_and(Regra::fixa) {
        Parte { base, repasse: rende, retido: 0 }
    } else {
        Parte { base, repasse: 0, retido: rende }
    }
}

/// A conta escrita, para a pessoa conferir com a calculadora.
pub fn em_palavras(valor: i64, descontos: i64, regra: Option<&Regra>, entrou: bool) -> String {
    let Some(r) = regra else { return "Nenhuma regra serve para este atendimento.".into() };
    if r.fixa() {
        let espera = if entrou { "" } else { ". O que ainda não entrou não muda o valor fixo." };
        return format!("{} feito{espera}", r.em_palavras());
    }
    let liquido = valor - descontos;
    let sem =
        if descontos > 0 { format!(" ({} menos {})", reais(valor), reais(descontos)) } else { String::new() };
    let conta = format!("{} de {}{sem} dá {}", r.em_palavras(), reais(liquido), reais(r.rende(liquido)));
    if entrou { conta } else { format!("{conta}, quando o pagamento entrar") }
}

/// O mês de uma pessoa. De `produzido` até `a_receber`, cada número sai do anterior.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resumo {
    pub produzido: i64,
    pub nao_entrou: i64,
    /// Repasse que espera o dinheiro entrar.
    pub retido: i64,
    pub descontos: i64,
    pub base: i64,
    pub repasse: i64,
    pub fica: i64,
    pub ajuste: i64,
    pub a_receber: i64,
    pub linhas: i64,
}

impl Resumo {
    pub fn soma(&mut self, l: &Linha, p: Parte, mes: Mes) {
        self.linhas += 1;
        self.produzido += l.valor;
        if l.entrou(mes) {
            self.descontos += l.desconto + l.taxa;
        } else {
            self.nao_entrou += l.valor;
        }
        self.base += p.base;
        self.repasse += p.repasse;
        self.retido += p.retido;
        self.fica = self.base - self.repasse;
        self.a_receber = self.repasse + self.ajuste;
    }
    pub fn ajusta(&mut self, valor: i64) {
        self.ajuste += valor;
        self.a_receber = self.repasse + self.ajuste;
    }
}

#[cfg(test)]
mod testes {
    use time::macros::date;

    use super::*;

    const DEZ: Date = date!(2026 - 12 - 01);

    struct Mesa {
        pessoa: Uuid,
        consulta: Uuid,
        outro: Uuid,
        cedro: Uuid,
        lavanda: Uuid,
    }

    fn mesa() -> Mesa {
        let n = Uuid::now_v7;
        Mesa { pessoa: n(), consulta: n(), outro: n(), cedro: n(), lavanda: n() }
    }

    impl Mesa {
        fn regra(&self, proc_: Option<Uuid>, conv: Option<Uuid>, tipo: &str, valor: i64) -> Regra {
            Regra {
                id: Uuid::now_v7(),
                profissional_id: self.pessoa,
                procedimento_id: proc_,
                convenio_id: conv,
                particular: false,
                tipo: tipo.into(),
                valor,
                de: Dia(date!(2026 - 01 - 01)),
                ate: None,
            }
        }
        fn linha(&self, proc_: Uuid, conv: Option<Uuid>, valor: i64, situacao: &str) -> Linha {
            Linha {
                id: Uuid::now_v7(),
                profissional_id: self.pessoa,
                procedimento_id: proc_,
                convenio_id: conv,
                dia: Dia(date!(2026 - 12 - 11)),
                mes: Mes::de(DEZ),
                mes_feito: Mes::de(DEZ),
                feito_fechou: false,
                valor,
                desconto: 0,
                taxa: 0,
                situacao: situacao.into(),
                em_parte: false,
                devolvida: false,
            }
        }
    }

    #[test]
    fn a_mais_especifica_ganha() {
        let m = mesa();
        // As regras da Dra. Marina no protótipo.
        let regras = [
            m.regra(None, None, "percentual", 5000),
            m.regra(Some(m.consulta), Some(m.cedro), "percentual", 4000),
            m.regra(None, Some(m.lavanda), "percentual", 4500),
            m.regra(Some(m.outro), None, "percentual", 5500),
        ];
        let vale = |p, c| acha(&regras, &m.linha(p, c, 100, "recebido")).unwrap().valor;
        assert_eq!(vale(m.consulta, Some(m.cedro)), 4000);
        assert_eq!(vale(m.consulta, Some(m.lavanda)), 4500);
        assert_eq!(vale(m.consulta, None), 5000);
        assert_eq!(vale(m.outro, Some(m.lavanda)), 5500, "procedimento pesa mais que convênio");
        let outra = Linha { profissional_id: Uuid::now_v7(), ..m.linha(m.consulta, None, 100, "recebido") };
        assert!(acha(&regras, &outra).is_none(), "regra de um não serve para o outro");
    }

    #[test]
    fn particular_nao_pega_convenio_e_a_data_do_atendimento_decide() {
        let m = mesa();
        let so_particular = Regra { particular: true, ..m.regra(None, None, "percentual", 6000) };
        let velha =
            Regra { ate: Some(Dia(date!(2026 - 12 - 10))), ..m.regra(None, None, "percentual", 1000) };
        let nova = Regra { de: Dia(date!(2026 - 12 - 11)), ..m.regra(None, None, "percentual", 2000) };
        let regras = [velha, nova, so_particular];
        assert_eq!(acha(&regras, &m.linha(m.consulta, None, 1, "recebido")).unwrap().valor, 6000);
        assert_eq!(acha(&regras, &m.linha(m.consulta, Some(m.cedro), 1, "recebido")).unwrap().valor, 2000);
        let vespera =
            Linha { dia: Dia(date!(2026 - 12 - 10)), ..m.linha(m.consulta, Some(m.cedro), 1, "recebido") };
        assert_eq!(acha(&regras, &vespera).unwrap().valor, 1000);
    }

    #[test]
    fn so_conta_o_que_entrou_neste_mes() {
        let m = mesa();
        let r = [m.regra(None, None, "percentual", 5000), m.regra(Some(m.outro), None, "fixo", 4500)];
        let conta = |l: &Linha| parte(l, acha(&r, l), Mes::de(DEZ));
        let paga = Linha { taxa: 1200, ..m.linha(m.consulta, None, 40_000, "recebido") };
        assert_eq!(conta(&paga), Parte { base: 38_800, repasse: 19_400, retido: 0 });
        for espera in ["aguarda", "glosa"] {
            let l = m.linha(m.consulta, None, 16_000, espera);
            assert_eq!(conta(&l), Parte { base: 0, repasse: 0, retido: 8000 });
        }
        let em_janeiro = Linha { mes: Mes::de(date!(2027 - 01 - 01)), ..paga };
        assert_eq!(conta(&em_janeiro), Parte { base: 0, repasse: 0, retido: 19_400 });
    }

    #[test]
    fn valor_fixo_e_do_mes_do_atendimento_e_nao_espera_o_dinheiro() {
        let m = mesa();
        let (dez, jan) = (Mes::de(DEZ), Mes::de(date!(2027 - 01 - 01)));
        let (fixa, pct) =
            (m.regra(Some(m.outro), None, "fixo", 4500), m.regra(None, None, "percentual", 5000));
        for espera in ["aguarda", "glosa"] {
            let l = m.linha(m.outro, None, 12_000, espera);
            assert_eq!(parte(&l, Some(&fixa), dez), Parte { base: 0, repasse: 4500, retido: 0 });
        }
        let l = m.linha(m.outro, None, 12_000, "recebido");
        assert_eq!(parte(&l, Some(&fixa), dez), Parte { base: 12_000, repasse: 4500, retido: 0 });
        // Feita em dezembro, paga em janeiro.
        let l = Linha { mes: jan, ..l };
        assert_eq!((l.cabe(Some(&fixa), dez), l.cabe(Some(&fixa), jan)), (true, false));
        assert_eq!((l.cabe(Some(&pct), dez), l.cabe(Some(&pct), jan)), (true, true));
        assert_eq!(parte(&l, Some(&fixa), dez), Parte { base: 0, repasse: 4500, retido: 0 });
        // A regra fixa nasceu depois de dezembro fechar: a linha não some, vai com o dinheiro.
        assert!(Linha { feito_fechou: true, ..l.clone() }.cabe(Some(&fixa), jan));
        // O dinheiro voltou inteiro: a parte do percentual não espera mais nada, e o valor fixo é do trabalho feito.
        let volta = Linha { devolvida: true, ..l };
        assert_eq!((volta.cabe(Some(&pct), dez), volta.cabe(Some(&fixa), dez)), (false, true));
    }

    #[test]
    fn o_resumo_fecha_a_conta() {
        let m = mesa();
        let regras = [m.regra(None, None, "percentual", 3333)];
        let mes = Mes::de(DEZ);
        let mut r = Resumo::default();
        for (valor, desconto, situacao) in
            [(40_001, 7, "recebido"), (333, 0, "recebido"), (16_000, 0, "glosa")]
        {
            let l = Linha { desconto, ..m.linha(m.consulta, None, valor, situacao) };
            r.soma(&l, parte(&l, acha(&regras, &l), mes), mes);
        }
        r.ajusta(-600);
        assert_eq!(r.produzido - r.nao_entrou - r.descontos, r.base);
        assert_eq!((r.base - r.fica + r.ajuste, r.linhas), (r.a_receber, 3));
        assert_eq!((r.repasse, r.retido), (13_330 + 111, 5333));
    }

    #[test]
    fn a_conta_se_le() {
        let m = mesa();
        let r = m.regra(None, None, "percentual", 5000);
        let l = Linha { taxa: 1200, ..m.linha(m.consulta, None, 40_000, "recebido") };
        let mes = Mes::de(DEZ);
        assert_eq!(
            em_palavras(40_000, 1200, Some(&r), l.entrou(mes)),
            "50% de R$ 388 (R$ 400 menos R$ 12) dá R$ 194"
        );
        let l = m.linha(m.consulta, None, 16_000, "aguarda");
        assert_eq!(
            em_palavras(16_000, 0, Some(&r), l.entrou(mes)),
            "50% de R$ 160 dá R$ 80, quando o pagamento entrar"
        );
        let fixa = m.regra(None, None, "fixo", 4500);
        assert_eq!(em_palavras(12_000, 3000, Some(&fixa), true), "R$ 45 por atendimento feito");
        assert_eq!(
            em_palavras(12_000, 3000, Some(&fixa), false),
            "R$ 45 por atendimento feito. O que ainda não entrou não muda o valor fixo."
        );
        assert_eq!(em_palavras(100, 0, None, false), "Nenhuma regra serve para este atendimento.");
    }
}
