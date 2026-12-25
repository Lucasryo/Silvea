//! O que uma IA pode usar. Cada ferramenta é uma rota da API aberta com um nome que um modelo escolhe certo: a
//! conferência, a regra e a resposta são as da rota, e nenhuma se escreve duas vezes.

use axum::http::Method;
use nucleo::Permissao::{self, EditarAgenda, EditarPaciente, GerenciarCampanhas};
use serde_json::{Value, json};

use crate::aberta::{
    Chave, ROTAS, Rota,
    campos::{Campo, Tipo, objeto, pode, precisa},
};

pub struct Ferramenta {
    pub nome: &'static str,
    pub titulo: &'static str,
    metodo: Method,
    caminho: &'static str,
    texto: &'static str,
    /// Tira ou troca algo que já estava lá.
    tira: bool,
    /// Chamar de novo com o mesmo dá no mesmo.
    repete: bool,
    /// Não tem volta pelo histórico: mesmo a IA que faz sozinha pede esta.
    pub sempre_pede: bool,
    /// Quem pode aprovar é quem poderia fazer.
    pub aprova: &'static [Permissao],
}

const fn le(
    nome: &'static str,
    titulo: &'static str,
    caminho: &'static str,
    texto: &'static str,
) -> Ferramenta {
    Ferramenta {
        nome,
        titulo,
        metodo: Method::GET,
        caminho,
        texto,
        tira: false,
        repete: true,
        sempre_pede: false,
        aprova: &[],
    }
}

pub const FERRAMENTAS: &[Ferramenta] = &[
    le(
        "ver_clinica",
        "Ver a clínica",
        "/aberta",
        "Nome da clínica, dia e hora de lá agora, e o que esta ligação alcança. Use primeiro, para saber que dia é hoje.",
    ),
    le(
        "ver_agenda",
        "Ver a agenda",
        "/aberta/agenda",
        "Horários marcados de um período, com a situação de cada um. `marcado` é quem ainda não confirmou. Mande `de` e `ate`; para um dia só, repita o dia nos dois.",
    ),
    le(
        "ver_horarios_livres",
        "Ver horários livres",
        "/aberta/horarios",
        "Horários que ainda dá para marcar, de um tipo de atendimento. Use sempre antes de marcar_horario. Descubra o `tipo_id` com ver_tipos_de_atendimento.",
    ),
    le(
        "ver_profissionais",
        "Ver os profissionais",
        "/aberta/profissionais",
        "Quem atende na clínica, com o id usado na agenda e os tipos de atendimento que faz.",
    ),
    le(
        "ver_tipos_de_atendimento",
        "Ver os tipos de atendimento",
        "/aberta/tipos",
        "Consulta, retorno e os outros tipos, com a duração. Só marque os que têm `marca_por_fora` verdadeiro.",
    ),
    le(
        "procurar_paciente",
        "Procurar paciente",
        "/aberta/pacientes",
        "Acha o cadastro pelo telefone ou pelo CPF. Não procura por nome. Traz só o cadastro, nunca o prontuário.",
    ),
    le(
        "ver_paciente",
        "Ver um cadastro",
        "/aberta/pacientes/{id}",
        "O cadastro de uma pessoa, pelo id que veio da agenda ou da procura. Leia antes de corrigir_cadastro, para saber a `versao`.",
    ),
    le(
        "ver_recebimentos",
        "Ver os recebimentos",
        "/aberta/recebimentos",
        "O que entrou e o que foi devolvido, por dia. O `valor` é em centavos: 25000 são R$ 250,00.",
    ),
    le(
        "ver_opinioes",
        "Ver as notas",
        "/aberta/opinioes",
        "Notas de 0 a 10 que os pacientes deram. O texto que escreveram não sai daqui.",
    ),
    Ferramenta {
        nome: "marcar_horario",
        titulo: "Marcar horário",
        metodo: Method::POST,
        caminho: "/aberta/agenda",
        texto: "Marca um atendimento num horário que veio de ver_horarios_livres. Quem já tem cadastro vai pelo id; quem não tem, por nome e telefone.",
        tira: false,
        repete: false,
        sempre_pede: false,
        aprova: &[EditarAgenda],
    },
    Ferramenta {
        nome: "confirmar_horario",
        titulo: "Confirmar horário",
        metodo: Method::POST,
        caminho: "/aberta/agenda/{id}/confirmar",
        texto: "Marca como confirmado um horário, depois que a pessoa disse que vem. Nunca confirme sem a pessoa ter dito.",
        tira: false,
        repete: true,
        sempre_pede: false,
        aprova: &[EditarAgenda],
    },
    Ferramenta {
        nome: "desmarcar_horario",
        titulo: "Desmarcar horário",
        metodo: Method::POST,
        caminho: "/aberta/agenda/{id}/desmarcar",
        texto: "Desmarca um horário que ainda não começou e abre a vaga para outra pessoa. O motivo fica na agenda.",
        tira: true,
        repete: true,
        sempre_pede: false,
        aprova: &[EditarAgenda],
    },
    Ferramenta {
        nome: "cadastrar_paciente",
        titulo: "Cadastrar paciente",
        metodo: Method::POST,
        caminho: "/aberta/pacientes",
        texto: "Cria um cadastro. Antes, procure a pessoa com procurar_paciente para não criar dois.",
        tira: false,
        repete: false,
        sempre_pede: false,
        aprova: &[EditarPaciente],
    },
    Ferramenta {
        nome: "corrigir_cadastro",
        titulo: "Corrigir cadastro",
        metodo: Method::PATCH,
        caminho: "/aberta/pacientes/{id}",
        texto: "Troca telefone, e-mail, convênio e outros dados de um cadastro. Mande só o que muda. Nulo apaga o campo.",
        tira: true,
        repete: false,
        sempre_pede: false,
        aprova: &[EditarPaciente],
    },
    Ferramenta {
        nome: "anotar_contato",
        titulo: "Anotar contato novo",
        metodo: Method::POST,
        caminho: "/aberta/contatos",
        texto: "Põe na lista de novos contatos alguém que perguntou e ainda não é paciente, com o telefone ou o e-mail e de onde veio.",
        tira: false,
        repete: false,
        sempre_pede: true,
        aprova: &[GerenciarCampanhas],
    },
];

