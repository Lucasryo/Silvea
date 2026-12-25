//! Como cada ação daqui volta. A imagem não se apaga nunca: o que se desfaz é de quem ela é, o que se pediu e o que se
//! mediu em cima. Nenhuma frase diz qual exame é, nem o que ele mostra.

use nucleo::{
    Permissao::{self, EditarPaciente, EditarProntuario, GerenciarLigacoes},
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes, Olhar,
        Peso::{Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Passo, Rapida, Sem},
        Tabela,
    },
};
use serde_json::Value;

const ESCREVE: &[Permissao] = &[EditarProntuario];
const LIGA: &[Permissao] = &[EditarProntuario, EditarPaciente];
const GERE: &[Permissao] = &[GerenciarLigacoes];
const PONTE: &str = "A Ponte recebe a mudança em até meio minuto.";

const ACOES: &[Acao] = &[
    Acao::nova("imagem", "ligou", "Exame de imagem com dono", Leve, LIGA),
    Acao::nova("imagem", "trocou", "Exame de imagem trocado de ficha", Motivo, ESCREVE),
    Acao::nova("imagem", "soltou", "Exame de imagem sem dono de novo", Leve, ESCREVE),
    Acao::nova("imagem", "tirou", "Exame de imagem tirado", Leve, ESCREVE),
    Acao::nova("imagem", "mediu", "Medida na imagem", Leve, ESCREVE),
    Acao::nova("imagem", "mudou_medida", "Medida renomeada", Leve, ESCREVE),
    Acao::nova("imagem", "apagou_medida", "Medida apagada", Leve, ESCREVE),
    Acao::nova("paciente", "pediu_imagem", "Exame de imagem pedido", Leve, ESCREVE)
        .fica(&["Se o aparelho já leu a lista, o nome ainda pode aparecer nele."]),
    Acao::nova("paciente", "cancelou_pedido_de_imagem", "Pedido de imagem cancelado", Leve, ESCREVE),
    Acao::nova("aparelho_de_imagem", "cadastrou", "Aparelho cadastrado", Leve, GERE).fica(&[PONTE]),
    Acao::nova("aparelho_de_imagem", "aceitou", "Aparelho aceito", Leve, GERE)
        .fica(&["As imagens que ele já mandou.", PONTE]),
    Acao::nova("aparelho_de_imagem", "recusou", "Aparelho recusado", Leve, GERE).fica(&[PONTE]),
    Acao::nova("aparelho_de_imagem", "mudou", "Aparelho mudado", Leve, GERE).fica(&[PONTE]),
    Acao::nova("aparelho_de_imagem", "tirou", "Aparelho tirado", Leve, GERE).fica(&[PONTE]),
    Acao::nova("pacs", "guardou", "PACS guardado", Leve, GERE).fica(&[PONTE]),
    Acao::nova("pacs", "tirou", "PACS tirado", Leve, GERE).fica(&[PONTE]),
    Acao::nova("pasta", "guardou", "Pasta vigiada guardada", Leve, GERE).fica(&[PONTE]),
    Acao::nova("pasta", "tirou", "Pasta vigiada tirada", Leve, GERE).fica(&[PONTE]),
    Acao::nova("ponte", "ajustou", "Ajustes da Ponte", Leve, GERE).fica(&[PONTE]),
];

const TABELAS: &[Tabela] = &[
    Tabela::nova("estudos", "o exame de imagem", &[]).frase(do_estudo),
    Tabela::nova("estudo_marcas", "a medida", &[]).frase(da_marca),
    Tabela::nova("imagem_pedidos", "o pedido de imagem", &[]).frase(do_pedido),
    Tabela::nova("imagem_aparelhos", "o aparelho", &[]).frase(do_aparelho),
    Tabela::nova("imagem_pacs", "o PACS", &[]).frase(do_pacs),
    Tabela::nova("imagem_pastas", "a pasta", &[]).frase(da_pasta),
    Tabela::nova("imagem_ajustes", "os ajustes da Ponte", &[]).frase(dos_ajustes),
];

fn do_estudo(l: &Linha, n: &Nomes) -> Option<String> {
    let era = l.antes.get("paciente_id");
    Some(if l.mudou("tirado_em") {
        if era.is_some_and(|v| !v.is_null()) {
            "O exame volta para a ficha."
        } else {
            "O exame volta a esperar um dono."
        }
        .into()
    } else if l.mudou("paciente_id") {
        match n.nome(era) {
            Some(p) => format!("O exame volta para {p}."),
            None if era.is_some_and(|v| !v.is_null()) => "O exame volta para a ficha de antes.".into(),
            None => "O exame volta a esperar em Chegou sem dono.".into(),
        }
    } else {
        "O exame volta a ser como era.".into()
    })
}
fn da_marca(l: &Linha, _: &Nomes) -> Option<String> {
    Some(
        if l.nasceu {
            "A medida sai da imagem."
        } else if l.sumiu || l.antes.get("apagada_em").is_some_and(Value::is_null) && l.mudou("apagada_em") {
            "A medida volta para a imagem."
        } else {
            "A medida volta a ter o nome de antes."
        }
        .into(),
    )
}
fn do_pedido(l: &Linha, _: &Nomes) -> Option<String> {
    Some(
        if l.nasceu {
            "O pedido de imagem deixa de existir e sai da lista do aparelho."
        } else if l.mudou("cancelado_em") {
            "O pedido de imagem volta a valer e à lista do aparelho."
        } else {
            "O pedido de imagem volta a ser como era."
        }
        .into(),
    )
}
fn da_lista(l: &Linha, coisa: &str) -> Option<String> {
    let nome = l.t("nome").or(l.antes.get("nome").and_then(Value::as_str)).unwrap_or("");
    let qual = if nome.is_empty() { coisa.to_owned() } else { format!("{coisa} {nome}") };
    Some(if l.nasceu {
        format!("{qual} sai da lista.")
    } else if l.sumiu {
        format!("{qual} volta para a lista.")
    } else {
        format!("{qual} volta a ser como era.")
    })
}
fn do_aparelho(l: &Linha, _: &Nomes) -> Option<String> {
    match l.antes.get("situacao").and_then(Value::as_str) {
        Some("esperando") if l.mudou("situacao") && !l.nasceu && !l.sumiu => {
            Some("O aparelho volta a esperar um sim.".into())
        }
        Some("aceito") if l.mudou("situacao") && !l.nasceu && !l.sumiu => {
            Some("O aparelho volta a ser aceito.".into())
        }
        _ => da_lista(l, "O aparelho"),
    }
}
fn do_pacs(l: &Linha, _: &Nomes) -> Option<String> {
    da_lista(l, "O PACS")
}
fn da_pasta(l: &Linha, _: &Nomes) -> Option<String> {
    da_lista(l, "A pasta")
}
fn dos_ajustes(_: &Linha, _: &Nomes) -> Option<String> {
    Some("Os ajustes da Ponte voltam a ser os de antes.".into())
}

