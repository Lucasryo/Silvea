//! Como a agenda volta atrás. O banco repõe as linhas; aqui ficam os nomes, os pesos, as frases e o que a
//! agenda oferece quando o lugar de antes já é de outra pessoa.

use nucleo::{
    Permissao::{EditarAgenda, EditarPaciente, EditarProntuario, GerenciarEquipe, MovimentarFila},
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes, Olhar, Opcao,
        Peso::{Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Passo, Sem},
        Tabela, Tipo,
    },
};
use serde_json::{Map, Value, json};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    series::{Perto, mais_perto},
    tipos::Dia,
};

const FILA: &[nucleo::Permissao] = &[MovimentarFila, EditarAgenda];
const EDITA: &[nucleo::Permissao] = &[EditarAgenda];
const CUIDA: &[nucleo::Permissao] = &[GerenciarEquipe];
/// O que costuma nascer com a chegada e com o atendimento, em outras áreas.
const DINHEIRO: &[&str] = &["caixa.lancou", "caixa.confirmou", "caixa.recebeu", "producao.lancou"];
const DA_CHEGADA: &[&str] =
    &["caixa.lancou", "caixa.confirmou", "caixa.recebeu", "producao.lancou", "compromisso.chamou"];

const ACOES: &[Acao] = &[
    Acao::nova("compromisso", "marcou", "Horário marcado", Leve, EDITA),
    Acao::nova("compromisso", "mudou_de_lugar", "Horário mudado de lugar", Leve, EDITA),
    Acao::nova("compromisso", "mudou_o_tipo", "Tipo de atendimento trocado", Leve, EDITA),
    Acao::nova("compromisso", "mudou_o_convenio", "Convênio trocado", Leve, EDITA),
    Acao::nova("compromisso", "mudou_o_jeito", "Por vídeo ou na clínica", Leve, EDITA),
    Acao::nova("compromisso", "mudou_a_nota", "Nota do horário", Leve, EDITA),
    Acao::nova("compromisso", "confirmou", "Confirmação", Leve, FILA),
    Acao::nova("compromisso", "chegou", "Chegada", Leve, FILA).junto(DA_CHEGADA),
    Acao::nova("compromisso", "avisou_atraso", "Aviso de atraso", Leve, FILA),
    Acao::nova("compromisso", "comecou", "Entrada no atendimento", Leve, FILA),
    Acao::nova("compromisso", "finalizou", "Atendimento finalizado", Motivo, FILA).junto(DINHEIRO),
    Acao::nova("compromisso", "faltou", "Falta", Leve, FILA),
    Acao::nova("compromisso", "cancelou", "Cancelamento", Motivo, EDITA),
    Acao::nova("compromisso", "reabriu", "Horário reaberto", Leve, EDITA),
    Acao::nova("compromisso", "voltou", "Passo atrás", Leve, FILA),
    Acao::nova("compromisso", "chamou", "Chamada", Leve, FILA).fica(&["Quem já ouviu a chamada já ouviu."]),
    Acao::nova("compromisso", "tirou_da_tela", "Chamada tirada da televisão", Leve, FILA),
    Acao::nova("compromisso", "trocou", "Troca de lugar entre dois", Leve, EDITA),
    Acao::nova("compromisso", "pediu_retorno", "Prazo de retorno", Leve, &[EditarAgenda, EditarProntuario]),
    Acao::nova(
        "compromisso",
        "dispensou_retorno",
        "Retorno dispensado",
        Leve,
        &[EditarAgenda, EditarProntuario],
    ),
    Acao::nova("compromisso", "marcou_pelo_link", "Horário marcado pelo paciente", Motivo, EDITA)
        .fica(&["O paciente viu a confirmação no celular. Avise que o horário não vale mais."]),
    Acao::nova("serie", "marcou", "Série marcada", Motivo, EDITA),
    Acao::nova("serie", "mudou", "Série mudada", Leve, EDITA),
    Acao::nova("serie", "cancelou", "Série cancelada", Motivo, EDITA),
    Acao::nova("bloqueio", "bloqueou", "Bloqueio", Leve, EDITA),
    Acao::nova("bloqueio", "tirou_o_bloqueio", "Bloqueio tirado", Leve, EDITA),
    Acao::nova("espera", "entrou_na_espera", "Entrada na lista de espera", Leve, EDITA),
    Acao::nova("espera", "mudou_a_espera", "Preferência da espera mudada", Leve, EDITA),
    Acao::nova("confirmacao", "pediu", "Pedido de confirmação", Leve, FILA)
        .fica(&["Se a mensagem já saiu, a pessoa já leu."]),
    Acao::nova("vaga", "pegou", "Vaga com dono", Leve, EDITA),
    Acao::nova("vaga", "soltou", "Vaga sem dono", Leve, EDITA),
    Acao::nova("vaga", "fechou", "Vaga fechada", Leve, EDITA),
    Acao::nova("vaga", "chamou", "Chamado para a vaga", Leve, EDITA)
        .fica(&["Quem já foi avisado continua sabendo da vaga."]),
    Acao::nova("vaga", "respondeu", "Resposta do chamado", Leve, EDITA),
    Acao::nova("espera", "saiu_da_espera", "Saída da lista de espera", Leve, EDITA),
    Acao::nova("paciente", "criou", "Paciente cadastrado", Motivo, &[EditarPaciente]),
    Acao::nova("paciente", "mudou", "Cadastro do paciente", Leve, &[EditarPaciente]),
    Acao::nova("sala", "criou", "Sala criada", Leve, CUIDA),
    Acao::nova("sala", "mudou", "Sala mudada", Leve, CUIDA),
    Acao::nova("equipamento", "criou", "Equipamento criado", Leve, CUIDA),
    Acao::nova("equipamento", "mudou", "Equipamento mudado", Leve, CUIDA),
    Acao::nova("tipo", "criou", "Tipo de atendimento criado", Leve, CUIDA),
    Acao::nova("tipo", "mudou", "Tipo de atendimento mudado", Leve, CUIDA),
    Acao::nova("motivo", "criou", "Motivo criado", Leve, CUIDA),
    Acao::nova("motivo", "mudou", "Motivo mudado", Leve, CUIDA),
];

