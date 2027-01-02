//! A ficha do paciente em papel: a do cadastro, para conferir e assinar, e a do atendimento, para quando a internet
//! cai. As duas têm versão em branco. Alergia e remédio só saem para quem pode ler o prontuário, e a leitura conta.

use assinatura::{Casa, dados, papeis};
use axum::{extract::State, response::Response};
use nucleo::{
    App, Erro, Permissao, Resposta, areas, auditoria,
    erro::{Busca, Caminho},
    sessao::Quem,
};
use papel::{FichaAtendimento, FichaPaciente, Formato, Par, Peca, Saude};
use serde::Deserialize;
use serde_json::json;
use sqlx::{FromRow, types::Json as Jsonb};
use uuid::Uuid;

use crate::{
    avisos::{Alergia, Uso, alergias_de, correndo, negou_em, usos_de},
    catalogo, leitura,
    papel::item_no_papel,
    passado::Passado,
};

const MEDIDAS: [&str; 6] = ["Pressão", "Batimentos", "Saturação", "Temperatura", "Peso", "Altura"];

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
enum Modelo {
    #[default]
    Cadastro,
    Atendimento,
}

impl Modelo {
    fn nome(self) -> &'static str {
        match self {
            Self::Cadastro => "cadastro",
            Self::Atendimento => "atendimento",
        }
    }
}

#[derive(Deserialize)]
pub struct Pedido {
    #[serde(default)]
    modelo: Modelo,
}

fn medidas() -> Vec<String> {
    MEDIDAS.map(Into::into).to_vec()
}

/// Em branco, para a sala de espera ou para a pilha do balcão.
pub async fn vazia(State(app): State<App>, Quem(s): Quem, Busca(q): Busca<Pedido>) -> Resposta<Response> {
    s.exige(Permissao::VerFichaPaciente)?;
    let mut tx = app.tx(&s).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4);
    tx.commit().await?;
    let peca = match q.modelo {
        Modelo::Cadastro => Peca::FichaPaciente(FichaPaciente::default()),
        Modelo::Atendimento => {
            Peca::FichaAtendimento(FichaAtendimento { medidas: medidas(), ..Default::default() })
        }
    };
    Ok(papeis::resposta(casa.imprime(peca).await?, &format!("ficha de {} em branco", q.modelo.nome())))
}

#[derive(FromRow)]
struct Lida {
    email: Option<String>,
    convenio: Option<String>,
    carteirinha: Option<String>,
    tratamento: Option<String>,
    mae: Option<String>,
    responsavel: Option<String>,
    emergencia: Option<String>,
    desde: String,
    /// Quem atende hoje.
    profissional: Option<String>,
    alergias: Option<Jsonb<Vec<Alergia>>>,
    alergia_negada: Option<String>,
    usos: Option<Jsonb<Vec<Uso>>>,
}

