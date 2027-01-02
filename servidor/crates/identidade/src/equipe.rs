use axum::{Json, extract::State, http::StatusCode};
use nucleo::{
    App, Cargo, Erro, Permissao, Resposta, Sessao, areas, auditoria,
    banco::Tx,
    erro::{Caminho, Corpo},
    eventos::publica,
    novo_id,
    permissao::Permissoes,
    senha,
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use nucleo::senha::exige_forte_de;

use crate::deixou;

const COLUNAS: &str = "select id, nome, email, cargo, permissoes_mais as mais, permissoes_menos as menos, ativo, \
     pin_hash is not null as tem_pin, versao, \
     exists (select 1 from profissionais p where p.usuario_id = usuarios.id and p.ativo) as atende, \
     cargo = 'Profissional' and case when exists (select from profissionais p where p.usuario_id = usuarios.id or p.dona = usuarios.id) \
         then exists (select from profissionais p left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
                      where p.usuario_id = usuarios.id and p.ativo and nullif(trim(coalesce(f.conselho, p.conselho)), '') is null) \
         else true end as sem_registro, \
     (select p.area from profissionais p where p.usuario_id = usuarios.id) as area, \
     coalesce((select c.areas from clinica_areas c where c.clinica_id = usuarios.clinica_id), '{}') as areas, \
     exists (select 1 from fatores f where f.usuario_id = usuarios.id and f.ligado_em is not null) as fator from usuarios";

#[derive(sqlx::FromRow, Clone)]
pub struct Pessoa {
    id: Uuid,
    pub nome: String,
    pub email: String,
    cargo: Cargo,
    mais: i64,
    menos: i64,
    ativo: bool,
    pub tem_pin: bool,
    /// Tem agenda ligada ao próprio acesso.
    atende: bool,
    /// Foi convidada para atender e ainda não disse o registro no conselho.
    sem_registro: bool,
    area: Option<String>,
    areas: Vec<String>,
    /// Segundo fator ligado.
    pub fator: bool,
    versao: i32,
}

impl Pessoa {
    pub fn permissoes(&self) -> Permissoes {
        self.cargo.permissoes(self.mais, self.menos, self.atende)
    }
    /// Mexe na equipe. Só a gerência faz, desfaz ou destranca quem manda.
    pub fn manda(&self) -> bool {
        self.cargo == Cargo::Gerencia || self.permissoes().tem(Permissao::GerenciarUsuarios)
    }
    fn json(&self) -> Value {
        json!({
            "id": self.id, "nome": self.nome, "email": self.email, "cargo": self.cargo,
            "permissoes": self.permissoes().nomes(),
            "mais": Permissoes(self.mais).nomes(), "menos": Permissoes(self.menos).nomes(),
            "ativo": self.ativo, "tem_pin": self.tem_pin, "atende": self.atende, "fator": self.fator, "versao": self.versao,
            "falta_registro": self.ativo && self.sem_registro && areas::falta_registro(self.area.as_deref(), None, &self.areas),
        })
    }
}

/// Ninguém dá a outra pessoa o que ela mesma não tem, nem fica com o acesso de quem pode mais. A gerência responde
/// pela casa e fica fora da regra.
pub fn alcanca(s: &Sessao, p: Permissoes) -> Resposta<()> {
    if s.cargo == Cargo::Gerencia || p.0 & !s.permissoes.0 == 0 { Ok(()) } else { Err(Erro::SemAcesso) }
}

/// Senha e segundo fator de outra pessoa: quem troca responde por ela até a próxima entrada.
pub fn cuida_do_acesso(s: &Sessao, p: &Pessoa) -> Resposta<()> {
    if s.cargo != Cargo::Gerencia && p.manda() {
        return Err(Erro::SemAcesso);
    }
    alcanca(s, p.permissoes())
}

pub async fn lista(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarUsuarios)?;
    let mut tx = app.tx(&s).await?;
    // Texto fixo, montado só com a lista de colunas acima.
    let l: Vec<Pessoa> =
        sqlx::query_as(sqlx::AssertSqlSafe(format!("{COLUNAS} order by ativo desc, nome, id limit 500")))
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": l.iter().map(Pessoa::json).collect::<Vec<_>>() })))
}

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct Colega {
    id: Uuid,
    nome: String,
    cargo: Cargo,
}

/// Quem trabalha na casa, para mandar recado, pedir tarefa e passar o dia. É de todos da equipe, e por isso só diz
/// nome e cargo, de quem ainda entra. O resto é de quem cuida dos acessos.
pub async fn colegas(State(app): State<App>, Quem(s): Quem) -> Resposta<Json<Value>> {
    let mut tx = app.tx(&s).await?;
    let itens: Vec<Colega> =
        sqlx::query_as("select id, nome, cargo from usuarios where ativo order by nome, id limit 500")
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Json(json!({ "itens": itens })))
}