pub const SITUACOES: Tipo = Tipo::Palavra(&[
    ("marcado", "marcado"),
    ("confirmado", "confirmado"),
    ("chegou", "chegou"),
    ("atendimento", "em atendimento"),
    ("finalizado", "finalizado"),
    ("faltou", "faltou"),
    ("cancelado", "cancelado"),
]);

const NOME: (&str, &str, Tipo) = ("nome", "o nome", Tipo::Texto);
const ORDEM: (&str, &str, Tipo) = ("ordem", "a ordem", Tipo::Texto);

const TABELAS: &[Tabela] = &[
    Tabela::nova(
        "compromissos",
        "o horário",
        &[
            ("paciente_id", "o paciente", Tipo::Nome),
            ("profissional_id", "quem atende", Tipo::Nome),
            ("sala_id", "a sala", Tipo::Nome),
            ("tipo_id", "o tipo", Tipo::Nome),
            ("convenio_id", "o convênio", Tipo::Nome),
            ("particular", "ser particular desta vez", Tipo::SimNao),
            ("equipamento_id", "o equipamento", Tipo::Nome),
            ("inicio", "o começo", Tipo::Quando),
            ("fim", "o fim", Tipo::Quando),
            ("situacao", "a situação", SITUACOES),
            ("encaixe", "o encaixe", Tipo::SimNao),
            ("nota", "a nota", Tipo::Texto),
            ("por_video", "ser por vídeo", Tipo::SimNao),
            ("chegou_em", "a hora da chegada", Tipo::Calado),
            ("comecou_em", "a hora do começo", Tipo::Calado),
            ("terminou_em", "a hora do fim", Tipo::Calado),
            ("motivo", "o motivo", Tipo::Calado),
            ("motivo_id", "o motivo", Tipo::Calado),
            ("senha", "a senha", Tipo::Calado),
            ("atraso_min", "o aviso de atraso", Tipo::Texto),
            ("retorno_em", "o prazo de retorno", Tipo::Dia),
            ("retorno_dispensado", "a dispensa do retorno", Tipo::Texto),
            ("cancelado_em", "a hora em que desmarcou", Tipo::Calado),
            ("pelo_atendimento", "a consulta sem horário marcado", Tipo::Calado),
        ],
    )
    .frase(do_horario)
    .lugar(&["inicio", "fim", "profissional_id", "sala_id"]),
    Tabela::nova("series", "a série", &[NOME]),
    Tabela::nova("chamadas", "a chamada na televisão", &[]),
    Tabela::nova(
        "bloqueios",
        "o bloqueio",
        &[
            ("inicio", "o começo", Tipo::Quando),
            ("fim", "o fim", Tipo::Quando),
            ("motivo", "o motivo", Tipo::Texto),
        ],
    )
    .frase(do_bloqueio),
    Tabela::nova(
        "espera",
        "o lugar na lista de espera",
        &[
            (
                "situacao",
                "a situação",
                Tipo::Palavra(&[("esperando", "esperando"), ("marcado", "já marcou"), ("desistiu", "saiu")]),
            ),
            ("compromisso_id", "", Tipo::Calado),
            ("profissional_id", "com quem", Tipo::Nome),
            ("preferencia", "o recado", Tipo::Texto),
            ("dias", "os dias", Tipo::Calado),
            ("periodos", "o período", Tipo::Calado),
            ("aviso_min", "o aviso", Tipo::Calado),
        ],
    )
    .frase(da_espera),
    Tabela::nova("pedidos_confirmacao", "o pedido de confirmação", &[]).frase(do_pedido),
    Tabela::nova("vagas_abertas", "a vaga", &[]).frase(da_vaga),
    Tabela::nova("vaga_chamados", "o chamado", &[]).frase(do_chamado),
    Tabela::nova(
        "pacientes",
        "o cadastro",
        &[
            NOME,
            ("nome_social", "o nome social", Tipo::Texto),
            ("nascimento", "o nascimento", Tipo::Dia),
            ("cpf", "o CPF", Tipo::Texto),
            ("telefone", "o telefone", Tipo::Texto),
            ("email", "o e-mail", Tipo::Texto),
            ("convenio", "o convênio", Tipo::Texto),
            ("convenio_id", "", Tipo::Calado),
            ("convenio_validade", "a validade do convênio", Tipo::Dia),
        ],
    )
    .frase(do_paciente),
    Tabela::nova("salas", "a sala", &[NOME, ORDEM, ("ativa", "em uso", Tipo::SimNao)]),
    Tabela::nova("equipamentos", "o equipamento", &[NOME, ORDEM, ("ativo", "em uso", Tipo::SimNao)]),
    Tabela::nova("motivos", "o motivo", &[NOME, ORDEM, ("ativo", "em uso", Tipo::SimNao)]),
    Tabela::nova(
        "tipos_atendimento",
        "o tipo de atendimento",
        &[
            NOME,
            ORDEM,
            ("ativo", "em uso", Tipo::SimNao),
            ("duracao_min", "os minutos", Tipo::Texto),
            ("cor", "a cor", Tipo::Texto),
            ("preparo", "o preparo", Tipo::Texto),
            ("preco", "o preço", Tipo::Reais),
            ("retorno_dias", "os dias para voltar", Tipo::Texto),
            ("online", "pelo link do paciente", Tipo::SimNao),
            ("por_video", "por vídeo", Tipo::SimNao),
            ("especialidade", "a especialidade", Tipo::Texto),
            ("procedimento_id", "o serviço que o convênio paga", Tipo::Nome),
            ("fora_do_convenio", "o que o convênio não paga", Tipo::SimNao),
        ],
    ),
    Tabela::nova(
        "profissional_tipos",
        "o tipo de quem atende",
        &[("duracao_min", "os minutos", Tipo::Texto), ("preco", "o preço", Tipo::Reais)],
    )
    .frase(de_quem_atende),
    Tabela::nova(
        "profissionais",
        "o profissional",
        &[
            NOME,
            ("area", "a área", Tipo::Texto),
            ("encaixes_dia", "o limite de encaixes por dia", Tipo::Texto),
            ("usuario_id", "a conta", Tipo::Nome),
            ("dona", "", Tipo::Calado),
        ],
    ),
    Tabela::nova("expedientes", "o expediente", &[]),
];

