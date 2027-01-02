//! Como o dia da clínica volta atrás: estoque, recados, tarefas, passagem, mural, ajustes, regras e mensagens.

use nucleo::{
    Permissao::{ConfigurarModulos, GerenciarCampanhas, GerenciarEquipe},
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes, Olhar,
        Peso::{Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Passo, Rapida, Sem},
        Tabela, Tipo,
    },
};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    ajustes,
    frases::{Regra, frase},
    rotinas::gatilhos::{self, Voz},
};

/// Depois disto, apagar um recado para todos esconderia uma conversa que já serviu de base para alguém.
const PRAZO_DO_RECADO_MIN: i32 = 60;

const TODOS: &[nucleo::Permissao] = &[];
const EQUIPE: &[nucleo::Permissao] = &[GerenciarEquipe];
const CONFIGURA: &[nucleo::Permissao] = &[ConfigurarModulos];
const MANDA: &[nucleo::Permissao] = &[GerenciarCampanhas];

const ACOES: &[Acao] = &[
    Acao::nova("estoque", "criou", "Item de estoque criado", Leve, EQUIPE),
    Acao::nova("estoque", "mudou", "Item de estoque mudado", Leve, EQUIPE),
    Acao::nova("estoque", "entrada", "Entrada no estoque", Motivo, TODOS),
    Acao::nova("estoque", "uso", "Uso de material", Motivo, TODOS),
    Acao::nova("estoque", "perda", "Perda de material", Motivo, TODOS),
    Acao::nova("estoque", "contagem", "Contagem do estoque", Motivo, TODOS),
    Acao::nova("canal", "criou", "Canal criado", Leve, EQUIPE),
    Acao::nova("canal", "mudou", "Canal mudado", Leve, EQUIPE),
    Acao::nova("recado", "enviou", "Recado", Leve, TODOS)
        .fica(&["Fica a marca de que um recado foi apagado. Quem já leu, já leu."]),
    Acao::nova("tarefa", "criou", "Tarefa criada", Leve, TODOS),
    Acao::nova("tarefa", "fez", "Tarefa feita", Leve, TODOS),
    Acao::nova("tarefa", "reabriu", "Tarefa reaberta", Leve, TODOS),
    Acao::nova("passagem", "passou_o_dia", "Troca de turno", Leve, TODOS),
    Acao::nova("passagem", "recebeu_o_dia", "Troca de turno recebida", Motivo, TODOS),
    Acao::nova("mural", "publicou", "Aviso no mural", Leve, EQUIPE),
    Acao::nova("mural", "tirou", "Aviso tirado do mural", Leve, EQUIPE),
    Acao::nova("ajuste", "mudou", "Ajuste da clínica", Leve, CONFIGURA),
    Acao::nova("clinica", "mudou_o_horario", "Horário de funcionamento", Leve, EQUIPE),
    Acao::nova("bloqueio", "criou_feriado", "Feriado criado", Leve, EQUIPE),
    Acao::nova("bloqueio", "tirou_feriado", "Feriado tirado", Leve, EQUIPE),
    Acao::nova("regra", "criou", "Regra ou rotina criada", Leve, CONFIGURA),
    Acao::nova("regra", "mudou", "Regra ou rotina mudada", Leve, CONFIGURA)
        .fica(&["O que a regra já fez até agora não volta."]),
    Acao::nova("regra", "mudou_a_ordem", "Ordem das regras", Leve, CONFIGURA),
    Acao::nova("regra", "desfez_rotina", "O que uma rotina fez, desfeito", Leve, CONFIGURA)
        .fica(&["Volta para a fila só o que ainda está com a clínica."]),
    Acao::nova("mensagem", "criou", "Mensagem criada", Leve, MANDA),
    Acao::nova("mensagem", "aprovou", "Mensagem aprovada", Leve, MANDA),
    Acao::nova("mensagem", "mandou_por_fora", "Mensagem marcada como enviada", Leve, MANDA)
        .fica(&["Se a mensagem saiu de verdade, ela não volta. Mande outra corrigindo."]),
    Acao::nova("mensagem", "cancelou", "Mensagem cancelada", Leve, MANDA),
];

