//! Módulos ligam e desligam por clínica, cargo, pessoa e porcentagem. O padrão mora aqui; o banco só guarda
//! o que cada clínica mudou. Por cima disso a Silvea diz o que cada clínica alcança: o plano, a exceção dada a ela e
//! a liberação aos poucos. A clínica escolhe dentro do que alcança.

use std::{collections::HashMap, sync::Arc};

use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{App, Cargo, Resposta, banco::Tx};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Padrao {
    /// Sempre ligado: sem ele não há sistema.
    Fixo,
    Ligado,
    Teste,
    Desligado,
    /// Ainda não existe. Ninguém consegue ligar.
    EmBreve,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Modulo {
    pub grupo: &'static str,
    pub id: &'static str,
    pub nome: &'static str,
    pub texto: &'static str,
    pub padrao: Padrao,
    pub depende: Option<&'static str>,
    /// De que áreas ele é. Vazio, serve a todas. Clínica de outra área não o vê nem o usa.
    pub areas: &'static [&'static str],
}

impl Modulo {
    const fn de(self, areas: &'static [&'static str]) -> Self {
        Self { areas, ..self }
    }

    /// Serve a esta clínica?
    #[must_use]
    pub fn serve(&self, areas: &[String]) -> bool {
        self.areas.is_empty() || crate::areas::alguma(areas, self.areas)
    }
}

const fn m(
    grupo: &'static str,
    id: &'static str,
    nome: &'static str,
    texto: &'static str,
    padrao: Padrao,
    depende: Option<&'static str>,
) -> Modulo {
    Modulo { grupo, id, nome, texto, padrao, depende, areas: &[] }
}

use Padrao::{Desligado, EmBreve, Fixo, Ligado, Teste};

/// Quem receita remédio. As outras áreas não veem alergia na receita, validade nem via.
pub const RECEITA: &[&str] = crate::areas::RECEITAM;
const DE_SESSAO: &[&str] =
    &["psicologia", "fisioterapia", "fono", "terapia_ocupacional", "estetica", "podologia"];
const DE_PACOTE: &[&str] =
    &["psicologia", "fisioterapia", "fono", "terapia_ocupacional", "estetica", "odonto", "nutricao"];
const DE_CASA: &[&str] = &[
    "nutricao",
    "veterinaria",
    "psicologia",
    "fisioterapia",
    "fono",
    "terapia_ocupacional",
    "estetica",
    "podologia",
];
const DE_FOTO: &[&str] = &["nutricao", "veterinaria", "fisioterapia", "estetica", "podologia"];
const DE_MATERIAL: &[&str] = &["medica", "odonto", "veterinaria", "estetica", "podologia"];
const DE_SALA: &[&str] = &["medica", "odonto", "veterinaria", "fisioterapia", "estetica", "podologia"];
/// Quem atende sem sala de procedimento: da vigilância, só os papéis que vencem.
const SEM_SALA: &[&str] = &["nutricao", "psicologia", "fono", "terapia_ocupacional"];
const DE_GENTE: &[&str] = &[
    "medica",
    "odonto",
    "nutricao",
    "psicologia",
    "fisioterapia",
    "fono",
    "terapia_ocupacional",
    "estetica",
    "podologia",
];
/// Onde uma conversa por imagem vale como atendimento e o conselho diz como. Estética e podologia trabalham com a mão na
/// pele, e não achamos regra própria: ficam de fora até alguém da área pedir.
pub const DE_VIDEO: &[&str] = &[
    "medica",
    "odonto",
    "nutricao",
    "veterinaria",
    "psicologia",
    "fisioterapia",
    "fono",
    "terapia_ocupacional",
];
const PEDE_EXAME: &[&str] = &["medica", "odonto", "nutricao", "veterinaria", "fisioterapia", "estetica"];

