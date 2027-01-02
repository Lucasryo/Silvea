//! Tudo que é da clínica num arquivo só, e a ficha de uma pessoa a pedido dela. Vai aberto o que quem pede pode ver: sem
//! acesso ao prontuário, ele vai fechado com a senha de quem atende (`fechado`), e o LEIA-ME diz isso com todas as letras.

pub(crate) mod fechado;

use std::{
    collections::BTreeSet,
    io::Write as _,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use axum::{
    Json,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt as _, stream};
use nucleo::{
    App, Erro, Permissao, Resposta, Sessao,
    areas::{self, DeOutra},
    banco::Tx,
    erro::{Caminho, Corpo},
    sessao::Quem,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tokio::sync::{Semaphore, SemaphorePermit, mpsc};
use uuid::Uuid;
use zip::{
    AesMode, CompressionMethod, ZipWriter,
    write::{FileOptions, SimpleFileOptions, StreamWriter},
};

use crate::comum::{Mudanca, registra};
pub use fechado::previa;

use Permissao as P;

/// Toda tabela com `clinica_id` está em `VAI` ou em `FICA`, e um teste compara com o catálogo do banco: tabela nova
/// não some do arquivo sem ninguém saber.
pub const VAI: &[(&str, P)] = &[
    ("adendos", P::VerProntuario),
    ("alergias", P::VerProntuario),
    ("alergias_de_outro", P::VerProntuario),
    ("alimentos_da_clinica", P::VerProntuario),
    ("anexos", P::VerProntuario),
    ("animais", P::VerFichaPaciente),
    ("aplicacoes", P::VerProntuario),
    ("arcada_versoes", P::VerProntuario),
    ("arcadas", P::VerProntuario),
    ("avaliacoes", P::VerProntuario),
    ("clinica_areas", P::VerAgenda),
    // O que a gerência aceitou ao abrir a clínica, com a versão e a hora.
    ("aceites", P::VerAgenda),
    // Sai cifrada, e o LEIA-ME avisa: só o autor abre, dentro do sistema.
    ("sigilosas", P::VerProntuario),
    ("relacoes", P::VerProntuario),
    ("relacoes_versoes", P::VerProntuario),
    ("cirurgia_linha", P::VerProntuario),
    ("cirurgias", P::VerProntuario),
    ("obitos", P::VerProntuario),
    ("pes_achados", P::VerProntuario),
    ("mapa_achados", P::VerProntuario),
    ("degluticoes", P::VerProntuario),
    ("prevencoes", P::VerProntuario),
    ("paciente_codigos", P::VerFichaPaciente),
    ("trazidos", P::VerProntuario),
    ("trechos_respondidos", P::VerProntuario),
    ("internacao_cuidados", P::VerProntuario),
    ("internacao_feitos", P::VerProntuario),
    ("internacoes", P::VerProntuario),
    ("planos_alimentares", P::VerProntuario),
    ("recordatorios", P::VerProntuario),
    ("grupo_pessoas", P::VerFichaPaciente),
    ("grupos", P::VerFichaPaciente),
    ("empresa_pendencias", P::RegistrarRotina),
    ("empresas", P::RegistrarRotina),
    ("visitas_tecnicas", P::RegistrarRotina),
    ("receitas_de_cozinha", P::VerProntuario),
    ("casa_marcas", P::VerProntuario),
    ("casa_modelos", P::VerProntuario),
    ("casa_programas", P::VerProntuario),
    ("tratamento_meta_passos", P::VerProntuario),
    ("tratamento_metas", P::VerProntuario),
    ("tratamento_sessoes", P::VerProntuario),
    ("tratamentos", P::VerProntuario),
    ("vacinas", P::VerProntuario),
    ("vaga_chamados", P::VerAgenda),
    ("vagas_abertas", P::VerAgenda),
    ("atendimentos", P::VerProntuario),
    ("auditoria", P::VerAuditoria),
    ("autorizacoes", P::VerFichaPaciente),
    ("avisos_paciente", P::VerFichaPaciente),
    ("bloqueios", P::VerAgenda),
    ("checagens", P::VerProntuario),
    ("chamadas", P::VerAgenda),
    ("campanhas", P::GerenciarCampanhas),
    ("contatos", P::GerenciarCampanhas),
    ("contato_passos", P::GerenciarCampanhas),
    ("origens", P::GerenciarCampanhas),
    ("origem_gastos", P::VerIndicadores),
    ("clube_adesoes", P::VenderPacote),
    ("clube_inclui", P::VenderPacote),
    ("clube_mensalidades", P::VenderPacote),
    ("clube_pessoas", P::VenderPacote),
    ("clube_planos", P::VenderPacote),
    ("clube_usos", P::VenderPacote),
    ("clinica_ficha", P::VerAgenda),
    ("compromissos", P::VerAgenda),
    ("consentimentos", P::VerFichaPaciente),
    ("convenios", P::VerAgenda),
    ("convenio_servicos", P::VerAgenda),
    ("convenio_precos", P::VerFinanceiro),
    ("convenio_entregas", P::VerFinanceiro),
    ("glosas", P::VerFinanceiro),
    // A guia pode trazer a indicação clínica, escrita por quem a preencheu.
    ("guias", P::VerProntuario),
    ("guia_profissionais", P::VerAgenda),
    // Atestado e exame dizem do que a pessoa trata.
    ("documentos", P::VerProntuario),
    ("equipamentos", P::VerAgenda),
    ("espera", P::VerAgenda),
    ("estoque_itens", P::VerAgenda),
    ("estoque_lotes", P::VerAgenda),
    ("estoque_movimentos", P::VerAgenda),
    ("exame_itens", P::VerProntuario),
    ("estudos", P::VerProntuario),
    ("estudo_series", P::VerProntuario),
    ("estudo_instancias", P::VerProntuario),
    ("estudo_marcas", P::VerProntuario),
    ("imagem_pedidos", P::VerProntuario),
    ("imagem_aparelhos", P::GerenciarLigacoes),
    ("exames", P::VerProntuario),
    ("expedientes", P::VerAgenda),
    ("feriados", P::VerAgenda),
    ("horarios_clinica", P::VerAgenda),
    // A resposta da IA traz o que a pessoa contou na consulta.
    ("ia_pedidos", P::VerProntuario),
    ("infusoes", P::VerProntuario),
    ("juncao_linhas", P::EditarPaciente),
    ("juncoes", P::EditarPaciente),
    ("lancamentos", P::VerFinanceiro),
    ("extrato_linhas", P::VerFinanceiro),
    ("extrato_contas", P::VerFinanceiro),
    ("extrato_cargas", P::VerFinanceiro),
    ("extrato_movimentos", P::VerFinanceiro),
    ("extrato_fechamentos", P::VerFinanceiro),
    ("extrato_fechadas", P::VerFinanceiro),
    ("extrato_aprendidos", P::VerFinanceiro),
    ("extrato_fixas", P::VerFinanceiro),
    ("caixa_saldos", P::VerFinanceiro),
    ("caixa_fechamentos", P::VerFinanceiro),
    ("custos_da_casa", P::VerFinanceiro),
    ("pacotes", P::VerFinanceiro),
    ("pacote_usos", P::VerFinanceiro),
    ("cobrancas", P::VerFinanceiro),
    ("maquininha_vendas", P::VerFinanceiro),
    ("maquininha_combinado", P::VerFinanceiro),
    ("pix_recebe", P::VerFinanceiro),
    ("pix_entrou", P::VerFinanceiro),
    ("mensagens", P::VerFichaPaciente),
    ("mensagens_recebidas", P::VerFichaPaciente),
    ("metas", P::VerIndicadores),
    ("modelos_documento", P::VerDocumentos),
    ("nota_arquivos", P::VerFinanceiro),
    ("nota_config", P::ConfigurarFaturamento),
    ("nota_lancamentos", P::VerFinanceiro),
    ("notas", P::VerFinanceiro),
    ("recibo_lancamentos", P::VerFinanceiro),
    ("recibos", P::VerFinanceiro),
    ("receita_saude_marcas", P::VerFinanceiro),
    ("motivos", P::VerAgenda),
    ("mural", P::VerAgenda),
    ("opinioes", P::VerIndicadores),
    ("orcamento_contatos", P::VenderPacote),
    ("orcamento_itens", P::VenderPacote),
    ("orcamentos", P::VenderPacote),
    ("pacientes", P::VerFichaPaciente),
    ("pacientes_ficha", P::VerFichaPaciente),
    ("papeis", P::VerProntuario),
    ("preconsultas", P::VerProntuario),
    ("pedidos_confirmacao", P::VerAgenda),
    ("procedimentos", P::VerAgenda),
    ("producao", P::VerFinanceiro),
    ("profissionais", P::VerAgenda),
    ("profissionais_ficha", P::GerenciarEquipe),
    ("profissional_tipos", P::VerAgenda),
    ("rdo_anotacoes", P::VerIndicadores),
    ("rdo_fechados", P::VerIndicadores),
    ("receitas", P::VerProntuario),
    ("regra_versoes", P::VerFinanceiro),
    ("regras", P::VerFinanceiro),
    ("rotina_feitos", P::VerFichaPaciente),
    ("repasse_ajustes", P::VerFinanceiro),
    ("repasse_fechamentos", P::VerFinanceiro),
    ("repasse_linhas", P::VerFinanceiro),
    ("repasse_regras", P::VerFinanceiro),
    ("salas", P::VerAgenda),
    ("series", P::VerAgenda),
    ("tipos_atendimento", P::VerAgenda),
    ("tutores", P::VerFichaPaciente),
    ("usuarios", P::GerenciarUsuarios),
    ("videos", P::VerProntuario),
    ("vig_aparelhos", P::RegistrarRotina),
    ("vig_ciclos", P::RegistrarRotina),
    ("vig_leituras", P::RegistrarRotina),
    ("vig_listas", P::RegistrarRotina),
    ("vig_ocorrencias", P::RegistrarRotina),
    ("vig_pacotes", P::RegistrarRotina),
    ("vig_papeis", P::RegistrarRotina),
    ("vig_respostas", P::RegistrarRotina),
    ("vig_usos", P::VerProntuario),
];

/// O que nunca sai, e por quê. Vai escrito no LEIA-ME.
pub const FICA: &[(&str, &str)] = &[
    ("abertura_visitas", "o caminho de quem abriu a clínica: é da Silvea, e não diz quem"),
    ("ajuda_chamados", "conversa da equipe com a Silvea: está na tela de ajuda"),
    ("ajuda_mensagens", "conversa da equipe com a Silvea: está na tela de ajuda"),
    ("ajustes", "configuração do sistema"),
    ("alimento_usos", "índice da busca de alimentos, refeito pelo uso"),
    (
        "anexo_pedacos",
        "os arquivos dos pacientes: vão na pasta arquivos quando quem pede quer, e a lista está em anexos.csv",
    ),
    ("aparelhos_confiaveis", "segurança do acesso"),
    ("assinatura_aumentos", "a mensalidade da clínica com a Silvea: o preço novo está em Meu plano"),
    ("assinatura_devolucoes", "a mensalidade da clínica com a Silvea: a devolução está em Meu plano"),
    ("assinatura_notas", "a mensalidade da clínica com a Silvea: de quem é a nota está em Meu plano"),
    ("assinaturas", "a mensalidade da clínica com a Silvea: está em Meu plano"),
    ("assinatura_faturas", "a mensalidade da clínica com a Silvea: os recibos estão em Meu plano"),
    ("cupom_usos", "a mensalidade da clínica com a Silvea: o cupom que ela digitou"),
    ("assinatura_mudancas", "a mensalidade da clínica com a Silvea: as trocas de plano"),
    ("assinatura_tentativas", "a mensalidade da clínica com a Silvea: a ida à página de pagamento"),
    ("acessos_juntos", "contagem de uso, da Silvea"),
    ("registros_de_acesso", "os acessos que a lei manda a Silvea guardar: só saem por ordem da Justiça"),
    // De propósito: só quem escreveu lê, nem a gerência. No arquivo, ela leria a conversa de todo mundo.
    (
        "assistente_conversas",
        "conversa de cada pessoa com o Assistente, que só ela lê e que se apaga sozinha: o que foi feito está em cada arquivo, e quem fez, em auditoria",
    ),
    ("assistente_falas", "conversa de cada pessoa com o Assistente, que só ela lê e que se apaga sozinha"),
    ("assistente_jeitos", "fundo e atalhos que cada pessoa fez para si, e que só ela lê"),
    ("aparelhos_conhecidos", "segurança do acesso"),
    ("avisos_da_conta", "segurança do acesso"),
    ("canais", "conversa interna da equipe"),
    ("chegada_passes", "segurança do acesso"),
    ("caixa_pastas", "a pasta do contador de cada mês fechado: baixe em Relatórios"),
    ("canal_pessoas", "conversa interna da equipe"),
    ("certificados", "certificado digital: a chave só abre com o PIN do dono"),
    ("assinatura_nuvem", "autorização de assinar em nuvem: vale só na sessão de quem deu, e acaba com ela"),
    ("comunicados", "recado da Silvea na tela"),
    ("cartas_links", "segurança do acesso"),
    ("contratos", "o contrato da clínica com a Silvea"),
    ("correio", "segurança do acesso"),
    ("correio_avisos", "a fila dos e-mails, que se apaga sozinha"),
    ("despensa_palavras", "índice da busca, refeito a partir dos alimentos e das receitas"),
    ("emails_confirmados", "segurança do acesso"),
    ("emails_links", "segurança do acesso"),
    ("entradas", "segurança do acesso"),
    ("fator_exigido", "segurança do acesso"),
    ("fator_passes", "segurança do acesso"),
    ("fator_reservas", "segurança do acesso"),
    ("fatores", "segurança do acesso"),
    ("gravacao_pedacos", "conversa ouvida: apaga sozinha em poucos dias, e o que valeu está no atendimento"),
    ("gravacoes", "conversa ouvida: apaga sozinha em poucos dias"),
    ("ia_acordos", "limites do uso da IA"),
    ("frases", "atalhos de escrita de cada pessoa"),
    ("importacao_linhas", "cópia de planilha que a própria clínica enviou"),
    ("importacoes", "cópia de planilha que a própria clínica enviou"),
    ("mudanca_amostra", "conferência da mudança de sistema, sobre dados que já vão"),
    ("mudanca_arquivos", "arquivo do sistema antigo que a própria clínica enviou"),
    ("mudanca_pedacos", "arquivo do sistema antigo que a própria clínica enviou"),
    ("mudanca_pessoas", "guarda interna da mudança, que se apaga quando ela termina"),
    ("mudancas", "o andamento da mudança de sistema"),
    ("juncao_recusas", "pares de fichas que a clínica disse serem de pessoas diferentes"),
    (
        "estudo_pedacos",
        "os exames de imagem: baixe cada um na ficha da pessoa. A lista deles está em estudo_instancias.csv",
    ),
    ("imagem_ajustes", "configuração do programa que recebe dos aparelhos"),
    ("imagem_pacs", "configuração do programa que recebe dos aparelhos"),
    ("imagem_pastas", "configuração do programa que recebe dos aparelhos"),
    ("pontes", "segurança do programa que recebe dos aparelhos"),
    ("ponte_codigos", "segurança do programa que recebe dos aparelhos"),
    ("ponte_pedidos", "provas de conexão com os aparelhos"),
    ("pix_banco", "segurança da ligação com o banco da clínica"),
    ("pix_codigos", "guarda interna: o código que nasceu no banco, e o pagamento está em lancamentos"),
    ("ligacoes", "segurança das ligações com outros sistemas"),
    ("ligacoes_avisos", "segurança das ligações com outros sistemas"),
    ("ligacoes_calendarios", "segurança das ligações com outros sistemas"),
    ("ligacoes_chaves", "segurança das ligações com outros sistemas"),
    ("ligacoes_chegou", "guarda interna: o que chegou de fora e já foi tratado"),
    ("ligacoes_contas", "contagem de uso das ligações"),
    ("ligacoes_entregas", "guarda interna do envio de avisos, que se apaga sozinha"),
    ("ligacoes_ia_codigos", "segurança das ligações com outros sistemas"),
    ("ligacoes_ia_passes", "segurança das ligações com outros sistemas"),
    (
        "ligacoes_ia_pedidos",
        "o que uma IA pediu para mudar, que se apaga sozinho: o aprovado está na agenda e nas fichas",
    ),
    ("ligacoes_pedidos", "guarda interna: evita fazer duas vezes o mesmo pedido"),
    ("ligacoes_registro", "registro técnico das ligações, que se apaga sozinho"),
    ("limites_clinica", "o contrato da clínica com a Silvea"),
    ("limites_usos", "contagem de uso, da Silvea"),
    ("levar_senhas", "a senha de cada prontuário que saiu fechado: quem atende a vê em Minha conta"),
    ("links", "segurança dos links enviados"),
    ("mensagens_fora", "o andamento do envio: a mensagem está em mensagens.csv"),
    ("modulos_clinica", "configuração do sistema"),
    ("mural_leituras", "conversa interna da equipe"),
    ("paciente_palavras", "índice da busca, refeito a partir das fichas"),
    (
        "papel_bytes",
        "o PDF de cada papel: vai na pasta papeis quando quem pede quer, e a lista está em papeis.csv",
    ),
    ("passagens", "conversa interna da equipe"),
    (
        "passo_linhas",
        "guarda interna do desfazer: o que valeu está em cada arquivo, e quem fez, em auditoria",
    ),
    ("passo_sobre", "guarda interna do desfazer"),
    ("passos", "guarda interna do desfazer: quem fez está em auditoria"),
    ("primeiros_passos", "configuração do sistema"),
    ("primeiros_vistos", "o que cada pessoa dispensou da tela"),
    ("plataforma_afazeres", "tarefa da equipe da Silvea"),
    ("plataforma_erros_clinicas", "conta de falha do sistema, da Silvea"),
    ("plataforma_faturas", "a mensalidade da clínica com a Silvea"),
    ("plataforma_historico", "registro da Silvea"),
    ("plataforma_receita", "a mensalidade da clínica com a Silvea"),
    ("plataforma_registros", "pedido que falhou ou demorou, sem dizer de quem"),
    ("plataforma_saude_dias", "contagem de uso, da Silvea"),
    ("plataforma_uso_dias", "contagem de uso, da Silvea"),
    ("plataforma_uso_horas", "contagem de uso, da Silvea"),
    ("recado_respostas", "conversa interna da equipe"),
    ("recados", "conversa interna da equipe"),
    ("recursos_clinica", "o contrato da clínica com a Silvea"),
    ("recursos_pedidos", "o contrato da clínica com a Silvea"),
    ("rotina_vez", "o relógio das rotinas: só a hora da próxima vez"),
    ("senhas_do_dia", "contador da senha de chegada"),
    ("provas_pendentes", "segurança do acesso"),
    (
        "registros_a_conferir",
        "o que a Silvea confere: o registro de quem atende já vai em profissionais_ficha.csv",
    ),
    ("senhas_provisorias", "segurança do acesso"),
    ("sessoes", "segurança do acesso"),
    ("tarefas", "conversa interna da equipe"),
    ("numeradores", "contagem interna: cada recibo e cada nota já levam o próprio número"),
    ("telas_sala", "segurança do acesso das televisões"),
    ("tutor_palavras", "índice da busca, refeito a partir dos tutores"),
    ("video_sinais", "o acerto entre os aparelhos do vídeo, que se apaga sozinho"),
    ("vig_exige", "contagem interna: o que cada aparelho pede está em vig_aparelhos.csv"),
    ("vig_numeros", "contagem interna: cada lote já leva o próprio número"),
];

/// Na ficha que a pessoa leva, a tabela que não diz de quem é a linha: quem diz é a tabela de cima.
pub const FILHAS: &[(&str, &str)] = &[
    ("adendos", "x.atendimento_id in (select id from atendimentos where paciente_id = $1)"),
    ("casa_marcas", "x.programa_id in (select id from casa_programas where paciente_id = $1)"),
    ("checagens", "x.infusao_id in (select id from infusoes where paciente_id = $1)"),
    ("cirurgia_linha", "x.cirurgia_id in (select id from cirurgias where paciente_id = $1)"),
    ("clube_mensalidades", "x.adesao_id in (select id from clube_adesoes where paciente_id = $1)"),
    ("estudo_instancias", "x.estudo_id in (select id from estudos where paciente_id = $1)"),
    (
        "estudo_marcas",
        "x.apagada_em is null and x.estudo_id in (select id from estudos where paciente_id = $1)",
    ),
    ("estudo_series", "x.estudo_id in (select id from estudos where paciente_id = $1)"),
    ("exame_itens", "x.exame_id in (select id from exames where paciente_id = $1)"),
    ("internacao_cuidados", "x.internacao_id in (select id from internacoes where paciente_id = $1)"),
    ("internacao_feitos", "x.internacao_id in (select id from internacoes where paciente_id = $1)"),
    // Pelo telefone viria também a resposta do irmão: só a que responde a uma mensagem dela.
    ("mensagens_recebidas", "x.responde_a in (select id from mensagens where paciente_id = $1)"),
    ("orcamento_itens", "x.orcamento_id in (select id from orcamentos where paciente_id = $1)"),
    ("pacote_usos", "x.pacote_id in (select id from pacotes where paciente_id = $1)"),
    ("preconsultas", "x.compromisso_id in (select id from compromissos where paciente_id = $1)"),
    ("relacoes_versoes", "x.relacao_id in (select id from relacoes where paciente_id = $1)"),
    (
        "tratamento_meta_passos",
        "x.meta_id in (select m.id from tratamento_metas m join tratamentos t on t.clinica_id = m.clinica_id and t.id = m.tratamento_id \
         where t.paciente_id = $1)",
    ),
    ("tratamento_metas", "x.tratamento_id in (select id from tratamentos where paciente_id = $1)"),
    ("tratamento_sessoes", "x.tratamento_id in (select id from tratamentos where paciente_id = $1)"),
    ("tutores", "x.id in (select tutor_id from animais where paciente_id = $1)"),
];

/// O que é da casa sobre a pessoa, e não dela: vai no arquivo da clínica e não na ficha.
pub const SO_DA_CASA: &[(&str, &str)] = &[
    ("chamadas", "a hora em que a TV chamou"),
    ("contato_passos", "o que a equipe anotou antes de a pessoa virar paciente"),
    ("extrato_fechadas", "conferência do caixa: o pagamento está em lancamentos"),
    ("extrato_linhas", "conferência do caixa: o pagamento está em lancamentos"),
    ("extrato_movimentos", "conferência do caixa: o pagamento está em lancamentos"),
    ("pix_entrou", "conferência do banco: o pagamento está em lancamentos"),
    (
        "guias",
        "o papel entre a clínica e o convênio: a visita está em compromissos, e o que se cobrou, em producao",
    ),
    ("ia_pedidos", "rascunho: o que valeu, e que a IA ajudou, está no atendimento"),
    ("nota_arquivos", "o arquivo da nota: ela está em notas"),
    ("nota_lancamentos", "que pagamento entrou em que nota: os dois já vão"),
    ("orcamento_contatos", "o que a equipe anotou ao oferecer o orçamento"),
    (
        "receita_saude_marcas",
        "a conta da clínica do que já lançou na Receita, onde a pessoa vê o recibo dela",
    ),
    ("recibo_lancamentos", "que pagamento entrou em que recibo: os dois já vão"),
    ("repasse_ajustes", "o que a clínica paga a quem atende"),
    ("repasse_linhas", "o que a clínica paga a quem atende"),
    ("vagas_abertas", "a vaga que ficou quando alguém desmarcou"),
    ("trechos_respondidos", "que pedaço do texto a pessoa conferiu: o texto está em atendimentos"),
];

/// Coluna que não sai de jeito nenhum. Todo `bytea` também fica: é resumo ou segredo.
const ESCONDE: &[&str] = &["clinica_id", "senha_hash", "pin_hash", "pin_erros", "pin_preso_ate"];

/// O que é de saúde dentro de tabela que não é do prontuário. Quem não o lê leva a tabela sem isto.
const COLUNA_DE_SAUDE: &[&str] = &["alergia_perguntada_em", "alergia_perguntada_por"];
/// O mesmo para linhas: o aviso de alergia traz a substância que a pessoa contou na pré-consulta, e o que a IA leu para o
/// Assistente é da conversa de quem escreveu, que ninguém mais abre.
fn linhas_que_vao(tabela: &str, ve: bool, separa: &Separa) -> String {
    let base = match tabela {
        "avisos_paciente" if !ve => "x.tipo <> 'alergia'",
        "ia_pedidos" => "x.assunto <> 'conversa'",
        _ => "true",
    };
    match separa.as_ref().and_then(|(minha, outra)| da_profissao(tabela, minha, outra)) {
        Some(c) => format!("{base} and {c}"),
        None => base.to_owned(),
    }
}

/// Do prontuário, o que é de todas as profissões: alergia, o que veio de outro sistema, o óbito e o que a casa cadastra.
#[cfg(test)]
const DE_TODAS: &[&str] = &["alergias", "trazidos", "obitos", "alimentos_da_clinica"];

/// O prontuário é por profissão: quem atende numa leva o da sua. Diz que linha `x` fica, ou nada quando a tabela é de todas.
/// Só entram na frase os ids que o banco deu e a área, que é da lista fixa.
fn da_profissao(tabela: &str, minha: &str, outra: &DeOutra) -> Option<String> {
    let lista = |l: &[Uuid]| {
        let l: Vec<String> = l.iter().map(|i| format!("'{i}'")).collect();
        format!("array[{}]::uuid[]", l.join(","))
    };
    let (gente, contas) = (lista(&outra.profissionais), lista(&outra.usuarios));
    let de = |coluna: &str| format!("({coluna} = any({gente})) is not true");
    let por = |coluna: &str| format!("({coluna} = any({contas})) is not true");
    let em = |coluna: &str, mae: &str| {
        da_profissao(mae, minha, outra).map(|c| format!("{coluna} in (select x.id from {mae} x where {c})"))
    };
    Some(match tabela {
        "atendimentos" | "receitas" | "infusoes" | "imagem_pedidos" => de("x.profissional_id"),
        "planos_alimentares" => de("x.profissional_id"),
        "documentos" => {
            format!("(x.assina not in ('profissional', 'os_dois') or {})", de("x.profissional_id"))
        }
        "aplicacoes" | "avaliacoes" | "pes_achados" | "mapa_achados" | "degluticoes" => por("x.feita_por"),
        "anexos" => format!(
            "(x.tipo = 'documento' or {} or exists (select from importacoes m join importacao_linhas l \
                 on l.importacao_id = m.id where m.tipo = 'arquivos' and l.alvo_id = x.id))",
            por("x.enviado_por")
        ),
        "exames" => por("x.registrado_por"),
        "vacinas" => por("x.registrada_por"),
        "arcadas" => por("x.mudada_por"),
        "arcada_versoes" | "ia_pedidos" => por("x.usuario_id"),
        "sigilosas" | "relacoes" => por("x.autor_id"),
        "recordatorios" | "receitas_de_cozinha" => por("x.criado_por"),
        // Não dizem quem fez, ou só existem numa profissão.
        "internacoes"
        | "internacao_cuidados"
        | "internacao_feitos"
        | "cirurgias"
        | "cirurgia_linha"
        | "prevencoes" => format!("'{minha}' = 'veterinaria'"),
        "tratamentos" | "casa_programas" | "casa_modelos" => {
            format!("(x.area is null or x.area = '{minha}')")
        }
        "adendos" => em("x.atendimento_id", "atendimentos")?,
        "guias" => format!(
            "(x.producao_id in (select x.id from producao x where {0}) or x.compromisso_id in (select x.id from compromissos x where {0}))",
            de("x.profissional_id")
        ),
        "trechos_respondidos" => em("x.atendimento_id", "atendimentos")?,
        "alergias_de_outro" | "vig_usos" => {
            format!("(x.atendimento_id is null or {})", em("x.atendimento_id", "atendimentos")?)
        }
        "checagens" => em("x.infusao_id", "infusoes")?,
        "exame_itens" => em("x.exame_id", "exames")?,
        "relacoes_versoes" => em("x.relacao_id", "relacoes")?,
        "casa_marcas" => em("x.programa_id", "casa_programas")?,
        "tratamento_sessoes" | "tratamento_metas" => em("x.tratamento_id", "tratamentos")?,
        "tratamento_meta_passos" => em("x.meta_id", "tratamento_metas")?,
        "estudos" => format!("(x.pedido_id is null or {})", em("x.pedido_id", "imagem_pedidos")?),
        "estudo_series" | "estudo_instancias" | "estudo_marcas" => em("x.estudo_id", "estudos")?,
        "preconsultas" | "videos" => {
            format!(
                "x.compromisso_id not in (select c.id from compromissos c where c.profissional_id = any({gente}))"
            )
        }
        "papeis" => format!(
            "(not x.clinico or case x.alvo when 'receita' then {} when 'documento' then {} when 'infusao' then {} when 'atendimento' then {} else true end)",
            em("x.alvo_id", "receitas")?,
            em("x.alvo_id", "documentos")?,
            em("x.alvo_id", "infusoes")?,
            em("x.alvo_id", "atendimentos")?
        ),
        _ => return None,
    })
}

/// A área de quem pede e quem é de outra, quando há o que separar.
type Separa = Option<(&'static str, DeOutra)>;

async fn separa(tx: &mut Tx, s: &Sessao) -> Resposta<Separa> {
    let outra = areas::de_outra(tx, s).await?;
    Ok(s.area.filter(|_| !outra.profissionais.is_empty()).map(|a| (a, outra)))
}

fn escondidas(ve: bool) -> Vec<&'static str> {
    if ve { ESCONDE.to_vec() } else { [ESCONDE, COLUNA_DE_SAUDE].concat() }
}

/// É a leitura mais pesada que existe aqui, e cada uma segura uma conexão do banco: poucas ao mesmo tempo no servidor.
static VAGAS: Semaphore = Semaphore::const_new(4);
/// E uma por clínica: quem baixa devagar não tranca as vizinhas.
static LEVANDO: Mutex<BTreeSet<Uuid>> = Mutex::new(BTreeSet::new());

struct Vaga {
    clinica: Uuid,
    _servidor: SemaphorePermit<'static>,
}
impl Vaga {
    fn pega(clinica: Uuid) -> Resposta<Self> {
        // Primeiro a da casa: com o servidor cheio, quem já está levando ouve isto, e não que há fila.
        if !LEVANDO.lock().unwrap_or_else(PoisonError::into_inner).insert(clinica) {
            return Err(Erro::conflito(
                "ja_levando",
                "O arquivo da clínica já está saindo. Espere terminar e peça de novo.",
            ));
        }
        let servidor = VAGAS.try_acquire().map_err(|_| {
            LEVANDO.lock().unwrap_or_else(PoisonError::into_inner).remove(&clinica);
            Erro::conflito("levar_ocupado", "Há muitos arquivos saindo agora. Tente em alguns minutos.")
        })?;
        Ok(Self { clinica, _servidor: servidor })
    }
}
impl Drop for Vaga {
    fn drop(&mut self) {
        LEVANDO.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.clinica);
    }
}
/// Quem baixa e para no meio não pode segurar a conexão do banco.
const PACIENCIA: Duration = Duration::from_secs(20);
const PEDACO: usize = 64 << 10;

#[derive(Deserialize)]
pub struct Pedido {
    pin: String,
    /// Leva junto os arquivos dos pacientes e os PDF de cada papel. Só no arquivo da clínica.
    #[serde(default)]
    arquivos: bool,
}

/// Um pedaço do arquivo: o que vai aberto, ou uma pasta fechada com senha.
struct Parte {
    pasta: String,
    senha: Option<String>,
    tabelas: Vec<&'static str>,
    ve: bool,
    separa: Separa,
    arquivos: bool,
}

/// Como cada peça entra: apertada quando é texto, como está quando é foto ou PDF, e fechada quando há senha.
fn como(senha: Option<&str>, metodo: CompressionMethod) -> FileOptions<'_, 'static, ()> {
    let o = SimpleFileOptions::default().compression_method(metodo).large_file(true);
    match senha {
        Some(s) => o.with_aes_encryption(AesMode::Aes256, s),
        None => o,
    }
}

fn vao(s: &Sessao) -> impl Iterator<Item = &'static str> {
    let p = s.permissoes;
    VAI.iter().filter(move |t| p.tem(t.1)).map(|t| t.0)
}

