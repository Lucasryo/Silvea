//! Dúvida de remédio, antes de abrir a receita: o que o catálogo diz dele e o que a ficha da pessoa diz contra ele.
//! Informa e mostra de onde veio. Não diz dose nem se pode: quem decide é quem assina.

use std::collections::BTreeSet;

use axum::{Json, extract::State};
use nucleo::{App, Erro, Permissao, Resposta, areas, erro::Busca, sessao::Quem};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::types::Json as Jsonb;
use uuid::Uuid;

use crate::{
    avisos::{self, Alergia, Aviso, Item, Uso, alergias_de, perguntou_de, usos_de},
    catalogo::{self, Folha, Remedio},
    leitura,
    passado::Passado,
    receitas::{nao_receita, prescreve_cuidado},
};

#[derive(Deserialize)]
pub struct Duvida {
    #[serde(default)]
    busca: String,
    paciente_id: Option<Uuid>,
}

/// A alergia, o que está em uso, quem perguntou, o nome, a espécie do animal e a anotação da leitura.
type DaFicha = (
    Option<Jsonb<Vec<Alergia>>>,
    Option<Jsonb<Vec<Uso>>>,
    Option<Value>,
    String,
    Option<String>,
    Option<i32>,
);

/// "Amoxicilina com clavulanato 875 mg" sem o tamanho.
fn sem_tamanho(nome: &str) -> &str {
    nome.split(|c: char| c.is_ascii_digit() || c == ',').next().unwrap_or(nome).trim()
}

/// O que a ficha tem contra. Confere o nome que a pessoa disse, que pode ser a marca de uma mistura, e cada substância que
/// o catálogo achou: quem escreveu só "amox" também precisa do aviso. O mesmo motivo aparece uma vez.
fn contra(texto: &str, achados: &[&Remedio], confere: impl Fn(&Item) -> Vec<Aviso>) -> Vec<Aviso> {
    if texto.is_empty() {
        return vec![];
    }
    let mut vistas = BTreeSet::new();
    let mut lista: Vec<Aviso> = Vec::new();
    let dito = Item { nome: texto.to_owned(), ..Item::default() };
    let do_catalogo = achados.iter().filter(|r| vistas.insert(r.substancias.first())).map(|r| Item {
        medicamento_id: Some(r.id),
        nome: sem_tamanho(&r.nome).to_owned(),
        ..Item::default()
    });
    for a in do_catalogo.chain([dito]).flat_map(|i| confere(&i)) {
        let motivo = |a: &Aviso| a.id.split(':').take(2).map(str::to_owned).collect::<Vec<_>>();
        if !lista.iter().any(|x| motivo(x) == motivo(&a) && (x.trava || !a.trava)) {
            lista.push(a);
        }
    }
    lista
}

/// `GET /medicamentos/duvida`: com paciente, junta a alergia e o que a pessoa já usa, pela mesma regra da receita.
pub async fn ve(State(app): State<App>, Quem(s): Quem, Busca(d): Busca<Duvida>) -> Resposta<Json<Value>> {
    s.exige(Permissao::Prescrever)?;
    let profissional = s.exige_profissional()?;
    let texto: String = d.busca.trim().chars().take(80).collect();
    let catalogo = catalogo::do_banco(&app, &s).await?;
    let repeticao = app.modulo_ligado(&s, "alergia_interacao").await?;
    let mut tx = app.tx(&s).await?;
    // A psicologia prescreve cuidado, e remédio não é com ela.
    if prescreve_cuidado(&mut tx, profissional).await? {
        return Err(nao_receita("Psicologia"));
    }
    let mut dela = Value::Null;
    let achados = catalogo.do_nome_ou_marca(&texto);
    if let Some(id) = d.paciente_id {
        s.exige(Permissao::VerProntuario)?;
        let leitura = leitura::comeca(&s, id).await;
        let (alergias, usos, perguntada, nome, especie, _): DaFicha = sqlx::query_as(concat!(
            "select ",
            alergias_de!("p.id"),
            ", ",
            usos_de!("p.id"),
            ", ",
            perguntou_de!(),
            ", coalesce(p.nome_social, p.nome), \
                 (select n.especie from animais n where n.paciente_id = p.id), case when $3 then anota_leitura($4, p.id) end from pacientes p where p.id = $2"
        ))
        .bind(&s.clinica.fuso)
        .bind(id)
        .bind(leitura.nova)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
        let outra = areas::de_outra(&mut tx, &s).await?;
        let passado = Passado::le(&mut tx, &s, &catalogo, id, None, &outra).await?;
        leitura.fecha(tx).await?;
        let (alergias, mut usos) =
            (alergias.map_or_else(Vec::new, |a| a.0), usos.map_or_else(Vec::new, |u| u.0));
        let contra = contra(&texto, &achados, |item| {
            let item = std::slice::from_ref(item);
            let mut lista = avisos::avisos(&alergias, &usos, item, &catalogo, repeticao);
            lista.extend(avisos::da_especie(especie.as_deref(), item, &catalogo));
            // Nome pela metade que achou remédio não é nome desconhecido.
            let achou = |a: &Aviso| a.geral || achados.is_empty();
            lista.extend(avisos::nao_reconhecidos(&alergias, item, &catalogo).into_iter().filter(achou));
            lista
        });
        // O aviso só repete o remédio que a pessoa perguntou. A lista do que ele usa é da profissão dela.
        usos.retain(|u| !outra.tem(u.de));
        dela = json!({
            "id": id, "nome": nome, "perguntada": perguntada,
            "escritas": passado.escritas, "negada_no_texto": passado.nega,
            "alergias": alergias.iter().map(|a| json!({ "substancia": a.substancia, "informada": a.informada })).collect::<Vec<_>>(),
            "em_uso": avisos::correndo(&usos).into_iter().map(|(i, dia)| json!({ "nome": i.nome, "dia": dia })).collect::<Vec<_>>(),
            "avisos": contra,
        });
    } else {
        tx.commit().await?;
    }
    let mut listas: Vec<&str> = achados.iter().filter_map(|r| r.lista.as_deref()).collect();
    listas.sort_unstable();
    listas.dedup();
    let mut substancias: Vec<&str> =
        achados.iter().filter_map(|r| r.substancias.first().map(String::as_str)).collect();
    substancias.sort_unstable();
    substancias.dedup();
    Ok(Json(json!({
        "itens": achados, "substancias": substancias, "listas": listas,
        "tipo": achados.iter().map(|r: &&Remedio| r.tipo).max().unwrap_or(Folha::Simples), "paciente": dela,
    })))
}