pub async fn do_paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Busca(q): Busca<Pedido>,
) -> Resposta<Response> {
    s.exige(Permissao::VerFichaPaciente)?;
    let clinico = s.permissoes.tem(Permissao::VerProntuario);
    let lida = leitura::comeca(&s, id).await;
    let catalogo = catalogo::do_banco(&app, &s).await?;
    let mut tx = app.tx(&s).await?;
    let l: Lida = sqlx::query_as(concat!(
        "select p.email, p.convenio, f.carteirinha, f.tratamento, f.mae, \
             nullif(concat_ws(', ', f.responsavel_nome, f.responsavel_parentesco, f.responsavel_telefone), '') as responsavel, \
             nullif(concat_ws(', ', f.emergencia_nome, f.emergencia_parentesco, f.emergencia_telefone), '') as emergencia, \
             to_char(p.criado_em at time zone $1, 'DD/MM/YYYY') as desde, \
             (select d.nome from compromissos c join profissionais d on d.id = c.profissional_id \
                 where c.paciente_id = p.id and c.situacao not in ('cancelado', 'faltou') \
                   and c.inicio >= date_trunc('day', now() at time zone $1) at time zone $1 \
                   and c.inicio < (date_trunc('day', now() at time zone $1) + interval '1 day') at time zone $1 \
                 order by c.inicio limit 1) as profissional, \
             case when $3 then ",
        alergias_de!("p.id"),
        " end as alergias, case when $3 then ",
        negou_em!(),
        " end as alergia_negada, case when $3 then ",
        usos_de!("p.id"),
        " end as usos, case when $4 then anota_leitura($5, p.id) end as anotou \
         from pacientes p left join pacientes_ficha f on f.paciente_id = p.id where p.id = $2"
    ))
    .bind(&s.clinica.fuso)
    .bind(id)
    .bind(clinico)
    .bind(clinico && lida.nova)
    .bind(s.usuario)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let casa = Casa::busca(&mut tx, &app, &s).await?.em(Formato::A4);
    let paciente = dados::paciente(&mut tx, id, casa.hoje()).await?.papel;
    let outra = areas::de_outra(&mut tx, &s).await?;
    let passado = if clinico {
        Passado::le(&mut tx, &s, &catalogo, id, None, &outra).await?
    } else {
        Passado::default()
    };
    let d = json!({ "modelo": q.modelo.nome() });
    auditoria::registra(&mut tx, &s, "imprimiu", "paciente", Some(id), Some(d)).await?;
    // Só quem viu dado de saúde deixa a leitura anotada. Os outros não leram o prontuário.
    if clinico {
        lida.fecha(tx).await?
    } else {
        tx.commit().await?
    }

    let nome = format!("ficha {}", paciente.nome);
    let alergias: Vec<String> = l
        .alergias
        .map(|a| a.0)
        .unwrap_or_default()
        .into_iter()
        // O que a pessoa disse pelo celular ainda pode ser engano, mas calar seria pior.
        .map(|a| if a.informada { format!("{} (falta conferir)", a.substancia) } else { a.substancia })
        // Está num texto e ninguém respondeu: no papel, calar também seria pior.
        .chain(
            passado
                .escritas
                .into_iter()
                .map(|e| format!("{} (está num registro, falta conferir)", e.substancia)),
        )
        .collect();
    let peca = match q.modelo {
        Modelo::Atendimento => Peca::FichaAtendimento(FichaAtendimento {
            paciente: Some(paciente),
            profissional: l.profissional,
            alergias,
            alergias_fora: !clinico,
            alergia_negada: l.alergia_negada,
            convenio: l.convenio,
            medidas: medidas(),
        }),
        Modelo::Cadastro => {
            let mut usos = l.usos.map(|u| u.0).unwrap_or_default();
            usos.retain(|u| !outra.tem(u.de));
            let remedios = correndo(&usos)
                .into_iter()
                .map(|(i, dia)| {
                    // A mesma regra da receita: frase escrita sem a quantidade não esconde a dose.
                    let p = item_no_papel(i, false);
                    let como =
                        [Some(p.instrucao), p.nota].into_iter().flatten().collect::<Vec<_>>().join(" ");
                    let como = como.trim().trim_end_matches('.');
                    if como.is_empty() {
                        format!("{}, receita de {dia}", i.nome)
                    } else {
                        format!("{}: {como}. Receita de {dia}", i.nome)
                    }
                })
                .collect();
            let outros = [
                ("Gosta de ser chamado de", l.tratamento),
                ("Carteirinha", l.carteirinha),
                ("Mãe", l.mae),
                ("Responsável", l.responsavel),
                ("Cadastro desde", Some(l.desde)),
            ];
            Peca::FichaPaciente(FichaPaciente {
                paciente: Some(paciente),
                email: l.email,
                convenio: l.convenio,
                contato: l.emergencia,
                saude: clinico.then_some(Saude { alergias, alergia_negada: l.alergia_negada, remedios }),
                outros: outros.into_iter().filter_map(|(r, v)| Some(Par::novo(r, v?))).collect(),
            })
        }
    };
    Ok(papeis::resposta(casa.imprime(peca).await?, &nome))
}
