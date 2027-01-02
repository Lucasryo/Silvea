//! As cartas da mensalidade: o que aconteceu, o que continua valendo e o que fazer. Nenhuma assusta, e nenhuma pede dado por
//! e-mail: o caminho é sempre Meu plano, com a senha de sempre.

use super::{AJUDA, Carta, Folha, Hora, PLANO, Silvea, VENCIMENTO, botao, dados, frase, reais};

impl Silvea {
    pub fn da_cobranca_recusada(&self, url: &str, valor: Option<i64>, quando: Hora) -> Carta {
        let link = format!("{url}/meu-plano");
        let mut linhas = vec![("Quando", quando.data())];
        if let Some(v) = valor.filter(|v| *v > 0) {
            linhas.insert(0, ("Mensalidade", reais(v)));
        }
        let linhas: Vec<(&str, &str)> = linhas.iter().map(|(a, b)| (*a, b.as_str())).collect();
        self.monta(&Folha {
            assunto: "O pagamento da Silvea não passou",
            previa: "A clínica continua funcionando. Dá para resolver em um minuto.",
            capa: &VENCIMENTO,
            titulo: "O pagamento não passou",
            blocos: &[
                frase("Acontece: o cartão venceu, o limite acabou ou o banco não liberou. A clínica continua funcionando, e nada se perdeu.", "", ""),
                dados(&linhas),
                frase("Em Meu plano você troca o cartão ou tenta de novo.", "", ""),
                botao("Resolver o pagamento", &link),
            ],
            fim: "Já resolveu? Então está tudo certo. Se o pagamento demorar mais de 7 dias, a clínica pode ficar só para leitura, e a Silvea avisa antes.",
            leva: Some(&link),
            quem: None,
        })
    }

    pub fn do_so_para_leitura(&self, url: &str, em: Hora) -> Carta {
        let link = format!("{url}/meu-plano");
        self.monta(&Folha {
            assunto: "A clínica vai ficar só para leitura",
            previa: "Se o pagamento entrar antes, nada muda.",
            capa: &VENCIMENTO,
            titulo: &format!("Só para leitura em {}", em.data()),
            blocos: &[
                frase("A mensalidade ainda está em aberto. Se ela for paga antes deste dia, nada muda.", "", ""),
                dados(&[("Começa em", &em.curta())]),
                frase("Só para leitura quer dizer que dá para ler, imprimir, levar os dados e pagar, mas não para gravar. Nada se apaga, e tudo volta sozinho quando o pagamento entra.", "", ""),
                botao("Resolver o pagamento", &link),
            ],
            fim: "Já pagou? Então não precisa fazer nada.",
            leva: Some(&link),
            quem: None,
        })
    }

    pub fn da_assinatura_que_acabou(&self, url: &str, quando: Hora) -> Carta {
        let link = format!("{url}/meu-plano");
        self.monta(&Folha {
            assunto: "A assinatura da Silvea terminou",
            previa: "Nada mais é cobrado, e nada do que você guardou se perdeu.",
            capa: &PLANO,
            titulo: "A assinatura terminou",
            blocos: &[
                frase("Nada mais é cobrado, e nada do que você guardou se perdeu.", "", ""),
                dados(&[("Terminou em", &quando.data())]),
                frase("Para continuar, assine de novo em Meu plano. Está de saída? Entre e leve todos os seus dados quando quiser.", "", ""),
                botao("Ver o meu plano", &link),
            ],
            fim: "Não pediu para cancelar? Fale com a gente pela Ajuda, dentro da Silvea.",
            leva: Some(&link),
            quem: None,
        })
    }

