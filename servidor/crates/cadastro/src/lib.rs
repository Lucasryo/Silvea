//! O cadastro inteiro: fichas, arquivos e exames do paciente, cadastros juntados, planilha que entra e tudo que sai.

mod anexos;
mod campos;
mod comum;
mod exames;
mod fichas;
mod fuso;
mod guarda;
mod importar;
mod juntar;
mod levar;
mod municipios;
mod profissionais;

use std::time::Duration;

use axum::{
    Router,
    extract::Request,
    middleware::{Next, from_fn},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
};
use importar::mudanca;
use nucleo::{App, Erro};

pub fn rotas() -> Router<App> {
    Router::new()
        .route("/pacientes/{id}/ficha", get(fichas::paciente).patch(fichas::muda_paciente))
        .route("/profissionais/{id}/ficha", get(fichas::profissional).patch(fichas::muda_profissional))
        .route("/municipios", get(municipios::busca))
        .route("/profissionais", get(profissionais::lista).post(profissionais::cria))
        .route("/meu-registro", post(profissionais::do_proprio))
        .route("/profissionais/{id}", get(profissionais::um).patch(profissionais::muda))
        .route("/profissionais/{id}/desligar", post(profissionais::desliga))
        .route("/profissionais/{id}/religar", post(profissionais::religa))
        .route("/clinica/dados", get(fichas::clinica).patch(fichas::muda_clinica).put(fichas::troca_clinica))
        .route("/clinica/fuso", get(fuso::mostra).put(fuso::muda))
        .route("/pacientes/{id}/anexos", get(anexos::lista))
        .route("/pacientes/{id}/fotos/series", get(anexos::series))
        .route("/anexos/{id}", patch(anexos::muda))
        .route("/anexos/{id}/excluir", post(anexos::exclui))
        .route("/anexos/{id}/voltar", post(anexos::volta))
        .route("/pacientes/{id}/exames", get(exames::lista).post(exames::cria))
        .route("/pacientes/{id}/exames/no-tempo", get(exames::no_tempo))
        .route("/exames/{id}/retirar", post(exames::retira))
        .route("/exames/{id}/voltar", post(exames::volta))
        .route("/repetidos", get(juntar::sugestoes))
        .route("/repetidos/recusar", post(juntar::recusa))
        .route("/pacientes/{id}/juntar/{outro}", get(juntar::previa).post(juntar::junta))
        .route("/juncoes", get(juntar::lista))
        .route("/juncoes/{id}/desfazer", post(juntar::separa))
        .route("/pacientes/{id}/levar", post(levar::paciente))
        .route("/levar/previa", get(levar::previa))
        .route("/levar/senhas", get(levar::fechado::senhas))
        .route("/levar/senhas/{id}", post(levar::fechado::mostra))
        .route("/importacoes", get(importar::lista))
        .route("/importacoes/{id}", get(importar::uma))
        .route("/importacoes/{id}/linhas", get(importar::linhas))
        .route("/importacoes/{id}/fora", get(importar::fora))
        .route("/importacoes/{id}/conferir", post(importar::confere))
        .route("/importacoes/{id}/confirmar", post(importar::confirma))
        .route("/importacoes/{id}/desfazer", post(importar::desfaz))
        .route("/mudancas", get(mudanca::rotas::lista).post(mudanca::rotas::cria))
        .route("/mudancas/carta", get(mudanca::papel::carta))
        .route("/mudancas/{id}", get(mudanca::rotas::uma).delete(mudanca::rotas::larga))
        .route("/mudancas/{id}/arquivos", post(mudanca::rotas::arquivos))
        .route("/mudancas/{id}/arquivos/{arquivo}", delete(mudanca::rotas::tira))
        .route("/mudancas/{id}/ler", post(mudanca::rotas::le))
        .route("/mudancas/{id}/partes/{parte}", patch(mudanca::rotas::parte))
        .route("/mudancas/{id}/nomes", post(mudanca::rotas::nomes))
        .route("/mudancas/{id}/confirmar", post(mudanca::rotas::confirma))
        .route("/mudancas/{id}/desfazer", post(mudanca::rotas::desfaz))
        .route("/mudancas/{id}/prova", get(mudanca::papel::prova))
        .route("/mudancas/{id}/prova/papel", get(mudanca::papel::prova_no_papel))
        .route("/mudancas/{id}/amostra", get(mudanca::amostra::mostra).post(mudanca::amostra::responde))
        .route("/pacientes/{id}/trazidos", get(mudanca::trazidos::lista))
        .route("/trazidos/{id}", get(mudanca::trazidos::um))
        .route("/trazidos/{id}/conferir", post(mudanca::trazidos::confere))
        .route("/alergias/{id}/conferir", post(mudanca::trazidos::confere_alergia))
}

/// Todas as tabelas de clínica que o arquivo dela conhece, para o teste que compara com o banco.
#[must_use]
pub fn tabelas_decididas() -> Vec<&'static str> {
    let mut t = tabelas_que_saem();
    t.extend(levar::FICA.iter().map(|f| f.0));
    t.sort_unstable();
    t
}

/// As que saem no arquivo, conforme o acesso de quem pede.
#[must_use]
pub fn tabelas_que_saem() -> Vec<&'static str> {
    levar::VAI.iter().map(|t| t.0).collect()
}

/// Quem depende de uma tabela da pessoa e já tem destino na ficha que ela leva, indo ou ficando.
#[must_use]
pub fn filhas_decididas() -> Vec<&'static str> {
    levar::FILHAS.iter().chain(levar::SO_DA_CASA).map(|t| t.0).collect()
}

/// Celular na sala de espera manda uma foto em minutos, não em segundos.
const PRAZO: Duration = Duration::from_secs(180);

/// As rotas que recebem ou devolvem arquivo. Ficam fora do limite de 512 KB e das vagas dos pedidos comuns: cada uma
/// confere a permissão antes de ler um byte, tem o próprio teto e a própria fila.
pub fn rotas_de_arquivo() -> Router<App> {
    Router::new()
        .route("/importacoes/enviar", post(importar::envia))
        .route("/mudancas/{id}/enviar", post(mudanca::rotas::envia))
        .route("/pacientes/{id}/anexos/enviar", post(anexos::envia))
        .route("/anexos/{id}/arquivo", get(anexos::baixa))
        .route("/levar", post(levar::clinica))
        .layer(from_fn(com_prazo))
}

async fn com_prazo(p: Request, segue: Next) -> Response {
    tokio::time::timeout(PRAZO, segue.run(p)).await.unwrap_or_else(|_| Erro::Cheio.into_response())
}