#[rustfmt::skip]
pub const MODULOS: &[Modulo] = &[
    m("base", "agenda", "Agenda", "Dia, semana, profissionais, salas e lista de espera.", Fixo, None),
    m("base", "prontuario", "Prontuário e evolução", "O histórico do paciente e o atendimento de hoje.", Fixo, None),
    m("base", "documentos", "Documentos", "As folhas com os dados da clínica, prontas para assinar.", Fixo, None),
    m("base", "permissoes", "Permissões e auditoria", "Quem pode o quê e quem fez o quê.", Fixo, None),
    m("base", "repasses", "Repasses", "O que cada profissional tem a receber, linha a linha.", Ligado, None),
    m("base", "whatsapp", "WhatsApp da clínica", "Confirmações e avisos saem do número da clínica.", Ligado, None),
    m("base", "recados", "Equipe e recados", "Conversas, tarefas e passagem do dia.", Ligado, None),
    m("base", "rotinas", "Rotinas", "O trabalho repetido anda sozinho, com freio. Antes de ligar, mostra o que teria feito no passado.", Ligado, None),
    m("base", "estoque", "Estoque", "Entrada, saída, lote e validade.", Ligado, None),
    m("agenda", "previsao_falta", "Risco de falta", "Mostra quem costuma faltar para a recepção ligar antes.", Teste, Some("whatsapp")),
    m("agenda", "atraso_ao_vivo", "Atraso ao vivo", "Quem atende atrasou, a recepção vê quem avisar e o recado já sai escrito.", Fixo, None),
    m("agenda", "duracao_real", "Duração real", "Aprende quanto cada consulta demora e sugere ajustar a grade.", EmBreve, None),
    m("agenda", "encaixe_certo", "Encaixe certo", "Diz onde cabe mais um sem atrasar os outros.", Ligado, None),
    m("agenda", "sinal_reserva", "Sinal na reserva", "O horário só fica garantido depois do Pix.", Desligado, Some("pix")),
    m("agenda", "agendamento_online", "Agendamento pelo link", "O paciente escolhe entre os horários que a clínica abrir.", Desligado, None),
    m("agenda", "painel_chamada", "Senha de chegada", "Quem chega recebe um número, e a recepção chama por ele.", Desligado, None),
    m("agenda", "hora_do_lembrete", "Lembrete na hora boa", "As rotinas mandam no horário em que cada pessoa costuma responder. Precisa do WhatsApp oficial: é das respostas que sai a hora.", Desligado, Some("whatsapp")),
    m("atende", "resumo_antes", "Resumo antes da consulta", "O que mudou desde a última vez, em poucas linhas.", Teste, None),
    m("atende", "ia_escrita", "Organizar as anotações", "Suas notas soltas viram o rascunho da evolução. Cada linha mostra de onde veio, e você escolhe o que entra.", Desligado, None),
    m("atende", "consulta_falada", "Ouvir a consulta", "Com o sim do paciente, a conversa vira rascunho. O som não é guardado.", Desligado, Some("ia_escrita")),
    m("atende", "ditado", "Ditar a evolução", "Você fala e o texto entra na folha. Quem ouve é o serviço de voz do navegador, e o som não fica na Silvea.", Ligado, None),
    m("atende", "alergia_interacao", "Alergia e remédio repetido na receita", "Avisa antes de assinar, nunca decide sozinho.", Ligado, None).de(RECEITA),
    m("atende", "modelos_especialidade", "Modelos por especialidade", "Cada área com sua ficha, sem campos que ninguém usa.", Ligado, None),
    m("atende", "campos_proprios", "Campos da sua clínica", "Crie perguntas novas no prontuário sem pedir a ninguém.", Desligado, None),
    m("atende", "exames_no_tempo", "Exames no tempo", "Cada resultado vira uma linha que mostra a direção.", Fixo, None),
    m("atende", "atalhos", "Atalhos de escrita", "Digite / na evolução e a frase da clínica entra pronta.", Fixo, None),
    m("atende", "parecer", "Parecer de colega", "Peça opinião a outro profissional dentro do prontuário.", EmBreve, None),
    m("paciente", "plano_cuidado", "Plano de cuidado", "O que fazer em casa, passo a passo, no celular.", EmBreve, None),
    m("paciente", "lembrete_remedio", "Lembrete de remédio", "Horários tirados da receita, se o paciente quiser.", EmBreve, Some("whatsapp")).de(RECEITA),
    m("paciente", "envio_exames", "Envio de exames", "O paciente fotografa e o exame chega ao prontuário certo.", Desligado, None).de(PEDE_EXAME),
    m("paciente", "familia", "Família", "Uma pessoa cuida dos horários dos filhos ou dos pais.", Desligado, None).de(DE_GENTE),
    m("paciente", "pix_consulta", "Pagar a consulta pelo celular", "Na consulta particular, a pessoa paga pelo link dela, com a chave Pix da clínica.", Desligado, Some("pix")),
    m("paciente", "resumo_simples", "Consulta em palavras simples", "Um resumo fácil de entender, revisado por quem atendeu.", EmBreve, None),
    m("paciente", "como_foi", "Como foi a consulta", "Uma pergunta depois. Nota baixa avisa a gerente.", Ligado, Some("whatsapp")),
    m("paciente", "email_paciente", "E-mail ao paciente", "Horário marcado, mudado e cancelado, o lembrete da véspera, documento pronto e recibo.", Desligado, None),
    m("paciente", "preferencias", "Do jeito de cada um", "Nome social, melhor horário, cadeira de rodas, intérprete.", Ligado, None).de(DE_GENTE),
    m("paciente", "acessivel", "Letra grande e áudio", "Mensagens e documentos que todo mundo consegue usar.", EmBreve, None),
    m("relacao", "quem_sumiu", "Quem sumiu", "Pacientes que pararam no meio, com o motivo provável.", Teste, None),
    m("relacao", "retorno_no_prazo", "Retorno no prazo", "Quem atendeu pediu 30 dias. A recepção vê quem não marcou.", Ligado, None),
    m("relacao", "caixa_unica", "Caixa de entrada única", "Todas as mensagens num lugar, com um responsável.", Desligado, Some("whatsapp")),
    m("relacao", "respostas_prontas", "Respostas prontas", "Preço, endereço e preparo sem digitar de novo.", Ligado, None),
    m("relacao", "novos_contatos", "Novos contatos", "Quem perguntou, quem marcou e quem ficou sem resposta.", Desligado, None),
    m("relacao", "indicacao", "Quem indicou", "Saiba de onde cada paciente veio e agradeça.", Desligado, None),
    m("relacao", "campanhas", "Campanhas com permissão", "Só recebe quem autorizou, e sair leva um toque.", Desligado, Some("consentimentos")),
    m("relacao", "convite_avaliacao", "Convite para avaliar", "O pedido certo, sem insistir e sem escolher a nota.", EmBreve, Some("whatsapp")),
    m("dinheiro", "pix", "Pix e link de pagamento", "O QR sai com o valor certo e o dinheiro cai direto na conta da clínica.", Ligado, None),
    m("dinheiro", "pix_automatico", "Pix que se confirma sozinho", "O banco da clínica avisa que o Pix caiu e a conta fecha, sem ninguém conferir no aplicativo.", Ligado, Some("pix")),
    m("dinheiro", "nota_fiscal", "Nota de serviço", "A nota nasce do pagamento, no padrão nacional, e a fila cuida do resto.", Desligado, None),
    m("dinheiro", "caixa_conferido", "Caixa conferido", "A recepção conta primeiro, o sistema mostra a diferença depois.", Ligado, None),
    m("dinheiro", "margem", "Margem por procedimento", "Preço, material, repasse e tempo de sala numa conta só.", Ligado, None),
    m("dinheiro", "recurso_glosa", "Contestar o convênio", "O que ele negou (a glosa), com motivo, prazo e a carta já montada.", Desligado, None),
    m("dinheiro", "ia_numeros", "Perguntar aos números", "Escreva a pergunta e o relatório certo se abre. Nenhum número sai da clínica.", Desligado, None),
    m("dinheiro", "previsao_caixa", "Previsão de caixa", "O mês até o fim, com tudo o que já está previsto entrar e sair.", Ligado, None),
    m("dinheiro", "planos", "Planos mensais", "Assinatura do paciente com o que já foi usado.", Desligado, Some("pix")),
    m("dinheiro", "pacotes", "Pacotes de sessões", "Sessões vendidas por um preço só: quantas faltam, o que falta pagar e o que devolver se parar.", Desligado, None).de(DE_PACOTE),
    m("dinheiro", "aprovar_contas", "Contas com aprovação", "Acima de um valor, a direção aprova pelo celular.", Desligado, None),
    m("dinheiro", "pasta_contador", "Pasta do contador", "O dinheiro do mês num arquivo só, conferido antes de sair.", Ligado, None),
    m("equipe", "escala", "Escala e folgas", "Troca de plantão pedida, aceita e refletida na agenda.", Desligado, None),
    m("equipe", "abrir_fechar", "Abrir e fechar a clínica", "A lista da manhã e a da noite, com quem fez.", Ligado, None),
    m("equipe", "equipamentos", "Equipamentos", "Manutenção vencendo bloqueia o uso na agenda.", EmBreve, None),
    m("equipe", "treinamento", "Treinamento no lugar certo", "A explicação aparece na tela em que a dúvida nasce.", EmBreve, None),
    m("equipe", "compras", "Compras", "O estoque pede, três cotações, uma aprovação.", EmBreve, Some("estoque")),
    m("equipe", "metas", "Metas às claras", "Cada pessoa vê a sua, e a equipe vê a de todos.", Desligado, None),
    m("equipe", "vigilancia", "Vigilância em dia", "Temperatura por turno, validades, listas e o que saiu do padrão, prontos para o fiscal.", Desligado, None).de(DE_SALA),
    m("equipe", "papeis_em_dia", "Papéis em dia", "Registro no conselho, CNES, alvará, seguro e certificado, com o aviso antes de vencer.", Desligado, None).de(SEM_SALA),
    m("equipe", "esterilizacao", "Esterilização rastreada", "Do pacote ao paciente, com ciclo, etiqueta e validade.", Desligado, Some("vigilancia")).de(DE_MATERIAL),
    m("equipe", "consertos", "Quebrou, avisou", "Foto do problema, responsável e prazo.", Desligado, None),
    m("seguro", "consentimentos", "Central de consentimentos", "O que cada paciente autorizou, desde quando e como sair.", Ligado, None),
    m("seguro", "acesso_emergencia", "Acesso de emergência", "Abre o prontuário na urgência, com motivo e aviso à direção.", Desligado, None),
    m("seguro", "busca_geral", "Busca de tudo", "Ctrl K acha paciente, tela ou ação.", Ligado, None),
    m("seguro", "faz_para_mim", "Faz para mim", "Escreva ou fale o pedido no Ctrl K. A tela certa abre preenchida, e quem confere e assina é você.", Ligado, Some("busca_geral")),
    m("seguro", "assistente", "Assistente", "Escreva o que precisa. A Silvea faz, responde e entrega o comprovante.", Ligado, Some("faz_para_mim")),
    m("seguro", "ia_conversa", "Assistente com IA", "Quando a frase é difícil, uma IA lê e a Silvea faz. Nome, telefone e documento não saem.", Desligado, Some("assistente")),
    m("seguro", "tela_discreta", "Tela discreta", "Um toque esconde os nomes quando alguém chega no balcão.", Desligado, None),
    m("seguro", "levar_dados", "Levar os dados", "A clínica baixa tudo o que é dela, quando quiser.", Ligado, None),
    m("seguro", "acesso_estranho", "Acesso fora do comum", "Prontuário aberto sem consulta vira pergunta, não acusação.", Teste, None),
    m("seguro", "certificado_nuvem", "Certificado em nuvem", "Quem assina autoriza no celular uma vez, pelo tempo que escolher, e cada papel sai assinado só com o PIN.", Desligado, None),
    m("seguro", "assinar_lote", "Assinar em lote", "Confira a lista e assine tudo de uma vez.", Ligado, None),
    m("seguro", "api", "Ligações", "Chaves, avisos e calendário para outros sistemas, com o registro de tudo que saiu.", Desligado, None),
    m("seguro", "ia_ligada", "Ligar uma IA", "Claude, ChatGPT ou outra conversa com a agenda, e o que ela quer mudar espera uma pessoa.", Desligado, Some("api")),
    m("espec", "infusao", "Infusão", "Prescrição, sala, checagem e folha impressa.", Desligado, None).de(&["medica"]),
    m("espec", "telemedicina", "Telemedicina", "A conversa por vídeo dentro da consulta, sem instalar nada e sem gravar. O paciente entra pelo link do celular.", Desligado, None).de(DE_VIDEO),
    m("espec", "odontograma", "Odontograma", "Dente a dente: feito, planejado e orçado.", EmBreve, None).de(&["odonto"]),
    m("espec", "arcada_3d", "Arcada em 3D", "A boca abre na tela, dente a dente, e o plano vira orçamento.", Desligado, None).de(&["odonto"]),
    m("espec", "mapa_aplicacao", "Mapa de aplicação", "Ponto, produto, lote e quantidade no desenho.", Desligado, None).de(&["estetica"]),
    m("espec", "sessoes_fisio", "Sessões contadas", "O tratamento de dez sessões, com a de hoje, as faltas e quem está acabando.", Desligado, None).de(DE_SESSAO),
    m("espec", "para_casa", "Para casa", "O que fazer entre uma visita e outra, marcado pela pessoa no próprio celular.", Desligado, None).de(DE_CASA),
    m("espec", "nota_sigilosa", "Anotação sigilosa", "Um espaço que só o autor abre.", Desligado, None).de(&["psicologia"]),
    m("espec", "mapa_relacoes", "Mapa das relações", "A família e a rede de apoio num desenho que só o autor abre.", Desligado, None).de(&["psicologia"]),
    m("espec", "boca_garganta", "Boca e garganta", "O corte da boca à garganta, com o que cada parte faz e o que já se pode engolir.", Desligado, None).de(&["fono"]),
    m("espec", "casa_comodos", "A casa por cômodos", "A casa em três dimensões, com o risco e o combinado de cada cômodo.", Desligado, None).de(&["terapia_ocupacional"]),
    m("espec", "calculos", "Contas da consulta", "A filtração do rim, as semanas da gestação e outras, prontas com o que já está na ficha.", Desligado, None).de(&["medica", "nutricao", "veterinaria", "fisioterapia"]),
    m("espec", "crescimento", "Curva de crescimento", "Peso, altura e perímetro no tempo.", EmBreve, None).de(&["medica"]),
    m("espec", "pre_natal", "Pré-natal", "Semanas, exames previstos e cartão da gestante.", EmBreve, None).de(&["medica"]),
    m("espec", "vacinas", "Carteira de vacinas", "Doses, lotes e quem tem dose para tomar.", Desligado, None).de(&["medica", "veterinaria"]),
    m("espec", "nutricao", "Plano alimentar", "Refeições, trocas e lista de compras, com a soma na hora e o plano no celular.", Desligado, None).de(&["nutricao"]),
    m("espec", "grupos", "Grupos", "Academia, box ou turma: todos numa lista, e um plano começado para cada um.", Desligado, Some("nutricao")).de(&["nutricao"]),
    m("espec", "empresas", "Empresas e visitas técnicas", "Restaurante e indústria: o roteiro da vigilância, o que falta acertar e o relatório pronto.", Desligado, None).de(&["nutricao"]),
    m("espec", "veterinaria", "Animais e tutores", "O animal é o paciente, e o tutor recebe o recado e a conta.", Desligado, None).de(&["veterinaria"]),
    m("espec", "internacao", "Internação", "Cada box com o próximo cuidado, e o atrasado na frente.", Desligado, None).de(&["veterinaria"]),
    m("espec", "cirurgia_animal", "Cirurgia e anestesia", "A lista antes de começar, a linha da anestesia e a ficha pronta no fim.", Desligado, None).de(&["veterinaria"]),
    m("espec", "fotos_comparadas", "Fotos em série", "A mesma foto, visita a visita, lado a lado.", Desligado, None).de(DE_FOTO),
    m("espec", "imagens", "Exames de imagem", "O ultrassom e o raio-x saem do aparelho e abrem na consulta, na ficha certa.", Desligado, None).de(&["medica", "odonto", "veterinaria", "fisioterapia"]),
    m("espec", "mapa_pe", "Mapa do pé", "Cada calo, fissura e unha no lugar certo, até sarar.", Desligado, None).de(&["podologia"]),
];

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Ajuste {
    pub modulo: String,
    pub estado: String,
    pub cargos: Vec<String>,
    pub usuarios: Vec<Uuid>,
    pub porcentagem: i16,
    pub versao: i32,
    /// A clínica não alcança: a escolha dela fica guardada e não vale.
    #[sqlx(skip)]
    #[serde(skip)]
    pub fora: Option<Fora>,
}