pub async fn clinica(State(app): State<App>, Quem(s): Quem, Corpo(p): Corpo<Pedido>) -> Resposta<Response> {
    s.exige(P::ConfigurarModulos)?;
    app.exige_modulo(&s, "levar_dados").await?;
    app.exige_pin(&s, &p.pin).await?;
    let vaga = Vaga::pega(s.clinica.id)?;
    let tabelas: Vec<&'static str> = vao(&s).collect();
    let ve = s.permissoes.tem(P::VerProntuario);
    let mut tx = app.tx(&s).await?;
    let separa = separa(&mut tx, &s).await?;
    let pastas = fechado::pastas(&mut tx, &s, separa.is_some()).await?;
    let quem_abre: Vec<&str> = pastas.iter().flat_map(fechado::Pasta::quem_abre).collect();
    let m = Mudanca {
        acao: "levou_dados",
        alvo: "clinica",
        id: s.clinica.id,
        detalhe: json!({ "tabelas": tabelas.len(), "com_prontuario": ve, "prontuario_fechado": !pastas.is_empty(),
            "com_arquivos": p.arquivos, "quem_abre": quem_abre }),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    let fechadas = fechado::fecha(&mut tx, &s, &pastas, p.arquivos).await?;
    tx.commit().await?;

    let (manda, recebe) = mpsc::channel::<Result<Bytes, std::io::Error>>(4);
    let (clinica, nome) = (s.clinica.id, format!("silvea-{}.zip", s.clinica.slug));
    let leia = leia_me(&s, &pastas, p.arquivos);
    let mut partes =
        vec![Parte { pasta: String::new(), senha: None, tabelas, ve, separa, arquivos: p.arquivos && ve }];
    partes.extend(fechadas);
    // Foto e PDF pesam, e quem baixa pode ter internet lenta. Parada no meio, a conexão cai em segundos do mesmo jeito.
    let prazo = Duration::from_mins(if p.arquivos { 180 } else { 15 });
    tokio::spawn(async move {
        let _vaga = vaga;
        let r = tokio::time::timeout(prazo, Box::pin(monta(&app, clinica, leia, &partes, &manda))).await;
        if !matches!(r, Ok(Ok(()))) {
            tracing::warn!(%clinica, "o arquivo da clínica saiu pela metade");
            // O navegador precisa saber que veio pela metade: a conexão cai em vez de terminar.
            let _ = manda.try_send(Err(std::io::Error::other("arquivo incompleto")));
        }
    });
    // O `fuse` é porque a compressão lê de novo depois do fim.
    let corpo = Body::from_stream(stream::unfold(recebe, async |mut r| Some((r.recv().await?, r))).fuse());
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/zip")),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&format!("attachment; filename=\"{nome}\""))
                    .map_err(|_| Erro::Interno("nome do arquivo".into()))?,
            ),
        ],
        corpo,
    )
        .into_response())
}