fn do_horario(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("paciente_id")).unwrap_or("o paciente");
    if l.nasceu {
        return Some(format!("O horário de {quem} em {} sai da agenda.", n.hora(l.v("inicio"))?));
    }
    if l.sumiu {
        return Some(format!(
            "O horário de {quem} em {} volta para a agenda.",
            n.hora(l.antes.get("inicio"))?
        ));
    }
    let mut partes = vec![];
    if l.mudou("situacao") {
        partes.push(format!(
            "{quem} volta de {} para {}",
            n.escreve(SITUACOES, l.depois.get("situacao")),
            n.escreve(SITUACOES, l.antes.get("situacao"))
        ));
    }
    if l.mudou("inicio") || l.mudou("profissional_id") {
        let inicio = l.antes.get("inicio").or_else(|| l.atual.as_ref()?.get("inicio"));
        let com = l.antes.get("profissional_id").or_else(|| l.atual.as_ref()?.get("profissional_id"));
        partes.push(format!(
            "o horário de {quem} volta para {}, com {}",
            n.hora(inicio)?,
            n.nome(com).unwrap_or("a mesma pessoa")
        ));
    } else if l.mudou("fim") {
        partes.push(format!("o horário de {quem} volta à duração de antes"));
    }
    for (coluna, rotulo) in [
        ("sala_id", "a sala"),
        ("tipo_id", "o tipo"),
        ("convenio_id", "o convênio"),
        ("equipamento_id", "o equipamento"),
    ] {
        if l.mudou(coluna) {
            partes.push(format!(
                "{rotulo} de {quem} volta de {} para {}",
                n.escreve(Tipo::Nome, l.depois.get(coluna)),
                n.escreve(Tipo::Nome, l.antes.get(coluna))
            ));
        }
    }
    if partes.is_empty() {
        return None;
    }
    let t = partes.join(", ");
    let mut c = t.chars();
    Some(format!("{}{}.", c.next()?.to_uppercase(), c.as_str()))
}