/// Por que uma clínica não alcança um módulo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fora {
    /// É de outra profissão. Vale antes de tudo: nem o plano nem a exceção o trazem de volta.
    Area,
    /// O plano dela não leva, ou a Silvea tirou. Dá para pedir.
    Plano,
    /// Parado em todas as clínicas.
    Parado,
    /// Está saindo aos poucos e ainda não chegou nela.
    AindaNao,
}

/// Até onde um módulo vai, entre todas as clínicas. Sem linha no banco: todas.
#[derive(Debug, Clone, Serialize, sqlx::FromRow, serde::Deserialize)]
pub struct Alcance {
    pub modulo: String,
    pub alcance: String,
    pub porcentagem: i16,
    pub motivo: Option<String>,
    pub versao: i32,
}

/// A exceção de uma clínica, já sem as vencidas. `plano` é o mesmo que não ter exceção.
#[derive(Debug, Clone, Serialize, sqlx::FromRow, serde::Deserialize)]
pub struct Excecao {
    pub modulo: String,
    pub estado: String,
}

/// O que uma clínica mudou, por módulo.
pub type Ajustes = HashMap<String, Ajuste>;

#[must_use]
pub fn acha(id: &str) -> Option<&'static Modulo> {
    MODULOS.iter().find(|m| m.id == id)
}