const ATIVO: (&str, &str, Tipo) = ("ativo", "em uso", Tipo::SimNao);
const NOME: (&str, &str, Tipo) = ("nome", "o nome", Tipo::Texto);

const TABELAS: &[Tabela] = &[
    Tabela::nova(
        "estoque_itens",
        "o item",
        &[
            NOME,
            ("unidade", "a unidade", Tipo::Texto),
            ("unidades", "o plural da unidade", Tipo::Texto),
            ("passo", "o fornecedor vende de", Tipo::Texto),
            ("entrega_dias", "os dias de entrega", Tipo::Texto),
            ATIVO,
        ],
    ),
    Tabela::nova("estoque_movimentos", "o movimento do estoque", &[]).frase(do_movimento),
    Tabela::nova("canais", "o canal", &[NOME]),
    Tabela::nova("canal_pessoas", "a pessoa no canal", &[]).frase(do_canal),
    Tabela::nova("recados", "o recado", &[]).frase(do_recado),
    Tabela::nova(
        "tarefas",
        "a tarefa",
        &[
            ("feita_em", "", Tipo::Calado),
            ("feita_por", "", Tipo::Calado),
            ("para", "quem faz", Tipo::Nome),
            ("para_cargo", "", Tipo::Calado),
        ],
    )
    .frase(da_tarefa),
    Tabela::nova("passagens", "a troca de turno", &[("lida_em", "", Tipo::Calado)]).frase(da_passagem),
    Tabela::nova("mural", "o aviso", &[]).frase(do_mural),
    Tabela::nova("mural_leituras", "a leitura do aviso", &[]).frase(calada),
    Tabela::nova(
        "mensagens",
        "a mensagem",
        &[
            (
                "situacao",
                "a mensagem",
                Tipo::Palavra(&[
                    ("pronta", "esperando aprovação"),
                    ("aprovada", "aprovada"),
                    ("enviada", "enviada"),
                    ("falhou", "falhou"),
                    ("cancelada", "cancelada"),
                ]),
            ),
            ("aprovada_por", "", Tipo::Calado),
            ("enviada_em", "", Tipo::Calado),
        ],
    )
    .frase(da_mensagem),
    Tabela::nova(
        "horarios_clinica",
        "o horário da clínica",
        &[("de_min", "a hora de abrir", Tipo::Minuto), ("ate_min", "a hora de fechar", Tipo::Minuto)],
    )
    .frase(do_horario),
    Tabela::nova("feriados", "o feriado", &[NOME]).frase(do_feriado),
    Tabela::nova("ajustes", "o ajuste", &[]).frase(do_ajuste).feito(ajuste_mudado),
    Tabela::nova(
        "regras",
        "a regra",
        &[
            ("ordem", "a ordem", Tipo::Texto),
            ("ligada", "ligada", Tipo::SimNao),
            ("limite", "o limite", Tipo::Texto),
        ],
    )
    .frase(da_regra)
    .feito(regra_mudada),
    Tabela::nova("rotina_feitos", "o que a rotina fez", &[]).frase(calada),
];

fn diz(v: Option<&Value>) -> &str {
    v.and_then(Value::as_str).unwrap_or_default()
}

fn calada(_: &Linha, _: &Nomes) -> Option<String> {
    Some(String::new())
}

fn do_movimento(l: &Linha, n: &Nomes) -> Option<String> {
    let q = l.v("quantidade")?.as_i64()?;
    let nome = n.nome(l.v("item_id")).unwrap_or("o item");
    l.nasceu.then(|| {
        if q < 0 {
            format!("{} de {nome} volta para o estoque, no mesmo lote.", -q)
        } else {
            format!("{q} de {nome} sai do estoque.")
        }
    })
}

fn do_canal(l: &Linha, n: &Nomes) -> Option<String> {
    let quem =
        n.nome(if l.sumiu { l.antes.get("usuario_id") } else { l.v("usuario_id") }).unwrap_or("A pessoa");
    Some(if l.sumiu { format!("{quem} volta para o canal.") } else { format!("{quem} sai do canal.") })
}

fn do_recado(l: &Linha, _: &Nomes) -> Option<String> {
    Some(
        if l.nasceu {
            "O recado some para todos do canal."
        } else {
            "O recado volta a aparecer para todos do canal."
        }
        .into(),
    )
}