const DA_PONTE: &str = "É o programa da clínica falando, sem ninguém da equipe no pedido.";
const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/ponte/parear", Sem("Corte a Ponte na tela Ligar aparelhos.")),
    ("POST", "/ponte/batida", Rapida(DA_PONTE)),
    ("POST", "/ponte/pedidos/{id}", Rapida(DA_PONTE)),
    (
        "PUT",
        "/ponte/instancias/{sha256}",
        Sem("O exame que chega pode mudar de dono ou sair da ficha, na própria tela."),
    ),
    ("POST", "/imagens/estudos/{id}/ligar", Passo(&["imagem.ligou", "imagem.trocou"])),
    ("POST", "/imagens/estudos/{id}/soltar", Passo(&["imagem.soltou"])),
    ("POST", "/imagens/estudos/{id}/tirar", Passo(&["imagem.tirou"])),
    ("POST", "/imagens/estudos/{id}/marcas", Passo(&["imagem.mediu"])),
    ("PATCH", "/imagens/marcas/{id}", Passo(&["imagem.mudou_medida"])),
    ("DELETE", "/imagens/marcas/{id}", Passo(&["imagem.apagou_medida"])),
    ("POST", "/pacientes/{id}/imagens/pedidos", Passo(&["paciente.pediu_imagem"])),
    ("POST", "/imagens/pedidos/{id}/cancelar", Passo(&["paciente.cancelou_pedido_de_imagem"])),
    ("POST", "/imagens/pontes/codigo", Sem("O código vale dez minutos e uma vez só.")),
    ("POST", "/imagens/pontes/{id}/cortar", Sem("Chave cortada não volta. Pareie de novo com outro código.")),
    ("PATCH", "/imagens/ajustes", Passo(&["ponte.ajustou"])),
    ("POST", "/imagens/aparelhos", Passo(&["aparelho_de_imagem.cadastrou"])),
    (
        "PATCH",
        "/imagens/aparelhos/{id}",
        Passo(&["aparelho_de_imagem.aceitou", "aparelho_de_imagem.recusou", "aparelho_de_imagem.mudou"]),
    ),
    ("DELETE", "/imagens/aparelhos/{id}", Passo(&["aparelho_de_imagem.tirou"])),
    ("PUT", "/imagens/pacs/{id}", Passo(&["pacs.guardou"])),
    ("DELETE", "/imagens/pacs/{id}", Passo(&["pacs.tirou"])),
    ("PUT", "/imagens/pastas/{id}", Passo(&["pasta.guardou"])),
    ("DELETE", "/imagens/pastas/{id}", Passo(&["pasta.tirou"])),
    ("POST", "/imagens/testar", Sem("Só prova. Não muda nada.")),
];

#[must_use]
pub fn area() -> Area {
    Area::nova("imagens", ACOES, TABELAS, ROTAS).olha(olha).socorre(socorre)
}

/// A medida é de quem mediu, também na volta.
fn olha<'a>(_: &'a mut Tx, s: &'a Sessao, p: &'a Plano) -> Futuro<'a, Olhar> {
    Box::pin(async move {
        let eu = s.usuario.to_string();
        let de_outro = p.da("estudo_marcas").any(|l| l.t("feita_por") != Some(&eu));
        let barra = de_outro.then(|| Barra::nova("Só quem mediu volta atrás na medida.", None));
        Ok(Olhar { barra, ..Olhar::default() })
    })
}

fn socorre<'a>(_: &'a mut Tx, _: &'a Sessao, _: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move {
        let nova = |t: &str| Some(Barra::nova(t, None::<NoLugar>));
        Ok(match (r.tabela.as_deref(), r.regra.as_deref(), r.estado.as_deref()) {
            (Some("imagem_pedidos" | "estudos"), _, Some("23503")) => {
                nova("O exame deste pedido já chegou. Se ele não é desta pessoa, abra o exame e troque.")
            }
            (Some("imagem_pedidos"), _, _) => nova("O exame deste pedido já chegou."),
            (_, Some("aparelho_pelo_ae"), _) => nova("Já há outro aparelho com este nome na rede."),
            _ => None,
        })
    })
}