fn do_bloqueio(l: &Linha, n: &Nomes) -> Option<String> {
    let v = if l.sumiu { &l.antes } else { &l.depois };
    let (de, motivo) = (n.hora(v.get("inicio"))?, v.get("motivo")?.as_str()?);
    if l.nasceu {
        Some(format!("O bloqueio de {de}, {motivo}, sai da agenda e o horário fica livre."))
    } else if l.sumiu {
        Some(format!("O bloqueio de {de}, {motivo}, volta para a agenda."))
    } else {
        None
    }
}

fn da_espera(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("paciente_id"))?;
    if l.nasceu {
        return Some(format!("{quem} sai da lista de espera."));
    }
    if l.mudou("situacao") {
        return (l.antes.get("situacao")?.as_str()? == "esperando")
            .then(|| format!("{quem} volta para a lista de espera, no mesmo lugar."));
    }
    Some(format!("A preferência de {quem} na espera volta a ser a de antes."))
}

fn do_pedido(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("paciente_id")).unwrap_or("esta pessoa");
    Some(format!(
        "O pedido de confirmação a {quem} sai da conta, e ela volta para a fila de quem falta pedir."
    ))
}

fn da_vaga(l: &Linha, n: &Nomes) -> Option<String> {
    let quando = n.hora(l.atual.as_ref()?.get("inicio"))?;
    if l.mudou("situacao") {
        return Some(format!("A vaga de {quando} volta para a lista."));
    }
    l.mudou("dono").then(|| format!("A vaga de {quando} volta para quem cuidava dela antes."))
}

fn do_chamado(l: &Linha, n: &Nomes) -> Option<String> {
    let quem = n.nome(l.v("paciente_id")).or_else(|| n.nome(l.atual.as_ref()?.get("paciente_id")))?;
    Some(if l.nasceu || l.mudou("chamado_em") {
        format!("{quem} sai da lista de chamados desta vaga.")
    } else {
        format!("{quem} volta a esperar resposta.")
    })
}

fn do_paciente(l: &Linha, n: &Nomes) -> Option<String> {
    if l.nasceu {
        return Some("O cadastro criado agora sai da lista de pacientes.".into());
    }
    // Trocou só quem paga. O nome e o vínculo são a mesma coisa para quem lê, e viram uma frase só.
    if !l.mudou("convenio_id") || l.antes.keys().any(|k| k != "convenio" && k != "convenio_id") {
        return None;
    }
    let atual = |c| l.atual.as_ref().and_then(|a| a.get(c));
    let nome = |de: &Map<String, Value>| {
        let texto = de.get("convenio").or_else(|| atual("convenio")).and_then(Value::as_str);
        match (texto, de.get("convenio_id").is_some_and(Value::is_string)) {
            (Some(t), true) => t.to_owned(),
            (Some(t), false) => format!("{t}, só escrito"),
            (None, _) => "particular".into(),
        }
    };
    let quem = n.nome(atual("id")).unwrap_or("o paciente");
    Some(format!("O convênio de {quem} volta de {} para {}.", nome(&l.depois), nome(&l.antes)))
}

