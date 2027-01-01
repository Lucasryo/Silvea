//! Como equipe e módulos voltam atrás. Senha, PIN e sessão nunca entram no diário.

use nucleo::{
    Cargo, Permissao,
    Permissao::{ConfigurarModulos, GerenciarUsuarios},
    Sessao,
    banco::Tx,
    desfazer::{
        Acao, Area, Barra, Futuro, Linha, NoLugar, Nomes, Olhar,
        Peso::{Forte, Leve, Motivo},
        Plano, Recusa,
        Rota::{self, Passo, Sem},
        Tabela, Tipo, cargo,
    },
    modulos::{self, MODULOS, acha, estado},
    permissao::Permissoes,
};
use serde_json::Value;
use uuid::Uuid;

use crate::equipe::alcanca;

const PESSOAS: &[Permissao] = &[GerenciarUsuarios];
const CONFIGURA: &[Permissao] = &[ConfigurarModulos];

const ACOES: &[Acao] = &[
    Acao::nova("usuario", "criou_pessoa", "Pessoa incluída na equipe", Motivo, PESSOAS)
        .fica(&["O cadastro continua na lista, sem acesso. O que a pessoa já fez continua no nome dela."]),
    Acao::nova("usuario", "mudou_acesso", "Cargo ou acesso mudado", Forte, PESSOAS)
        .fica(&["A pessoa precisa entrar de novo."]),
    Acao::nova("usuario", "mudou_nome", "Nome da pessoa", Leve, PESSOAS),
    Acao::nova("modulo", "mudou_modulo", "Recurso ligado ou desligado", Leve, CONFIGURA)
        .fica(&["O que foi feito com o recurso ligado continua guardado."]),
];

const TABELAS: &[Tabela] = &[
    Tabela::nova(
        "usuarios",
        "a pessoa",
        &[
            ("nome", "o nome", Tipo::Texto),
            ("email", "o e-mail", Tipo::Texto),
            ("cargo", "o cargo", Tipo::Texto),
            ("permissoes_mais", "", Tipo::Calado),
            ("permissoes_menos", "", Tipo::Calado),
        ],
    )
    .frase(da_pessoa),
    Tabela::nova("modulos_clinica", "o recurso", &[]).frase(do_modulo),
    Tabela::nova(
        "clinicas",
        "a clínica",
        &[
            ("nome", "o nome", Tipo::Texto),
            ("subtitulo", "o subtítulo", Tipo::Texto),
            ("endereco", "o endereço", Tipo::Texto),
            ("cnpj", "o CNPJ", Tipo::Texto),
            ("cnes", "o CNES", Tipo::Texto),
        ],
    ),
];

fn da_pessoa(l: &Linha, _: &Nomes) -> Option<String> {
    let nome = l.v("nome").and_then(Value::as_str).unwrap_or("A pessoa").to_owned();
    if l.nasceu {
        return Some(format!("{nome} perde o acesso agora."));
    }
    if l.mudou("ativo") {
        return Some(if l.antes.get("ativo") == Some(&Value::Bool(true)) {
            format!("{nome} volta a ter acesso, com a mesma senha.")
        } else {
            format!("{nome} volta a ficar sem acesso.")
        });
    }
    if l.mudou("cargo") {
        if l.mudou("permissoes_mais") || l.mudou("permissoes_menos") {
            return Some(format!("{nome} volta ao cargo e às permissões de antes."));
        }
        let c = |v: Option<&Value>| cargo(v.and_then(Value::as_str).unwrap_or_default()).to_owned();
        return Some(format!(
            "{nome} volta de {} para {}.",
            c(l.depois.get("cargo")),
            c(l.antes.get("cargo"))
        ));
    }
    (l.mudou("permissoes_mais") || l.mudou("permissoes_menos"))
        .then(|| format!("{nome} volta às permissões de antes."))
}

fn do_modulo(l: &Linha, _: &Nomes) -> Option<String> {
    let nome = acha(&l.chave).map_or(l.chave.as_str(), |m| m.nome);
    if l.nasceu {
        return Some(format!("{nome} volta ao padrão do sistema."));
    }
    let palavra = match l.antes.get("estado").and_then(Value::as_str) {
        Some("ligado") => "ligado",
        Some("teste") => "em teste",
        Some(_) => "desligado",
        None => return Some(format!("{nome} volta a valer para as mesmas pessoas de antes.")),
    };
    Some(format!("{nome} volta a ficar {palavra}."))
}

