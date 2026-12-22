//! A folha para anotar à mão, com o nome de quem vem ou em branco, para quando a internet cai.

use assinatura::{Casa, dados, papeis};
use axum::{extract::State, response::Response};
use nucleo::{App, Erro, Permissao, Resposta, erro::Caminho, sessao::Quem};
use papel::{FichaAtendimento, Peca};
use uuid::Uuid;

const MEDIDAS: [&str; 6] = ["Pressão", "Batimentos", "Saturação", "Temperatura", "Peso", "Altura"];

fn medidas() -> Vec<String> {
    MEDIDAS.map(str::to_owned).to_vec()
}

/// `GET /agenda/compromissos/{id}/ficha`: a folha de quem vai atender, já com o nome. A alergia só vai para quem lê
/// prontuário, e a leitura entra no histórico. Para os outros sai a linha em branco, para perguntar.
pub async fn de_quem(State(app): State<App>, Quem(s): Quem, Caminho(id): Caminho<Uuid>) -> Resposta<Response> {
    s.exige(Permissao::VerFichaPaciente)?;
    let le = s.permissoes.tem(Permissao::VerProntuario);
    let mut tx = app.tx(&s).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    let (paciente, profissional, convenio, alergias, _): (Uuid, String, Option<String>, Vec<String>, Option<i32>) =
        sqlx::query_as(
            "select p.id, d.nome, coalesce(v.nome, p.convenio), \
                 array(select a.substancia from alergias a where $2 and a.paciente_id = p.id and a.retirada_em is null \
                       order by a.registrada_em), \
                 case when $2 then anota_leitura($3, p.id) end \
             from compromissos c join pacientes p on p.id = c.paciente_id join profissionais d on d.id = c.profissional_id \
               left join convenios v on v.id = c.convenio_id where c.id = $1",
        )
        .bind(id)
        .bind(le)
        .bind(s.usuario)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Erro::NaoEncontrado)?;
    let quem = dados::paciente(&mut tx, paciente, casa.hoje()).await?;
    tx.commit().await?;
    let peca = Peca::FichaAtendimento(FichaAtendimento {
        paciente: Some(quem.papel),
        profissional: Some(profissional),
        alergias,
        convenio,
        medidas: medidas(),
    });
    Ok(papeis::resposta(casa.imprime(peca).await?, "ficha-de-atendimento"))
}

/// `GET /agenda/ficha`: em branco, para a pilha do balcão quando a internet cai.
pub async fn em_branco(State(app): State<App>, Quem(s): Quem) -> Resposta<Response> {
    s.exige(Permissao::VerAgenda)?;
    let mut tx = app.tx(&s).await?;
    let casa = Casa::busca(&mut tx, &app, &s).await?;
    tx.commit().await?;
    let peca = Peca::FichaAtendimento(FichaAtendimento {
        paciente: None,
        profissional: None,
        alergias: vec![],
        convenio: None,
        medidas: medidas(),
    });
    Ok(papeis::resposta(casa.imprime(peca).await?, "ficha-em-branco"))
}
