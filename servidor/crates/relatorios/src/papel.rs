//! O RDO e os relatórios em PDF. Nenhuma conta aqui: os números são os mesmos da tela, na mesma forma.

use assinatura::{Casa, papeis};
use axum::{extract::State, response::Response};
use nucleo::{
    App, Resposta,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use papel::{
    Celula, Coluna, Formato, Numero as Destaque, Par, Peca, Quadro, Relatorio, Tipo as Jeito,
    escrita::{com_semana, em_data, em_minutos, em_momento},
};
use serde_json::Value;
use time::{Date, UtcOffset, macros::format_description};

use crate::{
    anotacoes,
    forma::{Coluna as DaTela, Dia, Hora, Tabela, Tipo},
    lista::{self, Pedido},
    modelos::MODELOS,
    rdo::{self, Rdo},
};

/// Folha que ninguém vira não ajuda ninguém. Acima disto a planilha serve melhor, e o papel diz isso.
const NO_PAPEL: usize = 300;

/// O que abre o RDO, na ordem de quem lê. Entram os quatro primeiros que a pessoa pode ver.
const NO_ALTO: &[&str] = &["atendidos", "faltas", "ocupacao", "recebido", "saiu", "a_receber", "produzido"];

fn celula(t: Tipo, v: &Value) -> Celula {
    if v.is_null() {
        return Celula::Vazio;
    }
    // O total escreve "Total" na primeira coluna, seja ela do que for.
    if let Some(s) = v.as_str() {
        let dia = || Date::parse(s, format_description!("[year]-[month]-[day]")).ok();
        return dia().filter(|_| t == Tipo::Dia).map_or_else(|| s.into(), Celula::Data);
    }
    v.as_i64().map_or(Celula::Vazio, |n| em_numero(t, n))
}

fn em_numero(t: Tipo, n: i64) -> Celula {
    match t {
        Tipo::Dinheiro => Celula::Dinheiro(n),
        // Aqui são centésimos; no papel, décimos.
        Tipo::Porcento => Celula::PorCento((n + 5 * n.signum()) / 10),
        Tipo::Minutos => Celula::Texto(em_minutos(n)),
        _ => Celula::Inteiro(n),
    }
}

fn coluna(c: &DaTela) -> Coluna {
    let jeito = match c.tipo {
        Tipo::Texto => Jeito::Texto,
        Tipo::Dia | Tipo::Hora => Jeito::Quando,
        _ => Jeito::Numero,
    };
    // Na planilha a coluna é um número puro e precisa dizer a unidade. No papel sai "12 h 30".
    Coluna::nova(c.nome.trim_end_matches(", em minutos"), jeito)
}

/// `quais` escolhe as colunas; vazio são todas.
fn quadro(titulo: Option<&str>, t: &Tabela, quais: &[usize]) -> Quadro {
    let todas: Vec<usize> = (0..t.colunas.len()).collect();
    let quais = if quais.is_empty() { &todas } else { quais };
    let linha = |l: &Vec<Value>| {
        quais
            .iter()
            .filter_map(|&i| Some(celula(t.colunas.get(i)?.tipo, l.get(i).unwrap_or(&Value::Null))))
            .collect()
    };
    Quadro {
        titulo: titulo.map(Into::into),
        nota: None,
        colunas: quais.iter().filter_map(|&i| t.colunas.get(i)).map(coluna).collect(),
        linhas: t.linhas.iter().map(linha).collect(),
        total: t.total.as_ref().map(linha),
    }
}

/// "Falta: faltas divididas pelos marcados." vira nome e explicação.
fn definicao(d: &str) -> Par {
    match d.split_once(": ") {
        Some((nome, resto)) if nome.chars().count() <= 32 => {
            let mut letras = resto.chars();
            let resto = letras.next().map(|l| l.to_uppercase().chain(letras).collect::<String>());
            Par::novo(nome, resto.unwrap_or_default())
        }
        _ => Par::novo("", d),
    }
}

pub async fn relatorio(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<String>,
    Busca(b): Busca<Pedido>,
) -> Resposta<Response> {
    let mut tx = app.tx(&s).await?;
    let a = lista::acha(&app, &mut tx, &s, &id, &b, NO_PAPEL, Some("imprimiu")).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4Deitado);
    tx.commit().await?;
    let m = a.modelo;
    let mut q = quadro(None, &a.tabela, &[]);
    if a.tabela.cortada {
        q.nota = Some(format!(
            "Só as primeiras {NO_PAPEL} linhas, e o total é delas. A planilha, em Relatórios, traz tudo."
        ));
    }
    let periodo = if b.de == b.ate {
        com_semana(b.de.0)
    } else {
        format!("De {} a {}", em_data(b.de.0), em_data(b.ate.0))
    };
    let peca = Peca::Relatorio(Relatorio {
        titulo: m.nome.into(),
        periodo: Some(periodo),
        filtros: a.quem.map(|q| Par::novo("Só", q)).into_iter().collect(),
        numeros: vec![],
        quadros: vec![q],
        definicoes: m.definicoes.iter().map(|d| definicao(d)).collect(),
        por: Some(s.nome.clone()),
    });
    let nome = format!("{}-{}-a-{}", m.id, b.de.0, b.ate.0);
    Ok(papeis::resposta(casa.imprime(peca).await?, &nome))
}