/// Porcentagem estável: a mesma pessoa cai sempre do mesmo lado, e cada módulo sorteia de novo. SHA-256 e não
/// o `Hasher` do Rust, que pode mudar de uma versão para outra e trocaria todo mundo de lado na entrega.
fn dentro(clinica: Uuid, modulo: &str, usuario: Uuid, porcentagem: i16) -> bool {
    if porcentagem >= 100 {
        return true;
    }
    let h = Sha256::new().chain_update(clinica).chain_update(modulo).chain_update(usuario).finalize();
    (u32::from_le_bytes([h[0], h[1], h[2], h[3]]) % 100) < u32::try_from(porcentagem).unwrap_or(0)
}

/// Em que ponto da fila esta clínica entra, de 0 a 99. Liberar para 30% alcança quem está abaixo de 30, e subir a
/// porcentagem nunca tira quem já tinha.
#[must_use]
pub fn lugar(clinica: Uuid, modulo: &str) -> i16 {
    let h = Sha256::new().chain_update("clinica").chain_update(modulo).chain_update(clinica).finalize();
    i16::try_from(u32::from_le_bytes([h[0], h[1], h[2], h[3]]) % 100).unwrap_or(0)
}

/// Por que a clínica não alcança o módulo, ou `None` se alcança. A área vem antes de tudo. Parar em todas vence a exceção; a exceção vence o
/// plano e a liberação aos poucos.
#[must_use]
pub fn fora(
    m: &Modulo,
    clinica: Uuid,
    areas: &[String],
    do_plano: &[String],
    alcance: Option<&Alcance>,
    excecao: Option<&Excecao>,
) -> Option<Fora> {
    if !m.serve(areas) {
        return Some(Fora::Area);
    }
    if matches!(m.padrao, Fixo | EmBreve) {
        return None;
    }
    if alcance.is_some_and(|a| a.alcance == "nenhuma") {
        return Some(Fora::Parado);
    }
    match excecao.map(|e| e.estado.as_str()) {
        Some("ligado") => return None,
        Some("fora") => return Some(Fora::Plano),
        _ => {}
    }
    if do_plano.iter().any(|x| x == m.id) {
        return Some(Fora::Plano);
    }
    alcance
        .is_some_and(|a| a.alcance == "parte" && lugar(clinica, m.id) >= a.porcentagem)
        .then_some(Fora::AindaNao)
}