fn de_quem_atende(l: &Linha, n: &Nomes) -> Option<String> {
    let mut partes = l.chave.split('/').map(|p| json!(p));
    let (quem, tipo) = (partes.next()?, partes.next()?);
    let (quem, tipo) =
        (n.nome(Some(&quem)).unwrap_or("A pessoa"), n.nome(Some(&tipo)).unwrap_or("este tipo"));
    Some(if l.nasceu {
        format!("{quem} deixa de atender {tipo}.")
    } else if l.sumiu {
        format!("{quem} volta a atender {tipo}.")
    } else {
        format!("O tempo e o preço de {quem} em {tipo} voltam a ser os de antes.")
    })
}

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/pacientes", Passo(&["paciente.criou"])),
    ("POST", "/pacientes/parecidas", Sem("Só procura se a pessoa já tem ficha, não grava nada.")),
    ("PATCH", "/pacientes/{id}", Passo(&["paciente.mudou"])),
    ("POST", "/agenda/compromissos", Passo(&["compromisso.marcou"])),
    (
        "PATCH",
        "/agenda/compromissos/{id}",
        Passo(&[
            "compromisso.mudou_de_lugar",
            "compromisso.mudou_o_tipo",
            "compromisso.mudou_o_convenio",
            "compromisso.mudou_o_jeito",
            "compromisso.mudou_a_nota",
        ]),
    ),
    (
        "POST",
        "/agenda/compromissos/{id}/situacao",
        Passo(&[
            "compromisso.confirmou",
            "compromisso.chegou",
            "compromisso.comecou",
            "compromisso.finalizou",
            "compromisso.faltou",
            "compromisso.cancelou",
            "compromisso.reabriu",
            "compromisso.voltou",
        ]),
    ),
    (
        "POST",
        "/agenda/compromissos/{id}/retorno",
        Passo(&["compromisso.pediu_retorno", "compromisso.dispensou_retorno"]),
    ),
    ("POST", "/agenda/trocar", Passo(&["compromisso.trocou"])),
    ("POST", "/agenda/series", Passo(&["serie.marcou"])),
    ("POST", "/agenda/series/ver", Sem("Só confere os horários, não grava nada.")),
    ("PATCH", "/agenda/series/{id}", Passo(&["serie.mudou"])),
    ("POST", "/agenda/series/{id}/cancelar", Passo(&["serie.cancelou"])),
    ("PUT", "/agenda/salas/{id}", Passo(&["sala.criou", "sala.mudou"])),
    ("PUT", "/agenda/equipamentos/{id}", Passo(&["equipamento.criou", "equipamento.mudou"])),
    ("PUT", "/agenda/tipos/{id}", Passo(&["tipo.criou", "tipo.mudou"])),
    ("PUT", "/agenda/motivos/{id}", Passo(&["motivo.criou", "motivo.mudou"])),
    ("POST", "/agenda/espera", Passo(&["espera.entrou_na_espera"])),
    ("PATCH", "/agenda/espera/{id}", Passo(&["espera.mudou_a_espera"])),
    ("POST", "/agenda/compromissos/{id}/pedido", Passo(&["confirmacao.pediu"])),
    ("POST", "/agenda/abertas/{id}", Passo(&["vaga.pegou", "vaga.soltou", "vaga.fechou"])),
    ("POST", "/agenda/abertas/{id}/chamados", Passo(&["vaga.chamou"])),
    ("PATCH", "/agenda/chamados/{id}", Passo(&["vaga.respondeu"])),
    ("DELETE", "/agenda/espera/{id}", Passo(&["espera.saiu_da_espera"])),
    ("POST", "/agenda/bloqueios", Passo(&["bloqueio.bloqueou"])),
    ("DELETE", "/agenda/bloqueios/{id}", Passo(&["bloqueio.tirou_o_bloqueio"])),
];

pub fn area() -> Area {
    Area::nova("agenda", ACOES, TABELAS, ROTAS).olha(olha).socorre(socorre)
}

fn id_de(l: &Linha) -> Option<Uuid> {
    l.chave.parse().ok()
}