pub const VER_PEDIDOS: &str = "ver_pedidos";
const PEDIDOS_ENTRA: &[Campo] =
    &[pode("pedido", Tipo::Inteiro, "O número de um pedido. Sem ele, vêm os 20 mais novos.")];
pub const PEDIDO: &[Campo] = &[
    precisa("pedido", Tipo::Inteiro, "O número do pedido."),
    precisa("ferramenta", Tipo::Texto(60), "O que foi pedido."),
    precisa(
        "situacao",
        Tipo::Um(&["espera", "aprovado", "recusado", "vencido", "desfeito"]),
        "`espera`: ninguém decidiu e nada mudou. `aprovado`: já valeu. `desfeito`: valeu e a clínica voltou atrás.",
    ),
    precisa("vence_em", Tipo::Hora, "Até quando espera uma resposta."),
    pode("ajustado", Tipo::SimNao, "Verdadeiro quando a clínica mudou algo antes de aprovar."),
    pode("recado", Tipo::Texto(300), "O que a pessoa escreveu ao recusar."),
    pode("id", Tipo::Id, "O id do horário ou do cadastro que nasceu ou mudou."),
];
/// Vai em toda ferramenta que pede, e não chega à rota.
pub const POR_QUE: Campo =
    pode("por_que", Tipo::Texto(300), "Uma frase para quem vai aprovar: por que você está pedindo isto.");

impl Ferramenta {
    pub fn rota(&self) -> Option<&'static Rota> {
        ROTAS.iter().find(|r| r.metodo == self.metodo && r.caminho == self.caminho)
    }
    pub fn tem_id(&self) -> bool {
        self.caminho.contains("{id}")
    }
    /// Esta chamada vira pedido, em vez de valer na hora?
    pub fn pede(&self, modo: &str) -> bool {
        self.metodo != Method::GET && (modo != "faz" || self.sempre_pede)
    }
    fn json(&self, r: &Rota, modo: &str) -> Value {
        let pede = self.pede(modo);
        let mut entra: Vec<Campo> = vec![];
        if self.tem_id() {
            entra.push(precisa("id", Tipo::Id, "O id do horário ou do cadastro."));
        }
        entra.extend_from_slice(r.busca);
        entra.extend_from_slice(r.corpo);
        let mut texto = self.texto.to_owned();
        let sai = if pede {
            entra.push(POR_QUE);
            texto.push_str(" Não vale na hora: vira um pedido, e uma pessoa da clínica aprova ou recusa. Diga isso a quem pediu.");
            objeto(PEDIDO)
        } else if r.lista {
            json!({ "type": "object", "required": ["itens", "cursor"], "properties": {
                "itens": { "type": "array", "items": objeto(r.sai) },
                "cursor": { "type": ["string", "null"], "description": "Nulo é o fim da lista." } } })
        } else {
            objeto(r.sai)
        };
        let mut v = json!({ "name": self.nome, "title": self.titulo, "description": texto, "inputSchema": objeto(&entra), "outputSchema": sai,
            "annotations": { "title": self.titulo, "readOnlyHint": self.metodo == Method::GET, "destructiveHint": self.tira,
                "idempotentHint": self.repete, "openWorldHint": false } });
        troca_caminhos(&mut v);
        v
    }
}