/// Quem atende com conversa e papel não guarda material: o estoque nasce desligado, e a gerência liga se precisar.
#[must_use]
pub fn nasce_desligado(m: &Modulo, areas: &[String]) -> bool {
    m.id == "estoque" && !areas.is_empty() && areas.iter().all(|a| SEM_SALA.contains(&a.as_str()))
}

/// Junta o que a clínica escolheu com o que a Silvea deixa. Quem ganhou o módulo da Silvea e nunca mexeu nele já o
/// encontra ligado; quem desligou por conta própria continua com ele desligado.
#[must_use]
pub fn junta(
    mut proprios: Ajustes,
    clinica: Uuid,
    areas: &[String],
    do_plano: &[String],
    alcances: &[Alcance],
    excecoes: &[Excecao],
) -> Ajustes {
    for m in MODULOS {
        let excecao = excecoes.iter().find(|e| e.modulo == m.id);
        let porque = fora(m, clinica, areas, do_plano, alcances.iter().find(|a| a.modulo == m.id), excecao);
        let dado = porque.is_none() && m.padrao == Desligado && excecao.is_some_and(|e| e.estado == "ligado");
        let nasce = porque.is_none() && excecao.is_none() && nasce_desligado(m, areas);
        if porque.is_none() && !dado && !nasce {
            continue;
        }
        proprios
            .entry(m.id.into())
            .or_insert_with(|| Ajuste {
                modulo: m.id.into(),
                estado: if dado { "ligado" } else { "desligado" }.into(),
                cargos: vec![],
                usuarios: vec![],
                porcentagem: 100,
                versao: 0,
                fora: None,
            })
            .fora = porque;
    }
    proprios
}