    pub fn do_dinheiro_que_volta(&self, url: &str, valor: i64, acabou: bool) -> Carta {
        let link = format!("{url}/meu-plano");
        self.monta(&Folha {
            assunto: "O seu dinheiro está voltando",
            previa: "A devolução já foi feita, no mesmo cartão.",
            capa: &AJUDA,
            titulo: "O seu dinheiro está voltando",
            blocos: &[
                frase("A devolução já foi feita, no mesmo cartão em que você pagou.", "", ""),
                dados(&[("Valor", &reais(valor))]),
                frase("O dia em que ela aparece depende do banco do cartão. Costuma levar alguns dias, e pode vir só na fatura seguinte.", "", ""),
                frase(if acabou { "A assinatura terminou, e nada mais é cobrado." } else { "A assinatura continua como está." }, "", ""),
                botao("Ver as cobranças", &link),
            ],
            fim: "Não apareceu depois de duas faturas? Fale com a gente pela Ajuda, dentro da Silvea.",
            leva: Some(&link),
            quem: None,
        })
    }

    pub fn da_devolucao_que_nao_passou(&self, url: &str, valor: i64) -> Carta {
        let link = format!("{url}/ajuda");
        self.monta(&Folha {
            assunto: "A sua devolução ainda não passou",
            previa: "Você não precisa fazer nada agora.",
            capa: &AJUDA,
            titulo: "A devolução ainda não passou",
            blocos: &[
                frase("Pedimos a devolução no cartão em que você pagou, e ela não passou. O dinheiro continua sendo seu, e uma pessoa da Silvea vai resolver isso com você.", "", ""),
                dados(&[("Valor", &reais(valor))]),
                frase("Você não precisa fazer nada agora, e nada mais é cobrado. Se quiser adiantar, escreva para a gente.", "", ""),
                botao("Falar com a Silvea", &link),
            ],
            fim: "Ninguém da Silvea pede senha, código nem número de cartão para devolver.",
            leva: Some(&link),
            quem: None,
        })
    }
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use time::macros::datetime;

    use super::*;

    const URL: &str = "https://horta.silvea.exemplo";
    const Q: Hora = Hora(datetime!(2027-01-14 03:00));

    #[test]
    fn a_carta_diz_o_que_houve_e_o_que_fazer_sem_susto() {
        let s = Silvea { site: "https://silvea.exemplo".into(), nome: "silvea.exemplo".into() };
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../web/public/correio");
        for (c, tem) in [
            (
                s.da_cobranca_recusada(URL, Some(123_456), Q),
                vec!["R$ 1.234,56", "continua funcionando", "/meu-plano"],
            ),
            (s.da_cobranca_recusada(URL, None, Q), vec!["14/01/2027"]),
            (
                s.do_so_para_leitura(URL, Q),
                vec!["14/01/2027", "Nada se apaga", "volta sozinho", "/meu-plano"],
            ),
            (s.da_assinatura_que_acabou(URL, Q), vec!["Nada mais é cobrado", "leve todos os seus dados"]),
            (s.do_dinheiro_que_volta(URL, 5_000, false), vec!["R$ 50,00", "continua como está"]),
            (s.do_dinheiro_que_volta(URL, 5_000, true), vec!["R$ 50,00", "nada mais é cobrado"]),
            (
                s.da_devolucao_que_nao_passou(URL, 5_000),
                vec!["R$ 50,00", "O dinheiro continua sendo seu", "/ajuda"],
            ),
        ] {
            for t in tem {
                assert!(c.texto.contains(t), "falta {t}: {}", c.texto);
            }
            assert!(c.assunto.chars().count() <= 48, "o celular corta: {}", c.assunto);
            for t in [&c.assunto, &c.texto, &c.html] {
                assert!(!t.contains(['\u{2014}', '\u{2013}', '!']) || std::ptr::eq(t, &c.html), "{t}");
            }
            let susto = ["urgente", "bloque", "imediatamente", "suspens", "última chance"];
            assert!(!susto.iter().any(|x| c.texto.to_lowercase().contains(x)), "{}", c.texto);
            for i in c.html.split("/correio/").skip(1).map(|t| t.split('"').next().unwrap()) {
                assert!(pasta.join(i).exists(), "falta {i}");
            }
        }
        assert!(!s.da_devolucao_que_nao_passou(URL, 1).texto.contains("está voltando"));
    }
}