/// Os textos dos campos falam de rota, e a IA só conhece ferramenta.
fn troca_caminhos(v: &mut Value) {
    match v {
        Value::String(t) if t.contains("`/aberta/") => {
            for f in FERRAMENTAS.iter().filter(|f| f.metodo == Method::GET) {
                *t = t.replace(&format!("`{}`", f.caminho), f.nome);
            }
        }
        Value::Object(o) => o.values_mut().for_each(troca_caminhos),
        Value::Array(l) => l.iter_mut().for_each(troca_caminhos),
        _ => {}
    }
}

/// As que esta chave alcança, no modo dela, sempre na mesma ordem.
pub fn dela(c: &Chave) -> impl Iterator<Item = (&'static Ferramenta, &'static Rota)> + '_ {
    let modo = c.modo.as_deref().unwrap_or("le");
    FERRAMENTAS.iter().filter_map(|f| Some((f, f.rota()?))).filter(move |(f, r)| {
        (f.metodo == Method::GET || modo != "le") && r.alcance.is_none_or(|a| c.pode(a))
    })
}

pub fn lista(c: &Chave) -> Vec<Value> {
    let modo = c.modo.as_deref().unwrap_or("le");
    let mut l: Vec<Value> = dela(c).map(|(f, r)| f.json(r, modo)).collect();
    if dela(c).any(|(f, _)| f.pede(modo)) {
        let saida = json!({ "type": "object", "required": ["itens"], "properties": { "itens": { "type": "array", "items": objeto(PEDIDO) } } });
        l.push(json!({ "name": VER_PEDIDOS, "title": "Ver o andamento dos pedidos",
            "description": "Diz se a clínica já aprovou ou recusou o que você pediu, com o recado de quem decidiu. Não insista: pergunte de novo só quando a pessoa quiser saber.",
            "inputSchema": objeto(PEDIDOS_ENTRA), "outputSchema": saida,
            "annotations": { "title": "Ver o andamento dos pedidos", "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false } }));
    }
    l
}

pub fn entrada_dos_pedidos() -> &'static [Campo] {
    PEDIDOS_ENTRA
}

#[cfg(test)]
mod testes {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn chave(modo: &str, alcance: &[&str]) -> Chave {
        Chave {
            id: uuid::Uuid::nil(),
            nome: "IA".into(),
            criada_por: uuid::Uuid::nil(),
            alcance: alcance.iter().map(|a| (*a).to_owned()).collect(),
            expira_em: time::OffsetDateTime::UNIX_EPOCH,
            restam: None,
            modo: Some(modo.into()),
        }
    }

    /// Rota nova na API aberta pede uma ferramenta, ou a IA fica sem ela sem ninguém saber.
    #[test]
    fn toda_rota_da_api_e_uma_ferramenta() {
        assert_eq!(FERRAMENTAS.len(), ROTAS.len());
        for f in FERRAMENTAS {
            let r = f.rota().unwrap();
            assert_eq!(r.grava(), !f.aprova.is_empty(), "{}", f.nome);
            assert!(!r.corpo.iter().any(|c| c.nome == POR_QUE.nome || (f.tem_id() && c.nome == "id")));
            assert!(f.nome.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'), "{}", f.nome);
            assert!(!f.texto.contains(['\u{2014}', '!']));
        }
        for r in ROTAS {
            assert!(
                FERRAMENTAS.iter().any(|f| f.metodo == r.metodo && f.caminho == r.caminho),
                "{}",
                r.caminho
            );
        }
    }

    #[test]
    fn so_aparece_o_que_a_chave_deixa() {
        let nomes =
            |c: &Chave| lista(c).iter().map(|f| f["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
        let tudo: Vec<_> = crate::chaves::ALCANCES.iter().map(|a| a.0).collect();
        assert_eq!(nomes(&chave("pede", &tudo)).len(), FERRAMENTAS.len() + 1);
        assert!(!nomes(&chave("le", &tudo)).contains(&"marcar_horario".to_owned()));
        assert_eq!(nomes(&chave("pede", &["opinioes.ler"])), ["ver_clinica", "ver_opinioes"]);
        assert!(!nomes(&chave("faz", &["agenda.marcar"])).contains(&VER_PEDIDOS.to_owned()));
        assert!(nomes(&chave("faz", &["contatos.gravar"])).contains(&VER_PEDIDOS.to_owned()));
    }

    #[test]
    fn a_ia_nunca_le_nome_de_rota() {
        let tudo: Vec<_> = crate::chaves::ALCANCES.iter().map(|a| a.0).collect();
        for modo in ["pede", "faz"] {
            let t = serde_json::to_string(&lista(&chave(modo, &tudo))).unwrap();
            assert!(!t.contains("/aberta") && !t.contains("{id}"), "{t}");
        }
    }
}