/// Os ajustes de uma clínica como valem agora. `tx` já está presa a ela.
///
/// # Errors
/// Quando o banco não responde.
pub async fn le(tx: &mut Tx, clinica: Uuid) -> Resposta<Ajustes> {
    let proprios = sqlx::query_as::<_, Ajuste>(
        "select modulo, estado, cargos, usuarios, porcentagem, versao from modulos_clinica",
    )
    .fetch_all(&mut **tx)
    .await?;
    type Regua = (Vec<String>, Vec<String>, sqlx::types::Json<Vec<Alcance>>, sqlx::types::Json<Vec<Excecao>>);
    let (areas, do_plano, alcances, excecoes): Regua = sqlx::query_as(
        "select coalesce((select a.areas from clinica_areas a), '{}'), \
           coalesce((select fora_do_contrato(c, p) from contratos c join planos p on p.id = c.plano_id), '{}'), \
           (select coalesce(json_agg(r), '[]') from recursos r), \
           (select coalesce(json_agg(x), '[]') from recursos_clinica x \
              where x.ate is null or x.ate >= (now() at time zone 'America/Sao_Paulo')::date)",
    )
    .fetch_one(&mut **tx)
    .await?;
    let proprios = proprios.into_iter().map(|a| (a.modulo.clone(), a)).collect();
    Ok(junta(proprios, clinica, &areas, &do_plano, &alcances, &excecoes))
}

/// O estado na clínica, sem olhar cargo nem pessoa: `ligado`, `teste` ou `desligado`.
#[must_use]
pub fn estado<'a>(ajustes: &'a Ajustes, m: &Modulo) -> &'a str {
    match (m.padrao, ajustes.get(m.id)) {
        (Fixo, _) | (Ligado, None) => "ligado",
        (EmBreve, _) | (Desligado, None) => "desligado",
        (_, Some(a)) if a.fora.is_some() => "desligado",
        (_, Some(a)) => &a.estado,
        (Teste, None) => "teste",
    }
}

/// Sem o módulo de que depende, o outro não funciona: quem tira um tira os que vivem dele. Sai em ordem e sem repetir.
#[must_use]
pub fn com_quem_depende(fora: &[String]) -> Vec<String> {
    let falta = |id: &str| fora.iter().any(|f| f == id);
    let cai = |m: &Modulo| std::iter::successors(Some(m), |m| m.depende.and_then(acha)).any(|m| falta(m.id));
    let mut l: Vec<String> = fora.to_vec();
    l.extend(
        MODULOS.iter().filter(|m| !matches!(m.padrao, Fixo | EmBreve) && cai(m)).map(|m| m.id.to_owned()),
    );
    l.sort_unstable();
    l.dedup();
    l
}

/// Funciona na clínica para ao menos alguém: ligado ou em teste, e com tudo de que depende também.
#[must_use]
pub fn funciona(ajustes: &Ajustes, m: &Modulo) -> bool {
    estado(ajustes, m) != "desligado" && m.depende.and_then(acha).is_none_or(|d| funciona(ajustes, d))
}