fn da_tarefa(l: &Linha, _: &Nomes) -> Option<String> {
    let texto = diz(if l.sumiu { l.antes.get("texto") } else { l.v("texto") }).to_owned();
    if l.nasceu {
        return Some(format!("A tarefa \"{texto}\" some da lista."));
    }
    if l.sumiu {
        return Some(format!("A tarefa \"{texto}\" volta para a lista."));
    }
    if l.mudou("para") {
        return Some(format!("A tarefa \"{texto}\" volta para quem estava com ela."));
    }
    l.mudou("feita_em").then(|| {
        if l.antes.get("feita_em").is_none_or(Value::is_null) {
            format!("A tarefa \"{texto}\" volta a ficar por fazer.")
        } else {
            format!("A tarefa \"{texto}\" volta a ficar feita.")
        }
    })
}

fn da_passagem(l: &Linha, n: &Nomes) -> Option<String> {
    let para = n.nome(l.v("para")).unwrap_or("quem recebe");
    Some(if l.nasceu {
        format!("A troca de turno para {para} some.")
    } else {
        format!("A troca de turno volta a esperar {para} receber.")
    })
}

fn do_mural(l: &Linha, _: &Nomes) -> Option<String> {
    Some(if l.nasceu {
        format!("O aviso \"{}\" sai do mural.", diz(l.v("titulo")))
    } else {
        format!("O aviso \"{}\" volta para o mural.", diz(l.antes.get("titulo")))
    })
}

fn saiu(l: &Linha) -> bool {
    l.nasceu && l.atual.as_ref().and_then(|a| a.get("situacao")).is_some_and(|s| s == "enviada")
}

fn da_mensagem(l: &Linha, n: &Nomes) -> Option<String> {
    if saiu(l) {
        return Some(String::new());
    }
    l.nasceu.then(|| {
        format!("A mensagem para {} não sai mais.", n.nome(l.v("paciente_id")).unwrap_or("o paciente"))
    })
}

fn do_horario(l: &Linha, _: &Nomes) -> Option<String> {
    let dia = ["Domingo", "Segunda", "Terça", "Quarta", "Quinta", "Sexta", "Sábado"]
        .get(l.chave.parse::<usize>().ok()?)
        .copied()?;
    let v = |c: &str| l.antes.get(c).or_else(|| l.atual.as_ref()?.get(c)).and_then(Value::as_i64);
    if l.nasceu {
        return Some(format!("{dia}: a clínica volta a ficar fechada."));
    }
    let hora = |m: i64| format!("{:02}:{:02}", m / 60, m % 60);
    Some(format!("{dia}: volta a abrir das {} às {}.", hora(v("de_min")?), hora(v("ate_min")?)))
}

fn do_feriado(l: &Linha, _: &Nomes) -> Option<String> {
    if l.nasceu {
        Some(format!("O feriado {} sai, e o dia volta a ficar livre na agenda.", diz(l.v("nome"))))
    } else if l.sumiu {
        Some(format!("O feriado {} volta, e o dia fica fechado na agenda.", diz(l.antes.get("nome"))))
    } else {
        None
    }
}

fn do_ajuste(l: &Linha, _: &Nomes) -> Option<String> {
    let (nome, antes, depois) = ajustes::diz(&l.chave, l.antes.get("valor"), l.depois.get("valor"))?;
    Some(format!("{nome} volta de {depois} para {antes}."))
}

fn ajuste_mudado(l: &Linha, _: &Nomes) -> Option<String> {
    let (nome, antes, depois) = ajustes::diz(&l.chave, l.antes.get("valor"), l.depois.get("valor"))?;
    Some(format!("{nome}: {antes} para {depois}"))
}

