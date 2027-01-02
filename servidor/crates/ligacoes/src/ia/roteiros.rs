//! Pedidos prontos, para a pessoa escolher na lista do programa em vez de escrever. Cada um só aparece quando a chave
//! alcança o que ele usa.

use nucleo::{Erro, Resposta};
use serde_json::{Map, Value, json};

use super::ferramentas::dela;
use crate::aberta::{Chave, campos::le_dia};

struct Roteiro {
    nome: &'static str,
    titulo: &'static str,
    texto: &'static str,
    usa: &'static [&'static str],
    /// `{dia}` vira o dia pedido, ou o que está escrito aqui.
    sem_dia: &'static str,
    diz: &'static str,
}

const ROTEIROS: &[Roteiro] = &[
    Roteiro {
        nome: "quem_falta_confirmar",
        titulo: "Quem falta confirmar",
        texto: "A lista de quem ainda não confirmou, em ordem de hora.",
        usa: &["ver_agenda"],
        sem_dia: "amanhã",
        diz: "Veja a agenda de {dia} e liste quem ainda está como `marcado`, em ordem de hora, com o profissional pelo nome. \
Diga quantos já confirmaram. Não confirme ninguém: só a pessoa dizendo que vem confirma. No fim, pergunte por quem começar.",
    },
    Roteiro {
        nome: "fechar_o_dia",
        titulo: "Fechar o dia",
        texto: "Quem veio, quem faltou, o que entrou e o que ficou para amanhã.",
        usa: &["ver_agenda", "ver_recebimentos"],
        sem_dia: "hoje",
        diz: "Feche o dia de {dia}. Com a agenda, conte atendidos, faltas e desmarcados, e aponte horário que passou e continua sem situação. \
Com os recebimentos, some o que entrou por forma de pagamento e desconte as devoluções, em reais. Compare os atendidos com os recebimentos e liste o horário sem recebimento, sem afirmar que é dívida. \
Termine com quem falta confirmar no dia seguinte. Seja curto.",
    },
    Roteiro {
        nome: "encaixar_buracos",
        titulo: "Preencher os horários vazios",
        texto: "Os espaços vagos do dia e quem poderia vir mais cedo.",
        usa: &["ver_agenda", "ver_horarios_livres"],
        sem_dia: "amanhã",
        diz: "Olhe a agenda de {dia} e os horários livres dos tipos mais usados. Mostre os buracos de cada profissional, do maior para o menor. \
Para cada um, diga quem está marcado nos sete dias seguintes com o mesmo profissional e tipo e poderia adiantar. Não mude nada: espere eu escolher.",
    },
];

fn servem(c: &Chave) -> impl Iterator<Item = &'static Roteiro> + '_ {
    ROTEIROS.iter().filter(|r| r.usa.iter().all(|u| dela(c).any(|(f, _)| f.nome == *u)))
}

pub fn lista(c: &Chave) -> Vec<Value> {
    servem(c)
        .map(|r| {
            json!({ "name": r.nome, "title": r.titulo, "description": r.texto, "arguments": [
                { "name": "dia", "description": format!("O dia, como 2026-12-21. Em branco, {}.", r.sem_dia), "required": false }] })
        })
        .collect()
}

/// `None` quando não há roteiro com este nome para esta chave.
pub fn um(c: &Chave, nome: &str, argumentos: &Map<String, Value>) -> Resposta<Option<Value>> {
    let Some(r) = servem(c).find(|r| r.nome == nome) else { return Ok(None) };
    let dia = match argumentos.get("dia").and_then(Value::as_str).map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => le_dia(d)
            .map(|_| d.to_owned())
            .ok_or_else(|| Erro::invalido("campo_invalido", "O dia precisa ser como 2026-12-21."))?,
        None => r.sem_dia.to_owned(),
    };
    Ok(Some(json!({ "description": r.texto,
        "messages": [{ "role": "user", "content": { "type": "text", "text": r.diz.replace("{dia}", &dia) } }] })))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::ia::ferramentas::FERRAMENTAS;

    #[test]
    fn roteiro_so_usa_ferramenta_que_existe() {
        for r in ROTEIROS {
            assert!(r.usa.iter().all(|u| FERRAMENTAS.iter().any(|f| f.nome == *u)), "{}", r.nome);
            assert!(r.diz.contains("{dia}"));
        }
    }
}