#[derive(FromRow)]
struct Ponto {
    id: Uuid,
    paciente: String,
    profissional: String,
    profissional_ativo: bool,
    profissional_id: Uuid,
    tipo_id: Uuid,
    inicio: OffsetDateTime,
    dia: Dia,
    duracao_min: i32,
    dia_passou: bool,
    /// Voltaria a ser chegada, atendimento ou falta num dia que ainda não veio.
    cedo: bool,
    encerrada: bool,
    mensagens: i64,
}

/// Como os horários do plano vão ficar depois da volta, com o lugar novo que a pessoa escolheu.
async fn pontos(tx: &mut Tx, s: &Sessao, p: &Plano) -> nucleo::Resposta<Vec<Ponto>> {
    let ids: Vec<Uuid> = p.da("compromissos").filter(|l| !l.nasceu).filter_map(id_de).collect();
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let antes: Vec<_> = p
        .da("compromissos")
        .filter(|l| !l.nasceu)
        .map(|l| {
            let mut v = l.antes.clone();
            v.extend(p.lugar("compromissos", &l.chave));
            json!(v)
        })
        .collect();
    let desde = p.passos.iter().map(|p| p.quando).min().unwrap_or(OffsetDateTime::UNIX_EPOCH);
    Ok(sqlx::query_as(
        "select x.id, coalesce(q.nome_social, q.nome) as paciente, d.curto as profissional, d.ativo as profissional_ativo, \
                d.id as profissional_id, n.tipo_id, n.inicio, (n.inicio at time zone $3)::date as dia, \
                (extract(epoch from n.fim - n.inicio) / 60)::int as duracao_min, \
                (n.inicio at time zone $3)::date < (now() at time zone $3)::date as dia_passou, \
                n.situacao in ('chegou','atendimento','finalizado','faltou') \
                  and (n.inicio at time zone $3)::date > (now() at time zone $3)::date as cedo, \
                exists (select 1 from atendimentos a where a.compromisso_id = x.id and a.situacao = 'encerrado' \
                          and a.enganado_em is null) as encerrada, \
                (select count(*) from mensagens m where m.paciente_id = n.paciente_id and m.enviada_em >= $4 \
                          and m.assunto_id = x.id) as mensagens \
         from unnest($1::uuid[], $2::jsonb[]) x(id, antes) \
         left join compromissos c on c.id = x.id \
         cross join lateral jsonb_populate_record(c, x.antes) n \
         join profissionais d on d.id = n.profissional_id join pacientes q on q.id = n.paciente_id",
    )
    .bind(ids)
    .bind(antes)
    .bind(&s.clinica.fuso)
    .bind(desde)
    .fetch_all(&mut **tx)
    .await?)
}

/// Volta a ocupar a agenda, ou vai para outro lugar dela.
fn ocupa_de_novo(l: &Linha) -> bool {
    let fora = |v: Option<&serde_json::Value>| {
        v.and_then(serde_json::Value::as_str).is_some_and(|v| matches!(v, "cancelado" | "faltou"))
    };
    let volta =
        l.sumiu || (l.mudou("situacao") && fora(l.depois.get("situacao")) && !fora(l.antes.get("situacao")));
    volta || l.mudou("inicio") || l.mudou("profissional_id")
}

fn olha<'a>(tx: &'a mut Tx, s: &'a Sessao, p: &'a Plano) -> Futuro<'a, Olhar> {
    Box::pin(async move {
        let mut o = Olhar::default();
        for q in pontos(tx, s, p).await? {
            let Some(l) = p.da("compromissos").find(|l| id_de(l) == Some(q.id)) else { continue };
            let sai_do_atendimento = l.mudou("situacao")
                && l.depois
                    .get("situacao")
                    .and_then(|v| v.as_str())
                    .is_some_and(|v| matches!(v, "atendimento" | "finalizado"));
            if q.encerrada && sai_do_atendimento {
                o.barra = Some(Barra::nova(
                    format!(
                        "A evolução de {} já foi encerrada e assinada. Por lei ela não volta: escreva um complemento (adendo), \
                         ou marque como registrada no paciente errado.",
                        q.paciente
                    ),
                    Some(NoLugar::novo("Escrever um complemento", "adendo", Some(q.id))),
                ));
                return Ok(o);
            }
            if q.cedo && (l.mudou("situacao") || l.mudou("inicio")) {
                o.barra = Some(Barra::nova(
                    format!(
                        "O horário de {} é de um dia que ainda não veio. Chegada, falta e atendimento são do dia.",
                        q.paciente
                    ),
                    Some(NoLugar::novo("Ver a agenda", "ver_agenda", None)),
                ));
                return Ok(o);
            }
            if ocupa_de_novo(l) {
                if !q.profissional_ativo {
                    o.barra = Some(Barra::nova(
                        format!("{} não atende mais aqui. Marque de novo com outra pessoa.", q.profissional),
                        Some(NoLugar::novo("Marcar de novo", "marcar", Some(q.id))),
                    ));
                    return Ok(o);
                }
                // O horário de hoje que já passou ainda volta: a pessoa pode estar na recepção.
                if q.dia_passou && l.depois.get("situacao").and_then(|v| v.as_str()) != Some("faltou") {
                    o.barra = Some(Barra::nova(
                        format!("O dia do horário de {} já passou. Marque um novo.", q.paciente),
                        Some(NoLugar::novo("Marcar de novo", "marcar", Some(q.id))),
                    ));
                    return Ok(o);
                }
            }
            if q.mensagens > 0 {
                o.fica.push(format!(
                    "Já saiu mensagem para {} sobre este horário. Avise que mudou.",
                    q.paciente
                ));
            }
        }
        Ok(o)
    })
}