const FATOR: &str = "Segredo não se guarda para voltar. A pessoa liga e desliga na conta dela.";

const ROTAS: &[(&str, &str, Rota)] = &[
    ("POST", "/entrar", Sem("Entrar não muda nada da clínica.")),
    ("POST", "/sair", Sem("Para voltar, entre de novo.")),
    ("PUT", "/eu/pin", Sem("Segredo não se guarda para voltar. Troque de novo.")),
    ("PUT", "/eu/senha", Sem("Segredo não se guarda para voltar. Troque de novo.")),
    ("POST", "/eu/conferir", Sem("Só destrava a tela. Não muda nada da clínica.")),
    ("POST", "/eu/prova", Sem("A pessoa só diz que é ela. Não muda nada da clínica.")),
    ("POST", "/eu/prova/esperar", Sem("Dizer o PIN de antes, ao assinar ou na conta, acaba com a espera.")),
    ("POST", "/eu/avisos/vistos", Sem("Só diz que a pessoa leu. O aviso continua na lista.")),
    ("PUT", "/modulos/{id}", Passo(&["modulo.mudou_modulo"])),
    (
        "POST",
        "/modulos/{id}/pedir",
        Sem("Só avisa a Silvea que a clínica quer usar. Nada muda até a resposta."),
    ),
    ("POST", "/equipe", Passo(&["usuario.criou_pessoa"])),
    ("PATCH", "/equipe/{id}", Passo(&["usuario.mudou_acesso", "usuario.mudou_nome"])),
    ("POST", "/acessos/encerrar", Sem("A pessoa entra de novo com a senha dela.")),
    ("POST", "/entrar/ligar", Sem(FATOR)),
    ("POST", "/entrar/chegada", Sem("Entrar não muda nada da clínica.")),
    ("POST", "/entrar/esqueci", Sem("Só manda um link para o e-mail da pessoa. Nada muda até ela usar.")),
    (
        "POST",
        "/entrar/nova-senha",
        Sem("Segredo não se guarda para voltar. Peça outro link e troque de novo."),
    ),
    ("POST", "/eu/email/codigo", Sem("Só manda o código para o e-mail da pessoa.")),
    ("POST", "/eu/email/confirmar", Sem("Diz que o e-mail é da pessoa. Mudou o e-mail, confirma o novo.")),
    ("POST", "/eu/email/link", Sem("Diz que o e-mail é da pessoa. Mudou o e-mail, confirma o novo.")),
    (
        "POST",
        "/teste/visto",
        Sem("Só diz à Silvea que o prazo do teste foi visto. Não muda nada da clínica."),
    ),
    (
        "PUT",
        "/primeiros-passos",
        Sem("São as três respostas do primeiro dia. Responda de novo quando quiser."),
    ),
    ("POST", "/primeiros-passos/visto", Sem("Só tira o cartão da tela de quem tocou.")),
    ("POST", "/cartas/parar", Sem("Só para as cartas dos primeiros dias. Os avisos da conta continuam.")),
    ("POST", "/entrar/codigo", Sem("Entrar não muda nada da clínica.")),
    ("POST", "/eu/fator", Sem(FATOR)),
    ("POST", "/eu/fator/confirmar", Sem(FATOR)),
    ("POST", "/eu/fator/desligar", Sem(FATOR)),
    ("POST", "/eu/fator/reservas", Sem("Os códigos de antes deixam de valer. Peça outros quando quiser.")),
    ("POST", "/eu/aparelhos/esquecer", Sem("O aparelho volta a ser lembrado no próximo acesso.")),
    ("POST", "/eu/aparelhos/encerrar", Sem("Para voltar naquele aparelho, entre de novo.")),
    (
        "POST",
        "/equipe/{id}/senha",
        Sem("Segredo não se guarda para voltar. Dê outra senha, ou a pessoa troca na conta dela."),
    ),
    ("POST", "/equipe/{id}/fator/zerar", Sem("A pessoa liga de novo no próximo acesso, no aparelho dela.")),
    ("PUT", "/acessos/fator", Sem("A própria tela liga e desliga a exigência, por cargo.")),
];