pub async fn pega(tx: &mut Tx, id: Uuid) -> Resposta<Option<Pessoa>> {
    // Texto fixo, montado só com a lista de colunas acima.
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!("{COLUNAS} where id = $1 for update")))
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?)
}

/// Uma mudança de equipe por vez em cada clínica, e só de quem ainda pode. É isto que garante que a clínica não
/// fica sem gerência: só gerente tira gerente, ninguém tira a si mesma, e duas que se tiram ao mesmo tempo
/// passam uma de cada vez, com a segunda já sem sessão.
pub async fn tranca(tx: &mut Tx, s: &Sessao) -> Resposta<()> {
    sqlx::query("select pg_advisory_xact_lock(hashtextextended('equipe/' || $1::text, 0))")
        .bind(s.clinica.id)
        .execute(&mut **tx)
        .await?;
    let vale: bool = sqlx::query_scalar(
        "select exists (select 1 from sessoes where token_hash = $1 and expira_em > now())",
    )
    .bind(s.resumo_token.as_slice())
    .fetch_one(&mut **tx)
    .await?;
    if vale { Ok(()) } else { Err(Erro::SemSessao) }
}

fn nome_limpo(n: &str) -> Resposta<String> {
    let n = n.trim();
    if (2..=120).contains(&n.chars().count()) {
        Ok(n.to_owned())
    } else {
        Err(Erro::invalido("nome_invalido", "Escreva o nome da pessoa."))
    }
}

#[derive(Deserialize)]
pub struct Nova {
    id: Option<Uuid>,
    nome: String,
    email: String,
    cargo: Cargo,
    senha: String,
}

pub async fn cria(
    State(app): State<App>,
    Quem(s): Quem,
    Corpo(c): Corpo<Nova>,
) -> Resposta<(StatusCode, Json<Value>)> {
    s.exige(Permissao::GerenciarUsuarios)?;
    if c.cargo == Cargo::Gerencia && s.cargo != Cargo::Gerencia {
        return Err(Erro::SemAcesso);
    }
    alcanca(&s, c.cargo.padrao())?;
    let nome = nome_limpo(&c.nome)?;
    let email = c.email.trim().to_lowercase();
    if email.len() > 200 || email.split_once('@').is_none_or(|(a, b)| a.is_empty() || b.is_empty()) {
        return Err(Erro::invalido("email_invalido", "Este e-mail não parece certo."));
    }
    exige_forte_de(&c.senha, &[&email, &nome, &s.clinica.nome])?;
    let hash = senha::embaralha(c.senha).await?;
    let id = c.id.unwrap_or_else(novo_id);

    let mut tx = app.tx(&s).await?;
    tranca(&mut tx, &s).await?;
    let criou = sqlx::query(
        "insert into usuarios (clinica_id, id, nome, email, cargo, senha_hash) values ($1, $2, $3, $4, $5, $6) \
         on conflict do nothing",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&nome)
    .bind(&email)
    .bind(c.cargo.nome())
    .bind(hash)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    let Some(p) = pega(&mut tx, id).await? else {
        return Err(Erro::conflito("email_repetido", "Já existe uma pessoa com este e-mail."));
    };
    if criou {
        // Quem cadastra escolhe a primeira senha. No primeiro acesso a pessoa troca pela dela.
        sqlx::query("insert into senhas_provisorias (clinica_id, usuario_id, dada_por) values ($1, $2, $3)")
            .bind(s.clinica.id)
            .bind(id)
            .bind(s.usuario)
            .execute(&mut *tx)
            .await?;
        // Quem trabalhava só ganhou alguém: recepção, recados e salas passam a fazer sentido, e o menu muda.
        sqlx::query("update clinica_areas set jeito = 'equipe', versao = versao + 1 where jeito = 'sozinho'")
            .execute(&mut *tx)
            .await?;
        let detalhe = json!({ "cargo": p.cargo });
        auditoria::registra(&mut tx, &s, "criou_pessoa", "usuario", Some(id), Some(detalhe)).await?;
        if p.permissoes().tem(Permissao::VerProntuario) {
            le_prontuario(&mut tx, &s, &p).await?;
        }
        if app.correio_ligado(&mut tx).await? {
            // Ainda não se sabe se o endereço é dela: vai um aviso só, sem o nome de ninguém e sem abrir nada.
            sqlx::query(
                "insert into correio_avisos (clinica_id, tipo, usuario_id, email, chave, vale_ate) \
                 values ($1, 'equipe', $2, $3, $2::text, now() + interval '2 days') on conflict do nothing",
            )
            .bind(s.clinica.id)
            .bind(id)
            .bind(&email)
            .execute(&mut *tx)
            .await?;
        }
    } else if p.email != email || p.nome != nome || p.cargo != c.cargo {
        // Repetir o mesmo pedido devolve o mesmo resultado. Mesmo id com outra pessoa é engano.
        return Err(Erro::conflito("id_repetido", "Este cadastro já foi usado para outra pessoa."));
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(p.json())))
}