/// `area` é a da sessão: quem atende em clínica de duas profissões não usa o módulo da outra.
#[must_use]
pub fn ligado(
    ajustes: &Ajustes,
    id: &str,
    clinica: Uuid,
    usuario: Uuid,
    cargo: Cargo,
    area: Option<&str>,
) -> bool {
    let Some(m) = acha(id) else { return false };
    if area.is_some_and(|a| !m.areas.is_empty() && !m.areas.contains(&a)) {
        return false;
    }
    let proprio = match (m.padrao, ajustes.get(id)) {
        (Fixo, _) => true,
        (EmBreve, _) => false,
        (Ligado | Teste, None) => true,
        (Desligado, None) => false,
        (_, Some(a)) => {
            a.fora.is_none()
                && a.estado != "desligado"
                && (a.usuarios.contains(&usuario)
                    || ((a.cargos.is_empty() || a.cargos.iter().any(|c| c == cargo.nome()))
                        && dentro(clinica, id, usuario, a.porcentagem)))
        }
    };
    proprio && m.depende.is_none_or(|d| ligado(ajustes, d, clinica, usuario, cargo, area))
}

impl App {
    /// # Errors
    /// Quando o banco não responde.
    pub async fn ajustes(&self, clinica: Uuid) -> Resposta<Arc<Ajustes>> {
        if let Some(a) = self.ajustes.get(&clinica).await {
            return Ok(a);
        }
        let epoca = self.epoca();
        let mut tx = self.tx_da_clinica(clinica).await?;
        let a = Arc::new(le(&mut tx, clinica).await?);
        tx.commit().await?;
        self.guarda(&self.ajustes, clinica, a.clone(), epoca).await;
        Ok(a)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ajuste(estado: &str, cargos: &[&str], usuarios: Vec<Uuid>, porcentagem: i16) -> Ajuste {
        Ajuste {
            modulo: String::new(),
            estado: estado.into(),
            cargos: cargos.iter().map(ToString::to_string).collect(),
            usuarios,
            porcentagem,
            versao: 1,
            fora: None,
        }
    }

    #[test]
    fn ids_unicos_e_dependencias_existem() {
        for (i, m) in MODULOS.iter().enumerate() {
            assert!(MODULOS[i + 1..].iter().all(|o| o.id != m.id), "{} repetido", m.id);
            assert!(m.depende.is_none_or(|d| acha(d).is_some()), "{} depende de nada", m.id);
        }
    }

    #[test]
    fn infusao_nasce_desligada_e_liga_por_cargo() {
        let (c, u) = (Uuid::now_v7(), Uuid::now_v7());
        let mut a = Ajustes::new();
        assert!(!ligado(&a, "infusao", c, u, Cargo::Enfermagem, None));
        a.insert("infusao".into(), ajuste("ligado", &["Enfermagem"], vec![], 100));
        assert!(ligado(&a, "infusao", c, u, Cargo::Enfermagem, None));
        assert!(!ligado(&a, "infusao", c, u, Cargo::Recepcao, None));
        a.insert("infusao".into(), ajuste("teste", &["Enfermagem"], vec![u], 0));
        assert!(ligado(&a, "infusao", c, u, Cargo::Recepcao, None), "pessoa escolhida entra mesmo com 0%");
    }

    #[test]
    fn porcentagem_e_estavel_e_perto_do_pedido() {
        let c = Uuid::now_v7();
        let pessoas: Vec<Uuid> = (0..4000).map(|_| Uuid::now_v7()).collect();
        let n = pessoas.iter().filter(|u| dentro(c, "pix", **u, 25)).count();
        assert!((800..1200).contains(&n), "{n}");
        assert!(pessoas.iter().all(|u| dentro(c, "pix", *u, 25) == dentro(c, "pix", *u, 25)));
    }

    #[test]
    fn em_breve_e_fixo_nao_obedecem_ajuste() {
        let (c, u) = (Uuid::now_v7(), Uuid::now_v7());
        let mut a = Ajustes::new();
        a.insert("parecer".into(), ajuste("ligado", &[], vec![], 100));
        a.insert("agenda".into(), ajuste("desligado", &[], vec![], 100));
        assert!(!ligado(&a, "parecer", c, u, Cargo::Gerencia, None));
        assert!(ligado(&a, "agenda", c, u, Cargo::Gerencia, None));
    }

    fn alcance(modulo: &str, alcance: &str, porcentagem: i16) -> Alcance {
        Alcance { modulo: modulo.into(), alcance: alcance.into(), porcentagem, motivo: None, versao: 1 }
    }
    fn excecao(modulo: &str, estado: &str) -> Excecao {
        Excecao { modulo: modulo.into(), estado: estado.into() }
    }

    #[test]
    fn parar_vence_tudo_e_a_excecao_vence_o_plano() {
        let (c, u) = (Uuid::now_v7(), Uuid::now_v7());
        let plano = ["estoque".to_owned(), "infusao".to_owned(), "agenda".to_owned()];
        let liga = |a: &Ajustes, m: &str| ligado(a, m, c, u, Cargo::Gerencia, None);
        let a = junta(Ajustes::new(), c, &[], &plano, &[], &[]);
        assert!(!liga(&a, "estoque") && liga(&a, "agenda"), "a base não sai com o plano");
        let a = junta(
            Ajustes::new(),
            c,
            &[],
            &plano,
            &[],
            &[excecao("estoque", "ligado"), excecao("infusao", "ligado")],
        );
        assert!(liga(&a, "estoque") && liga(&a, "infusao"), "quem ganhou já encontra ligado");
        let mut desligou = Ajustes::new();
        desligou.insert("infusao".into(), ajuste("desligado", &[], vec![], 100));
        let a = junta(desligou, c, &[], &plano, &[], &[excecao("infusao", "ligado")]);
        assert!(!liga(&a, "infusao"), "a escolha da clínica continua valendo");
        let para = [alcance("estoque", "nenhuma", 0), alcance("pix", "nenhuma", 0)];
        let mut a = junta(Ajustes::new(), c, &[], &[], &para, &[excecao("estoque", "ligado")]);
        assert!(!liga(&a, "estoque"));
        assert_eq!(a["estoque"].fora, Some(Fora::Parado));
        a.insert("sinal_reserva".into(), ajuste("ligado", &[], vec![], 100));
        assert!(!liga(&a, "sinal_reserva"), "quem depende do que parou para junto");
    }

    #[test]
    fn o_que_e_de_outra_profissao_nao_entra_nem_com_excecao() {
        let (c, u) = (Uuid::now_v7(), Uuid::now_v7());
        let de = |areas: &[&str], m: &str| {
            let areas: Vec<String> = areas.iter().map(|a| (*a).to_owned()).collect();
            let a = junta(
                HashMap::from([(m.to_owned(), ajuste("ligado", &[], vec![], 100))]),
                c,
                &areas,
                &[],
                &[],
                &[excecao(m, "ligado")],
            );
            (ligado(&a, m, c, u, Cargo::Gerencia, None), a[m].fora)
        };
        for (area, m) in
            [("odonto", "veterinaria"), ("nutricao", "mapa_aplicacao"), ("veterinaria", "arcada_3d")]
        {
            assert_eq!(de(&[area], m), (false, Some(Fora::Area)), "{m} em {area}");
        }
        assert!(de(&["odonto", "estetica"], "mapa_aplicacao").0, "quem atende as duas tem as duas");
        assert!(de(&[], "vacinas").0 && !de(&[], "grupos").0, "sem escolha é médica");
        assert!(de(&["psicologia"], "estoque").0, "o essencial é de todas");
        // Sem ninguém ter escolhido: quem não usa material começa sem estoque, e a escolha da clínica vence.
        let nasce = |areas: &[&str], proprios: Ajustes| {
            let areas: Vec<String> = areas.iter().map(|a| (*a).to_owned()).collect();
            ligado(&junta(proprios, c, &areas, &[], &[], &[]), "estoque", c, u, Cargo::Gerencia, None)
        };
        assert!(!nasce(&["nutricao"], Ajustes::new()) && nasce(&["nutricao", "estetica"], Ajustes::new()));
        assert!(nasce(&["medica"], Ajustes::new()));
        let quis = Ajuste {
            modulo: "estoque".into(),
            estado: "ligado".into(),
            cargos: vec![],
            usuarios: vec![],
            porcentagem: 100,
            versao: 1,
            fora: None,
        };
        assert!(nasce(&["nutricao"], Ajustes::from([("estoque".to_owned(), quis)])));
    }

    /// Área digitada errada esconderia o módulo de todo mundo.
    #[test]
    fn a_area_do_modulo_existe_e_a_de_baixo_vai_junto() {
        for m in MODULOS {
            assert!(m.areas.iter().all(|a| crate::areas::acha(a).is_some()), "{}", m.id);
            if let Some(b) = m.depende.and_then(acha) {
                assert!(b.areas.is_empty() || m.areas.iter().all(|a| b.areas.contains(a)), "{}", m.id);
            }
        }
        for a in crate::areas::AREAS {
            for m in a.modulos {
                assert!(acha(m).is_some_and(|m| m.serve(&[a.id.into()])), "{}: {m}", a.id);
            }
        }
    }

    #[test]
    fn quem_depende_sai_junto() {
        let fora = |l: &[&str]| com_quem_depende(&l.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>());
        assert_eq!(
            fora(&["repasses", "ia_escrita", "repasses"]),
            ["consulta_falada", "ia_escrita", "repasses"]
        );
        assert_eq!(fora(&["consulta_falada"]), ["consulta_falada"], "o outro continua");
        assert!(fora(&[]).is_empty());
    }

    #[test]
    fn liberar_aos_poucos_nunca_tira_de_quem_ja_tinha() {
        let casas: Vec<Uuid> = (0..2000).map(|_| Uuid::now_v7()).collect();
        let m = acha("estoque").unwrap();
        let entra = |p| -> Vec<bool> {
            let a = alcance("estoque", "parte", p);
            casas.iter().map(|c| fora(m, *c, &[], &[], Some(&a), None).is_none()).collect()
        };
        let (dez, trinta) = (entra(10), entra(30));
        assert!(dez.iter().zip(&trinta).all(|(d, t)| !d || *t));
        let n = trinta.iter().filter(|x| **x).count();
        assert!((500..700).contains(&n), "{n}");
        assert!(entra(0).iter().all(|x| !x) && entra(100).iter().all(|x| *x));
    }
}