/// "Desligada. Quando o paciente não confirma até 1 hora antes, avisar a recepção para ligar."
fn regra_mudada(l: &Linha, n: &Nomes) -> Option<String> {
    if l.antes.len() == 1 && l.mudou("ordem") {
        return Some("As regras trocaram de ordem".into());
    }
    let mut sai: Vec<String> = vec![];
    if l.mudou("ligada") {
        let ligou = l.v("ligada").and_then(Value::as_bool) == Some(true);
        sai.push(if ligou { "Ligada" } else { "Desligada" }.into());
    }
    let jeito = |v: Option<&Value>| match v.and_then(Value::as_str) {
        Some("sozinha") => "Faz sozinha",
        Some("prepara") => "Espera o sim",
        _ => "Só mostra",
    };
    if l.mudou("nivel") {
        sai.push(format!("{} para {}", jeito(l.antes.get("nivel")), jeito(l.depois.get("nivel"))));
    }
    if l.mudou("passos") {
        sai.push("O caminho mudou".into());
    }
    let quando = l.t("quando")?;
    sai.push(if l.t("acao") == Some(gatilhos::ACAO) {
        let voz = Voz { um: "paciente", dono: "paciente", ato: "consulta" };
        format!("Quando {}", gatilhos::acha(quando)?.quando(&voz))
    } else {
        let r = Regra {
            id: Uuid::nil(),
            quando: quando.to_owned(),
            limite: l.v("limite").and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()),
            acao: l.t("acao")?.to_owned(),
            exceto: l.t("exceto").map(str::to_owned),
            profissional: None,
            ligada: true,
        };
        frase(&r, n.nome(l.v("profissional_id"))).trim_end_matches('.').to_owned()
    });
    Some(sai.join(". "))
}

fn da_regra(l: &Linha, _: &Nomes) -> Option<String> {
    if l.nasceu {
        return Some("A regra nova deixa de existir e para de valer.".into());
    }
    let so_ordem = l.mudou("ordem") && l.antes.len() == 1;
    Some(
        if so_ordem { "As regras voltam à ordem de antes." } else { "A regra volta a ser como era antes." }
            .into(),
    )
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/estoque/itens", Passo(&["estoque.criou"])),
    ("PATCH", "/estoque/itens/{id}", Passo(&["estoque.mudou"])),
    (
        "POST",
        "/estoque/movimentos",
        Passo(&["estoque.entrada", "estoque.uso", "estoque.perda", "estoque.contagem"]),
    ),
    ("POST", "/recados/canais", Passo(&["canal.criou"])),
    ("PATCH", "/recados/canais/{id}", Passo(&["canal.mudou"])),
    (
        "POST",
        "/recados/direta",
        Rapida("Abre a conversa entre duas pessoas, sempre a mesma. Não há o que voltar."),
    ),
    ("POST", "/recados/{id}", Passo(&["recado.enviou"])),
    ("POST", "/recados/{id}/lido", Rapida("Só marca até onde a pessoa leu.")),
    ("PUT", "/recados/{id}/resposta", Sem("Tocar na mesma resposta de novo já tira.")),
    ("POST", "/tarefas", Passo(&["tarefa.criou"])),
    ("POST", "/tarefas/{id}/feita", Passo(&["tarefa.fez", "tarefa.reabriu"])),
    ("POST", "/passagem", Passo(&["passagem.passou_o_dia"])),
    ("POST", "/passagem/{id}/lida", Passo(&["passagem.recebeu_o_dia"])),
    ("POST", "/mural", Passo(&["mural.publicou"])),
    ("DELETE", "/mural/{id}", Passo(&["mural.tirou"])),
    ("POST", "/mural/{id}/lido", Rapida("Só marca que a pessoa leu.")),
    ("PUT", "/ajustes/{chave}", Passo(&["ajuste.mudou"])),
    ("PUT", "/horarios", Passo(&["clinica.mudou_o_horario"])),
    ("PUT", "/feriados/{dia}", Passo(&["bloqueio.criou_feriado"])),
    ("DELETE", "/feriados/{dia}", Passo(&["bloqueio.tirou_feriado"])),
    ("POST", "/regras", Passo(&["regra.criou"])),
    ("PUT", "/regras/ordem", Passo(&["regra.mudou_a_ordem"])),
    ("POST", "/regras/testar", Sem("Só simula, não grava nada.")),
    ("POST", "/regras/entender", Sem("Só lê a frase e desenha a regra, não grava nada.")),
    ("POST", "/regras/provar", Sem("Só faz a conta no passado, não grava nada.")),
    ("POST", "/regras/feitos/desfazer", Passo(&["regra.desfez_rotina"])),
    ("PATCH", "/regras/{id}", Passo(&["regra.mudou"])),
    ("POST", "/mensagens", Passo(&["mensagem.criou"])),
    ("POST", "/mensagens/{id}/aprovar", Passo(&["mensagem.aprovou"])),
    ("POST", "/mensagens/{id}/enviada", Passo(&["mensagem.mandou_por_fora"])),
    ("POST", "/mensagens/{id}/cancelar", Passo(&["mensagem.cancelou"])),
];