/// Quem já atende fica sabendo de toda pessoa que passa a ler prontuário.
async fn le_prontuario(tx: &mut Tx, s: &Sessao, p: &Pessoa) -> Resposta<()> {
    sqlx::query("select avisa_quem_atende($1, $2, 'novo_leitor', $2::text || ' ' || $3::text, $4)")
        .bind(s.usuario)
        .bind(p.id)
        .bind(p.versao)
        .bind(json!({ "nome": p.nome, "cargo": p.cargo }))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Mudanca {
    versao: i32,
    nome: Option<String>,
    cargo: Option<Cargo>,
    mais: Option<Vec<Permissao>>,
    menos: Option<Vec<Permissao>>,
    ativo: Option<bool>,
    /// Na troca de cargo, o que a pessoa tinha a mais só fica se quem troca disser que fica.
    #[serde(default)]
    extras_ficam: bool,
    /// Ao encerrar o acesso, o que ela criou e continua valendo, em nome de quem encerra. O resto sai junto.
    #[serde(default)]
    fica: Vec<Uuid>,
}

pub async fn muda(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(c): Corpo<Mudanca>,
) -> Resposta<Json<Value>> {
    s.exige(Permissao::GerenciarUsuarios)?;
    let nome = c.nome.as_deref().map(nome_limpo).transpose()?;
    let mut tx = app.tx(&s).await?;
    tranca(&mut tx, &s).await?;
    let antes = pega(&mut tx, id).await?.ok_or(Erro::NaoEncontrado)?;
    if antes.versao != c.versao {
        return Err(Erro::VersaoAntiga);
    }
    let mut p = antes.clone();
    p.nome = nome.unwrap_or(p.nome);
    p.cargo = c.cargo.unwrap_or(p.cargo);
    p.ativo = c.ativo.unwrap_or(p.ativo);
    p.menos = c.menos.map_or(p.menos, |l| Permissoes::de(&l).0);
    p.mais = c.mais.map_or(p.mais, |l| Permissoes::de(&l).0) & !p.menos;
    if p.cargo != antes.cargo && !c.extras_ficam {
        p.mais &= !antes.mais;
    }
    p.versao += 1;

    let acesso = (antes.cargo, antes.mais, antes.menos, antes.ativo) != (p.cargo, p.mais, p.menos, p.ativo);
    if acesso {
        if id == s.usuario {
            return Err(Erro::conflito("proprio_acesso", "Peça a outra pessoa para mudar o seu acesso."));
        }
        // Quem ganhou só a permissão de cuidar da equipe não faz nem desfaz gerente: senão bastaria criar uma
        // conta de gerência para virar gerente.
        if s.cargo != Cargo::Gerencia && (antes.manda() || p.manda()) {
            return Err(Erro::SemAcesso);
        }
        alcanca(&s, Permissoes(p.permissoes().0 & !antes.permissoes().0))?;
    }
    sqlx::query(
        "with fora as (delete from sessoes where usuario_id = $2 and $8) \
         update usuarios set nome = $3, cargo = $4, permissoes_mais = $5, permissoes_menos = $6, ativo = $7, \
           versao = versao + 1 \
         where clinica_id = $1 and id = $2",
    )
    .bind(s.clinica.id)
    .bind(id)
    .bind(&p.nome)
    .bind(p.cargo.nome())
    .bind(p.mais)
    .bind(p.menos)
    .bind(p.ativo)
    .bind(acesso)
    .execute(&mut *tx)
    .await?;
    if antes.ativo && !p.ativo {
        deixou::encerra(&mut tx, &s, id, &c.fica).await?;
    }
    if p.ativo
        && p.permissoes().tem(Permissao::VerProntuario)
        && !(antes.ativo && antes.permissoes().tem(Permissao::VerProntuario))
    {
        le_prontuario(&mut tx, &s, &p).await?;
    }
    let foto = |p: &Pessoa| json!({ "cargo": p.cargo, "mais": Permissoes(p.mais).nomes(), "menos": Permissoes(p.menos).nomes(), "ativo": p.ativo });
    let (acao, detalhe) = if acesso {
        ("mudou_acesso", Some(json!({ "de": foto(&antes), "para": foto(&p) })))
    } else {
        ("mudou_nome", None)
    };
    auditoria::registra(&mut tx, &s, acao, "usuario", Some(id), detalhe).await?;
    publica(&mut tx, s.clinica.id, "sessao", id, p.versao).await?;
    tx.commit().await?;
    app.esquece_pessoa(s.clinica.id, id).await;
    Ok(Json(p.json()))
}