const SO_DA_MINHA: &str = "O prontuário é por profissão. Aqui está o da profissão de quem pediu, e ficou de fora o das outras: peça também \
    a quem atende em cada uma, ou a quem tem acesso ao prontuário e não atende.";

fn leia_me(s: &Sessao, pastas: &[fechado::Pasta], arquivos: bool) -> String {
    let mut t = String::from(
        "Dados da clínica\r\n\r\nCada arquivo é uma tabela, com ponto e vírgula entre as colunas e acentos em UTF-8.\r\n\
         Dinheiro está em centavos e horário em UTC. As colunas que terminam em _id ligam uma tabela à outra.\r\n\
         Texto que começa com sinal de conta leva um apóstrofo na frente, para a planilha não rodar como fórmula.\r\n",
    );
    let faltam: Vec<&str> =
        VAI.iter().filter(|x| x.1 != P::VerProntuario && !s.permissoes.tem(x.1)).map(|x| x.0).collect();
    if !faltam.is_empty() {
        t.push_str("\r\nFicou de fora porque quem pediu não tem acesso:\r\n");
        for f in faltam {
            t.push_str(&format!("- {f}\r\n"));
        }
    }
    if !pastas.is_empty() {
        t.push_str(&fechado::explica(pastas));
    }
    if arquivos {
        t.push_str(
            "\r\nOs arquivos dos pacientes estão na pasta arquivos, e os PDF assinados e impressos na pasta papeis, dentro do \
             prontuário quando ele vai fechado. O nome de cada um é o id dele em anexos.csv ou em papeis.csv.\r\n",
        );
    }
    t.push_str(
            "\r\nA anotação sigilosa sai fechada em sigilosas.csv, e o mapa das relações em relacoes.csv e \
             relacoes_versoes.csv: só quem escreveu abre, dentro do sistema. Para levar o texto, o autor abre cada um \
             e copia.\r\n",
        );
    t.push_str("\r\nNunca sai por aqui:\r\n");
    for (f, porque) in FICA.iter().filter(|f| !(arquivos && matches!(f.0, "anexo_pedacos" | "papel_bytes"))) {
        t.push_str(&format!("- {f}: {porque}\r\n"));
    }
    t
}