pub fn area() -> Area {
    Area::nova("operacao", ACOES, TABELAS, ROTAS).olha(olha).socorre(socorre)
}

fn olha<'a>(tx: &'a mut Tx, s: &'a Sessao, p: &'a Plano) -> Futuro<'a, Olhar> {
    Box::pin(async move {
        let mut o = Olhar::default();
        for l in p.da("mensagens").filter(|l| saiu(l)) {
            let quem = l.v("paciente_id").and_then(Value::as_str).and_then(|v| v.parse().ok());
            if p.tem("mensagem", "criou") && p.linhas.len() == 1 {
                o.barra = Some(Barra::nova(
                    "Esta mensagem já saiu, e o que saiu não volta. Mande outra corrigindo.",
                    Some(NoLugar::novo("Escrever a correção", "mensagem", quem)),
                ));
                return Ok(o);
            }
            o.fica.push("A mensagem para o paciente já saiu. Mande outra corrigindo.".into());
        }
        let recados: Vec<Uuid> = p.da("recados").filter_map(|l| l.chave.parse().ok()).collect();
        if recados.is_empty() {
            return Ok(o);
        }
        // Ninguém apaga palavra dos outros, nem a gerência.
        if p.passos.iter().any(|x| x.usuario_id != Some(s.usuario)) {
            o.barra = Some(Barra::nova("Só quem escreveu apaga o recado.", None));
            return Ok(o);
        }
        let tarde: bool = sqlx::query_scalar(
            "select coalesce(bool_or(enviado_em < now() - make_interval(mins => $2)), false) from recados where id = any($1)",
        )
        .bind(recados)
        .bind(PRAZO_DO_RECADO_MIN)
        .fetch_one(&mut **tx)
        .await?;
        if tarde && !p.refaz {
            o.barra = Some(Barra::nova(
                "Recado se apaga para todos em até uma hora. Escreva outro corrigindo.",
                Some(NoLugar::novo("Escrever a correção", "recado", None)),
            ));
        }
        Ok(o)
    })
}

fn socorre<'a>(_: &'a mut Tx, _: &'a Sessao, p: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move {
        let item = p
            .da("estoque_movimentos")
            .find_map(|l| l.v("item_id")?.as_str()?.parse().ok())
            .or_else(|| p.da("estoque_itens").find_map(|l| l.chave.parse().ok()));
        Ok(match r.regra.as_deref() {
            Some("sem_saldo") => Some(Barra::nova(
                "Parte deste material já foi usada, e não há como tirar tudo de volta. Faça uma contagem.",
                Some(NoLugar::novo("Contar o estoque", "contar", item)),
            )),
            Some("estoque_nome" | "canal_nome") => {
                Some(Barra::nova("Já existe outro com o nome de antes.", None))
            }
            _ if r.tabela.as_deref().is_some_and(|t| matches!(t, "canais" | "recados")) => Some(Barra::nova(
                "Já há conversa neste canal, e ela não pode sumir. Tire as pessoas dele.",
                Some(NoLugar::novo("Mudar o canal", "abrir_canal", p.passos.first().and_then(|p| p.alvo_id))),
            )),
            _ if p.tem("regra", "criou") => Some(Barra::nova(
                "Esta rotina já agiu, e a história dela não some. Desligue.",
                Some(NoLugar::novo("Desligar a rotina", "ver_regras", None)),
            )),
            _ if r.tabela.as_deref().is_some_and(|t| t.starts_with("estoque")) => Some(Barra::nova(
                "Este item já teve movimento, e a história dele não some. Tire de uso.",
                Some(NoLugar::novo("Tirar de uso", "abrir_item", item)),
            )),
            _ => None,
        })
    })
}