pub fn area() -> Area {
    Area::nova("identidade", ACOES, TABELAS, ROTAS).olha(olha).socorre(socorre)
}

/// As mesmas travas de `equipe::muda`: ninguém mexe no próprio acesso, e só gerente mexe em quem manda.
fn olha<'a>(tx: &'a mut Tx, s: &'a Sessao, p: &'a Plano) -> Futuro<'a, Olhar> {
    Box::pin(async move {
        let mut o = Olhar::default();
        for l in p.da("usuarios") {
            let acesso = l.nasceu
                || ["cargo", "ativo", "permissoes_mais", "permissoes_menos"].iter().any(|c| l.mudou(c));
            if !acesso {
                continue;
            }
            if l.chave.parse() == Ok(s.usuario) {
                o.barra = Some(Barra::nova("Peça a outra pessoa para mudar o seu acesso.", None));
                return Ok(o);
            }
            if s.cargo != Cargo::Gerencia && (manda(l, true) || manda(l, false)) {
                o.barra = Some(Barra::nova("Só a gerência muda o acesso de quem cuida da equipe.", None));
                return Ok(o);
            }
            if alcanca(s, Permissoes(pode(l, true).0 & !pode(l, false).0)).is_err() {
                o.barra = Some(Barra::nova("Só a gerência devolve um acesso que você não tem.", None));
                return Ok(o);
            }
        }
        if p.da("modulos_clinica").next().is_some() {
            o.barra = depende(tx, s.clinica.id, p).await?;
        }
        Ok(o)
    })
}

/// O cargo e as permissões, como ficam depois (`volta`) ou estão agora.
fn acesso(l: &Linha, volta: bool) -> Option<(Cargo, Permissoes)> {
    let pega = |c: &str| {
        volta
            .then(|| l.antes.get(c))
            .flatten()
            .or_else(|| l.atual.as_ref()?.get(c))
            .cloned()
            .unwrap_or(Value::Null)
    };
    let cargo: Cargo = serde_json::from_value(pega("cargo")).ok()?;
    let bits = |c| pega(c).as_i64().unwrap_or_default();
    Some((cargo, Permissoes((cargo.padrao().0 | bits("permissoes_mais")) & !bits("permissoes_menos"))))
}
fn manda(l: &Linha, volta: bool) -> bool {
    acesso(l, volta).is_none_or(|(cargo, p)| cargo == Cargo::Gerencia || p.tem(GerenciarUsuarios))
}
fn pode(l: &Linha, volta: bool) -> Permissoes {
    acesso(l, volta).map_or(Permissoes(0), |a| a.1)
}

/// Ligar de volta pede que o de baixo esteja ligado, como na própria tela de módulos.
async fn depende(tx: &mut Tx, clinica: Uuid, p: &Plano) -> nucleo::Resposta<Option<Barra>> {
    let mut ficam = modulos::le(tx, clinica).await?;
    for l in p.da("modulos_clinica") {
        if l.nasceu {
            ficam.remove(l.chave.as_str());
        } else if let (Some(a), Some(e)) =
            (ficam.get_mut(l.chave.as_str()), l.antes.get("estado").and_then(Value::as_str))
        {
            e.clone_into(&mut a.estado);
        }
    }
    Ok(MODULOS.iter().find_map(|m| {
        let baixo = m.depende.and_then(acha)?;
        let toca = p.da("modulos_clinica").any(|l| l.chave == m.id || l.chave == baixo.id);
        (toca && estado(&ficam, m) != "desligado" && estado(&ficam, baixo) == "desligado").then(|| {
            Barra::nova(
                format!("{} precisa de {} ligado.", m.nome, baixo.nome),
                Some(NoLugar::novo("Ver os recursos", "abrir_modulos", None)),
            )
        })
    }))
}

fn socorre<'a>(_: &'a mut Tx, _: &'a Sessao, _: &'a Plano, r: &'a Recusa) -> Futuro<'a, Option<Barra>> {
    Box::pin(async move {
        Ok((r.tabela.as_deref() == Some("usuarios"))
            .then(|| Barra::nova("Outra pessoa já usa este e-mail.", None::<NoLugar>)))
    })
}