/// O que o zip já escreveu e ainda não saiu pela rede.
#[derive(Clone, Default)]
struct Sai(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Sai {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Sai {
    fn tira(&self) -> Bytes {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner)).into()
    }
}

type Zip = Box<ZipWriter<StreamWriter<Sai>>>;
type Canal = mpsc::Sender<Result<Bytes, std::io::Error>>;

fn quebrou(e: impl std::fmt::Display) -> Erro {
    Erro::Interno(format!("zip: {e}"))
}

/// Comprime fora das linhas que atendem pedidos e manda o que ficou pronto.
async fn escreve(
    mut z: Zip,
    sai: &Sai,
    manda: &Canal,
    faz: impl FnOnce(&mut Zip) -> Result<(), zip::result::ZipError> + Send + 'static,
) -> Resposta<Zip> {
    let (z, r) = tokio::task::spawn_blocking(move || {
        let r = faz(&mut z);
        (z, r)
    })
    .await
    .map_err(quebrou)?;
    r.map_err(quebrou)?;
    envia(sai, manda).await?;
    Ok(z)
}

async fn envia(sai: &Sai, manda: &Canal) -> Resposta<()> {
    let b = sai.tira();
    if !b.is_empty() {
        manda.send_timeout(Ok(b), PACIENCIA).await.map_err(|_| Erro::Interno("quem baixava parou".into()))?;
    }
    Ok(())
}