fn socorre<'a>(tx: &'a mut Tx, s: &'a Sessao, p: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move {
        let porque = match r.regra.as_deref() {
            Some("sem_choque_profissional") => "já tem outra pessoa",
            Some("sem_choque_sala") => "está com a sala ocupada",
            Some("sem_choque_equipamento") => "está com o equipamento em uso",
            Some("bloqueado") => "está bloqueado",
            Some("tem_compromisso") => {
                return Ok(Some(Barra::nova(
                    "Alguém foi marcado depois que o bloqueio saiu. Remarque a pessoa e tente de novo.",
                    Some(NoLugar::novo("Ver a agenda", "ver_agenda", None)),
                )));
            }
            _ if r.tabela.as_deref() == Some("pacientes") => {
                return Ok(Some(Barra::nova(
                    "Este paciente já tem história aqui, e o cadastro não pode sumir. Corrija os dados dele.",
                    Some(NoLugar::novo(
                        "Abrir o cadastro",
                        "abrir_paciente",
                        p.passos.first().and_then(|p| p.alvo_id),
                    )),
                )));
            }
            _ => return Ok(None),
        };
        // Vários de uma vez não têm um lugar só para sugerir.
        let q = pontos(tx, s, p).await?;
        let mut livres =
            q.iter().filter(|q| p.da("compromissos").any(|l| id_de(l) == Some(q.id) && ocupa_de_novo(l)));
        let (Some(q), None) = (livres.next(), livres.next()) else {
            return Ok(Some(Barra::nova(
                format!(
                    "Um dos horários de antes {porque}. Mova quem está lá, ou marque de novo o que faltar."
                ),
                Some(NoLugar::novo("Ver a agenda", "ver_agenda", None)),
            )));
        };
        let quer =
            Perto { tipo_id: q.tipo_id, duracao_min: Some(q.duracao_min), inicio: q.inicio, dia: q.dia };
        let vagas = mais_perto(tx, &s.clinica.fuso, q.profissional_id, &[quer], 6).await?.concat();
        let textos: Vec<String> = sqlx::query_scalar(
            "select to_char(x.i at time zone $2, 'DD/MM \"às\" HH24:MI') from unnest($1::timestamptz[]) with ordinality x(i, n) order by n",
        )
        .bind(vagas.iter().map(|v| v.inicio).collect::<Vec<_>>())
        .bind(&s.clinica.fuso)
        .fetch_all(&mut **tx)
        .await?;
        let (texto, acao) = if vagas.is_empty() {
            ("Escolher outro horário", "marcar")
        } else {
            ("Estes são os livres mais perto", "escolher_lugar")
        };
        let mut lugar = NoLugar::novo(texto, acao, Some(q.id));
        lugar.opcoes = vagas
            .iter()
            .zip(textos)
            .map(|(v, t)| Opcao {
                em: json!({ "compromissos": { q.id.to_string(): {
                    "inicio": v.inicio, "fim": v.fim, "profissional_id": v.profissional_id, "sala_id": v.sala_id } } }),
                texto: format!("{t}, com {}", q.profissional),
            })
            .collect();
        Ok(Some(Barra::nova(format!("O horário de {} {porque}.", q.paciente), Some(lugar))))
    })
}