pub async fn rdo(State(app): State<App>, Quem(s): Quem, Caminho(dia): Caminho<Dia>) -> Resposta<Response> {
    anotacoes::pode(&s)?;
    let mut tx = app.tx(&s).await?;
    let r = rdo::monta(&mut tx, &s, Some(dia)).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4);
    tx.commit().await?;
    let peca = Peca::Relatorio(no_papel(&r, casa.agora.offset(), &s.nome));
    Ok(papeis::resposta(casa.imprime(peca).await?, &format!("rdo-{}", dia.0)))
}

fn no_papel(r: &Rdo, fuso: UtcOffset, por: &str) -> Relatorio {
    let hora = |h: Hora| h.0.to_offset(fuso);
    let valor = |t: Tipo, n: Option<i64>| n.map_or_else(|| "sem dado".into(), |n| em_numero(t, n));
    // Dia fechado mostra o número da foto. O que mudou depois tem quadro próprio.
    let do_dia = |n: &rdo::Numero| r.mudou.iter().find(|m| m.chave == n.chave).map_or(n.dia, |m| m.era);

    let numeros = NO_ALTO
        .iter()
        .filter_map(|c| r.numeros.iter().find(|n| n.chave == *c))
        .take(4)
        .map(|n| Destaque {
            rotulo: n.nome.into(),
            valor: valor(n.tipo, do_dia(n)),
            detalhe: n.acumulado.map(|a| format!("no mês: {}", em_numero(n.tipo, a).por_escrito())),
        })
        .collect();

    let mut quadros: Vec<Quadro> = vec![];
    for n in &r.numeros {
        if quadros.last().is_none_or(|q| q.titulo.as_deref() != Some(n.grupo)) {
            quadros.push(Quadro {
                titulo: Some(n.grupo.into()),
                nota: None,
                colunas: vec![
                    Coluna { peso: 3, ..Coluna::nova("Número", Jeito::Texto) },
                    Coluna { peso: 2, ..Coluna::nova("No dia", Jeito::Numero) },
                    Coluna { peso: 2, ..Coluna::nova("No mês até aqui", Jeito::Numero) },
                    Coluna { peso: 6, ..Coluna::nova("O que é", Jeito::Texto) },
                ],
                linhas: vec![],
                total: None,
            });
        }
        if let Some(q) = quadros.last_mut() {
            q.linhas.push(vec![
                n.nome.into(),
                valor(n.tipo, do_dia(n)),
                valor(n.tipo, n.acumulado),
                n.diz.into(),
            ]);
        }
    }

    // Do relatório de atendimentos, só o que cabe em pé: o resto está nos números de cima.
    for (id, colunas) in
        [("atendimentos", &[0, 1, 2, 3, 5, 6, 7, 10][..]), ("recebido", &[]), ("producao", &[])]
    {
        let (Some(t), Some(m)) = (r.tabelas.get(id), MODELOS.iter().find(|m| m.id == id)) else { continue };
        let mut q = quadro(Some(m.nome), t, colunas);
        if !r.mudou.is_empty() {
            q.nota = Some("Como está agora, já com o que mudou depois do fechamento.".into());
        }
        quadros.push(q);
    }

    if !r.mudou.is_empty() {
        quadros.push(Quadro {
            titulo: Some("Mudou depois do fechamento".into()),
            nota: Some(
                "Os números de cima são os do fechamento. Quem mexeu, e quando, está no RDO da tela.".into(),
            ),
            colunas: vec![
                Coluna::nova("Número", Jeito::Texto),
                Coluna::nova("Quando fechou", Jeito::Numero),
                Coluna::nova("Agora", Jeito::Numero),
            ],
            linhas: r
                .mudou
                .iter()
                .map(|m| vec![m.nome.into(), valor(m.tipo, m.era), valor(m.tipo, m.agora)])
                .collect(),
            total: None,
        });
    }

    quadros.push(Quadro {
        titulo: Some("Desfeito no dia".into()),
        nota: None,
        colunas: vec![
            Coluna::nova("Hora", Jeito::Quando),
            Coluna { peso: 3, ..Coluna::nova("O que", Jeito::Texto) },
            Coluna::nova("Quem", Jeito::Texto),
            Coluna { peso: 2, ..Coluna::nova("Motivo", Jeito::Texto) },
        ],
        linhas: r
            .desfeito
            .iter()
            .map(|d| {
                let quem = d.quem.as_deref().unwrap_or("Sistema").into();
                let motivo = d.motivo.as_deref().map_or(Celula::Vazio, Into::into);
                vec![Celula::Hora(hora(d.quando).time()), (&*d.o_que).into(), quem, motivo]
            })
            .collect(),
        total: None,
    });
    if !r.anotacoes.is_empty() {
        quadros.push(Quadro {
            titulo: Some("Anotações".into()),
            nota: None,
            colunas: vec![
                Coluna::nova("Escrita em", Jeito::Quando),
                Coluna { peso: 4, ..Coluna::nova("O que aconteceu", Jeito::Texto) },
                Coluna::nova("Quem", Jeito::Texto),
            ],
            linhas: r
                .anotacoes
                .iter()
                .map(|a| vec![(&*em_momento(hora(a.criado_em))).into(), (&*a.texto).into(), (&*a.de).into()])
                .collect(),
            total: None,
        });
    }

    let estado = match r.fechado_em {
        Some(f) => format!("Fechado em {}.", em_momento(hora(f))),
        None if r.dia == r.hoje => "O dia ainda corre: os números podem mudar.".into(),
        None => "Este dia não foi fechado: os números são os de agora.".into(),
    };
    Relatorio {
        titulo: "Relatório do dia".into(),
        periodo: Some(format!("{}. {estado}", com_semana(r.dia.0))),
        filtros: vec![],
        numeros,
        quadros,
        definicoes: vec![],
        por: Some(por.into()),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_celula_do_papel_diz_o_mesmo_que_a_tela() {
        let c = |t, v| celula(t, &v).por_escrito();
        assert_eq!(c(Tipo::Porcento, json!(4000)), "40%");
        assert_eq!(c(Tipo::Porcento, json!(1429)), "14,3%");
        assert_eq!(c(Tipo::Dinheiro, json!(-1050)), papel::escrita::em_reais(-1050));
        assert_eq!(c(Tipo::Minutos, json!(750)), "12 h 30");
        assert_eq!(c(Tipo::Dia, json!("2026-12-21")), "21/12/2026");
        assert_eq!(c(Tipo::Dia, json!("Total")), "Total");
        assert_eq!(c(Tipo::Hora, json!("21/12/2026 10:20")), "21/12/2026 10:20");
        assert_eq!(c(Tipo::Numero, Value::Null), "");
    }

    #[test]
    fn a_explicacao_perde_so_o_nome() {
        let d = definicao("Falta: faltas divididas pelos marcados.");
        assert_eq!((&*d.rotulo, &*d.valor), ("Falta", "Faltas divididas pelos marcados."));
        for m in MODELOS {
            for t in m.definicoes {
                let d = definicao(t);
                assert!(!d.valor.is_empty() && !d.rotulo.contains('.'), "{t}");
            }
        }
    }
}