async fn monta(app: &App, clinica: Uuid, leia: String, partes: &[Parte], manda: &Canal) -> Resposta<()> {
    let sai = Sai::default();
    let mut z = Box::new(ZipWriter::new_stream(sai.clone()));
    z = escreve(z, &sai, manda, move |z| {
        z.start_file("LEIA-ME.txt", como(None, CompressionMethod::Deflated))?;
        z.write_all("\u{feff}".as_bytes())?;
        z.write_all(leia.as_bytes())?;
        Ok(())
    })
    .await?;
    for p in partes {
        for &t in &p.tabelas {
            z = tabela(app, clinica, (p, t), (z, &sai, manda)).await?;
        }
        if p.arquivos {
            z = arquivos(app, clinica, p, (z, &sai, manda)).await?;
        }
    }
    tokio::task::spawn_blocking(move || z.finish().map(|_| ())).await.map_err(quebrou)?.map_err(quebrou)?;
    envia(&sai, manda).await
}

type Saida<'a> = (Zip, &'a Sai, &'a Canal);

async fn tabela(
    app: &App,
    clinica: Uuid,
    (p, t): (&Parte, &'static str),
    (mut z, sai, manda): Saida<'_>,
) -> Resposta<Zip> {
    let mut tx = app.tx_da_clinica(clinica).await?;
    // Uma tabela grande passa dos 5 segundos dos pedidos comuns. Só lê: não prende ninguém.
    sqlx::query("select set_config('statement_timeout', '300s', true)").execute(&mut *tx).await?;
    let sql = copia(&mut tx, t, p.ve, &p.separa).await?;
    let (nome, senha) = (format!("{}{t}.csv", p.pasta), p.senha.clone());
    z = escreve(z, sai, manda, move |z| {
        z.start_file(nome, como(senha.as_deref(), CompressionMethod::Deflated))?;
        z.write_all("\u{feff}".as_bytes())?;
        Ok(())
    })
    .await?;
    let mut linhas = tx.copy_out_raw(&sql).await?;
    let mut junto = Vec::with_capacity(PEDACO * 2);
    while let Some(l) = linhas.next().await {
        junto.extend_from_slice(&l?);
        if junto.len() >= PEDACO {
            let b = std::mem::replace(&mut junto, Vec::with_capacity(PEDACO * 2));
            z = escreve(z, sai, manda, move |z| Ok(z.write_all(&b)?)).await?;
        }
    }
    z = escreve(z, sai, manda, move |z| Ok(z.write_all(&junto)?)).await?;
    drop(linhas);
    tx.commit().await?;
    Ok(z)
}

/// Os arquivos dos pacientes e o PDF de cada papel, um por vez e em pedaços: nenhum fica inteiro na memória. O nome é o id,
/// porque a lista de nomes de um zip fechado se lê sem senha.
async fn arquivos(app: &App, clinica: Uuid, p: &Parte, (mut z, sai, manda): Saida<'_>) -> Resposta<Zip> {
    let vao = |t: &str| linhas_que_vao(t, p.ve, &p.separa);
    let mut tx = app.tx_da_clinica(clinica).await?;
    let anexos: Vec<(Uuid, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "select x.id, x.formato from anexos x where x.situacao = 'pronto' and {} order by x.id",
        vao("anexos")
    )))
    .fetch_all(&mut *tx)
    .await?;
    let papeis: Vec<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select x.id from papeis x where {} order by x.id",
        vao("papeis")
    )))
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let nomes = anexos
        .into_iter()
        .map(|(id, f)| {
            (
                id,
                format!("{}arquivos/{id}.{f}", p.pasta),
                "select bytes from anexo_pedacos where anexo_id = $1 and n = $2",
            )
        })
        .chain(papeis.into_iter().map(|id| {
            (
                id,
                format!("{}papeis/{id}.pdf", p.pasta),
                "select bytes from papel_bytes where papel_id = $1 and $2 = 0",
            )
        }));
    for (id, nome, sql) in nomes {
        let senha = p.senha.clone();
        z = escreve(z, sai, manda, move |z| {
            z.start_file(nome, como(senha.as_deref(), CompressionMethod::Stored))
        })
        .await?;
        for n in 0_i32.. {
            let mut tx = app.tx_da_clinica(clinica).await?;
            let b: Option<Vec<u8>> =
                sqlx::query_scalar(sql).bind(id).bind(n).fetch_optional(&mut *tx).await?;
            tx.commit().await?;
            let Some(b) = b else { break };
            z = escreve(z, sai, manda, move |z| Ok(z.write_all(&b)?)).await?;
        }
    }
    Ok(z)
}

/// As colunas que podem sair, com o tipo.
async fn colunas(tx: &mut Tx, tabela: &str, ve: bool) -> Resposta<Vec<(String, String)>> {
    Ok(sqlx::query_as(
        "select a.attname::text, format_type(a.atttypid, null) from pg_attribute a \
         where a.attrelid = ('public.' || quote_ident($1))::regclass and a.attnum > 0 and not a.attisdropped \
           and a.atttypid <> 'bytea'::regtype and a.attname <> all($2) order by a.attnum",
    )
    .bind(tabela)
    .bind(escondidas(ve))
    .fetch_all(&mut **tx)
    .await?)
}

/// Os nomes saem da lista fixa daqui e do catálogo do banco, sempre entre aspas: nada que alguém digitou entra no texto.
async fn copia(tx: &mut Tx, tabela: &str, ve: bool, separa: &Separa) -> Resposta<String> {
    let c: Vec<String> = colunas(tx, tabela, ve)
        .await?
        .into_iter()
        .map(|(c, tipo)| match tipo.as_str() {
            // Texto que começa como fórmula rodaria no computador de quem abre a planilha.
            "text" => format!(
                "case when \"{c}\" ~ '^[=+@\\t\\r-]' then '''' || \"{c}\" else \"{c}\" end as \"{c}\""
            ),
            "timestamp with time zone" => {
                format!("to_char(\"{c}\" at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') as \"{c}\"")
            }
            _ => format!("\"{c}\""),
        })
        .collect();
    Ok(format!(
        "copy (select {} from \"{tabela}\" x where {}) to stdout with (format csv, header, delimiter ';')",
        c.join(", "),
        linhas_que_vao(tabela, ve, separa)
    ))
}

/// A ficha de uma pessoa, a pedido dela. Direito de acesso e de portabilidade da LGPD.
pub async fn paciente(
    State(app): State<App>,
    Quem(s): Quem,
    Caminho(id): Caminho<Uuid>,
    Corpo(p): Corpo<Pedido>,
) -> Resposta<Response> {
    s.exige(P::VerFichaPaciente)?;
    app.exige_pin(&s, &p.pin).await?;
    let ve = s.permissoes.tem(P::VerProntuario);
    let mut tx = app.tx(&s).await?;
    let ha = sqlx::query("select 1 from pacientes where id = $1").bind(id).fetch_optional(&mut *tx).await?;
    ha.ok_or(Erro::NaoEncontrado)?;
    let separa = separa(&mut tx, &s).await?;
    // Uma ida só: cada tabela que ela tem, com a coluna que diz de quem é a linha.
    let do_paciente: Vec<String> =
        sqlx::query_scalar("select tabela from tabelas_do_paciente() order by tabela")
            .fetch_all(&mut *tx)
            .await?;
    let partes: Vec<String> = vao(&s)
        .filter_map(|t| match t {
            "pacientes" => Some((t, "x.id = $1".to_owned())),
            t if do_paciente.iter().any(|d| d == t) => Some((t, "x.paciente_id = $1".into())),
            t => FILHAS.iter().find(|f| f.0 == t).map(|f| (t, f.1.to_owned())),
        })
        .map(|(t, onde)| {
            format!(
                "select '{t}' as t, (select jsonb_agg(jsonb_strip_nulls(to_jsonb(x) - $2::text[] - \
                     (select coalesce(array_agg(a.attname::text), '{{}}') from pg_attribute a \
                      where a.attrelid = 'public.\"{t}\"'::regclass and a.atttypid = 'bytea'::regtype))) \
                   from \"{t}\" x where {onde} and {}) as l",
                linhas_que_vao(t, ve, &separa)
            )
        })
        .collect();
    let mut fora = escondidas(ve);
    // O que é da clínica, e não da pessoa. Resumo e segredo são `bytea`, e saem tabela por tabela.
    fora.extend(["onde", "pedacos", "explicacao"]);
    let v: Value = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select coalesce(jsonb_object_agg(t, l) filter (where l is not null), '{{}}') from ({}) x",
        partes.join(" union all ")
    )))
    .bind(id)
    .bind(&fora)
    .fetch_one(&mut *tx)
    .await?;
    if ve {
        sqlx::query("select anota_leitura($1, $2)").bind(s.usuario).bind(id).execute(&mut *tx).await?;
    }
    let m = Mudanca {
        acao: "levou_ficha",
        alvo: "paciente",
        id,
        detalhe: json!({ "com_prontuario": ve }),
        avisa: None,
    };
    registra(&mut tx, &s, m).await?;
    tx.commit().await?;
    let mut r = Map::new();
    r.insert("clinica".into(), json!(s.clinica.nome));
    r.insert(
        "aviso".into(),
        json!(match (ve, s.permissoes.tem(P::VerFinanceiro)) {
            (true, true) if separa.is_some() =>
                "Os arquivos estão na lista de anexos e são baixados um a um.",
            (true, true) =>
                "Tudo que a clínica guarda desta pessoa. Os arquivos estão na lista de anexos e são baixados um a um.",
            (true, false) =>
                "Sem os pagamentos: quem pediu não tem acesso a eles. Peça também a quem cuida do dinheiro.",
            (false, true) => "Sem o prontuário: quem pediu não tem acesso a ele. Peça também a quem atende.",
            (false, false) =>
                "Sem o prontuário e sem os pagamentos: quem pediu não tem acesso a eles. Peça também a quem tem.",
        }),
    );
    if separa.is_some() {
        r.insert("aviso_da_profissao".into(), json!(SO_DA_MINHA));
    }
    r.insert("dados".into(), v);
    let nome = HeaderValue::from_static("attachment; filename=\"ficha.json\"");
    Ok(([(header::CONTENT_DISPOSITION, nome)], Json(r)).into_response())
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Se falhou: tabela nova de prontuário. Diga em `da_profissao` de quem é cada linha, ou em `DE_TODAS` por que é comum.
    #[test]
    fn toda_tabela_do_prontuario_diz_de_que_profissao_e() {
        let outra = DeOutra { profissionais: vec![Uuid::from_u128(1)], usuarios: vec![Uuid::from_u128(2)] };
        for (t, p) in VAI {
            let separa = da_profissao(t, "fono", &outra).is_some();
            let comum = DE_TODAS.contains(t);
            if *p == P::VerProntuario {
                assert!(separa != comum, "{t}");
            } else {
                assert!(!separa && !comum, "{t} não é do prontuário");
            }
        }
    }
}
