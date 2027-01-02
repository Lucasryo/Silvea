//! O que cada papel precisa saber. Data, dinheiro e dia entram como tipo e saem escritos do jeito certo.

use serde::{Serialize, Serializer};
use time::{Date, OffsetDateTime, Time};

use crate::escrita;

/// Um papel pronto para desenhar.
#[derive(Debug, Clone)]
pub struct Folha {
    pub timbre: Timbre,
    pub formato: Formato,
    /// Escrito atravessado em todas as páginas, como "rascunho".
    pub marca: Option<String>,
    /// O que muda a leitura da folha inteira, como "registro feito no paciente errado". Sai no alto de todas as páginas.
    pub aviso: Option<String>,
    pub conferencia: Option<Conferencia>,
    /// Na hora da clínica.
    pub emitido_em: OffsetDateTime,
    pub peca: Peca,
}

/// Quem é a clínica, em texto, como a norma pede. A marca do papel é sempre a do Silvea.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Timbre {
    pub nome: String,
    pub subtitulo: Option<String>,
    /// Só números e letras. O papel põe ponto e barra.
    #[serde(serialize_with = "escrita::cnpj")]
    pub cnpj: Option<String>,
    pub cnes: Option<String>,
    pub endereco: Option<String>,
    pub telefone: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Formato {
    #[default]
    A4,
    A4Deitado,
    A5,
    /// Papel térmico de 80 mm, com a altura do que estiver escrito.
    Bobina,
    /// Rolo de etiqueta de 60 por 40 mm, uma por página. Só a peça de etiquetas usa.
    Etiqueta,
}

/// Onde e como conferir o papel. O QR abre `endereco`; o segredo só vai escrito.
#[derive(Debug, Clone, Serialize)]
pub struct Conferencia {
    /// `https://lumiar.exemplo/c/7KQ2M9XH`, sem mais nada: o validador do ITI acrescenta o resto.
    pub endereco: String,
    pub codigo: String,
    pub segredo: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Paciente {
    pub nome: String,
    #[serde(serialize_with = "escrita::cpf")]
    pub cpf: Option<String>,
    #[serde(serialize_with = "escrita::data_talvez")]
    pub nascimento: Option<Date>,
    /// Anos completos no dia do papel. [`idade`] faz a conta.
    pub idade: Option<u16>,
    /// "3 meses": criança e filhote não têm ano para contar. Vale no lugar de `idade` quando vem.
    pub idade_escrita: Option<String>,
    pub sexo: Option<String>,
    /// "Gato, siamês". Só animal tem.
    pub especie: Option<String>,
    /// O último medido, com a data: "4,2 kg, medido em 12/12/2026". Só animal tem.
    pub peso: Option<String>,
    /// Do tutor, quando o paciente é animal.
    pub endereco: Option<String>,
    pub telefone: Option<String>,
    pub tutor: Option<String>,
    #[serde(serialize_with = "escrita::cpf")]
    pub tutor_cpf: Option<String>,
}

/// Anos completos.
#[must_use]
pub fn idade(nascimento: Date, hoje: Date) -> u16 {
    let fez = (hoje.month() as u8, hoje.day()) >= (nascimento.month() as u8, nascimento.day());
    u16::try_from(hoje.year() - nascimento.year() - i32::from(!fez)).unwrap_or(0)
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Profissional {
    pub nome: String,
    /// "CRM 123456 SP".
    pub conselho: Option<String>,
    /// "Cardiologia, RQE 45678".
    pub especialidade: Option<String>,
    pub contato: Option<String>,
    pub endereco: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(tag = "modo", rename_all = "snake_case")]
pub enum Assinatura {
    /// Linha para a caneta.
    #[default]
    AMao,
    /// Só quando o arquivo vai mesmo ser assinado com certificado logo depois.
    Digital {
        titular: String,
        #[serde(serialize_with = "escrita::momento")]
        em: OffsetDateTime,
    },
    Nenhuma,
}

/// Linha a mais para assinar à mão, embaixo da principal.
#[derive(Debug, Clone, Serialize)]
pub struct Linha {
    pub nome: Option<String>,
    pub papel: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Par {
    /// Vazio sai só o valor.
    pub rotulo: String,
    pub valor: String,
}

impl Par {
    #[must_use]
    pub fn novo(rotulo: impl Into<String>, valor: impl Into<String>) -> Self {
        Self { rotulo: rotulo.into(), valor: valor.into() }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Secao {
    pub titulo: String,
    /// Linha que começa com `- ` vira item de lista.
    pub texto: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Peca {
    Receita(Receita),
    Atestado(Atestado),
    /// Laudo e relatório médico.
    Laudo(Laudo),
    PedidoExame(PedidoExame),
    Encaminhamento(Encaminhamento),
    Orientacoes(Orientacoes),
    /// Termo e qualquer documento de texto livre.
    Texto(Texto),
    Infusao(Infusao),
    Comprovante(Comprovante),
    AgendaDia(AgendaDia),
    AgendaSemana(AgendaSemana),
    FichaPaciente(FichaPaciente),
    FichaAtendimento(FichaAtendimento),
    Recibo(Recibo),
    ReciboAnual(ReciboAnual),
    Orcamento(Orcamento),
    Repasse(Repasse),
    Estorno(Estorno),
    Relatorio(Relatorio),
    Etiquetas(Etiquetas),
    Anestesia(Anestesia),
    Guias(crate::Guias),
}

// Clínico

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoReceita {
    #[default]
    Simples,
    /// Antibiótico: tem prazo e a farmácia anota o que entregou.
    Antimicrobiano,
    /// Portaria 344, listas C1 e C5 e os adendos: quadro de comprador e de fornecedor.
    ControleEspecial,
    /// Prática, exercício e encaminhamento, sem remédio. Não vai à farmácia.
    Cuidado,
}

#[derive(Debug, Clone, Serialize)]
pub struct Receita {
    pub receita: TipoReceita,
    pub paciente: Paciente,
    pub profissional: Profissional,
    pub itens: Vec<ItemReceita>,
    pub orientacao: Option<String>,
    /// "Vale por 30 dias". Vem do ajuste da clínica.
    pub validade: Option<String>,
    /// Uma folha para cada: "1ª via, fica na farmácia". Vazio sai uma só, sem nome.
    pub vias: Vec<String>,
    pub assinatura: Assinatura,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemReceita {
    pub nome: String,
    /// "21 cápsulas" ou "uso contínuo".
    pub quantidade: Option<String>,
    pub instrucao: String,
    pub nota: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Atestado {
    pub atestado: TipoAtestado,
    pub paciente: Paciente,
    pub profissional: Profissional,
    pub observacao: Option<String>,
    /// Só com a autorização do paciente. Sem ela, o papel diz que o CID ficou de fora a pedido dele.
    pub cid: Option<String>,
    pub assinatura: Assinatura,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "qual", rename_all = "snake_case")]
pub enum TipoAtestado {
    Afastamento {
        #[serde(serialize_with = "escrita::dias")]
        dias: u16,
        #[serde(serialize_with = "escrita::data")]
        desde: Date,
        #[serde(serialize_with = "escrita::data")]
        ate: Date,
    },
    Comparecimento {
        #[serde(serialize_with = "escrita::data")]
        dia: Date,
        #[serde(serialize_with = "escrita::hora")]
        chegou: Time,
        #[serde(serialize_with = "escrita::hora_talvez")]
        saiu: Option<Time>,
        /// "consulta médica".
        para: String,
    },
    Acompanhante {
        nome: String,
        #[serde(serialize_with = "escrita::cpf")]
        cpf: Option<String>,
        /// "mãe".
        relacao: Option<String>,
        #[serde(serialize_with = "escrita::data")]
        dia: Date,
        #[serde(serialize_with = "escrita::hora")]
        chegou: Time,
        #[serde(serialize_with = "escrita::hora_talvez")]
        saiu: Option<Time>,
    },
    Aptidao {
        /// "a prática de atividade física".
        para: String,
        /// Vazio quando não há nenhuma.
        restricoes: Option<String>,
        #[serde(serialize_with = "escrita::data_talvez")]
        vale_ate: Option<Date>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Laudo {
    /// "Laudo de ecocardiograma" ou "Relatório médico".
    pub titulo: String,
    pub paciente: Paciente,
    pub profissional: Profissional,
    pub dados: Vec<Par>,
    pub medidas: Vec<Medida>,
    pub secoes: Vec<Secao>,
    pub conclusao: Option<String>,
    pub assinatura: Assinatura,
}

#[derive(Debug, Clone, Serialize)]
pub struct Medida {
    pub nome: String,
    pub valor: String,
    pub referencia: Option<String>,
    /// Fora da referência: sai em negrito com o aviso escrito, nunca só na cor.
    pub fora: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PedidoExame {
    pub paciente: Paciente,
    pub profissional: Profissional,
    pub itens: Vec<ItemExame>,
    pub indicacao: Option<String>,
    pub cid: Option<String>,
    pub urgente: bool,
    /// "Jejum de 8 horas".
    pub preparo: Vec<String>,
    pub assinatura: Assinatura,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemExame {
    pub nome: String,
    /// Código da tabela, quando houver.
    pub codigo: Option<String>,
    pub nota: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Encaminhamento {
    pub para: String,
    pub paciente: Paciente,
    pub profissional: Profissional,
    pub prioridade: Option<String>,
    pub motivo: String,
    pub secoes: Vec<Secao>,
    pub cid: Option<String>,
    pub assinatura: Assinatura,
}

#[derive(Debug, Clone, Serialize)]
pub struct Orientacoes {
    pub titulo: String,
    pub paciente: Paciente,
    pub profissional: Profissional,
    pub passos: Vec<Secao>,
    /// Sinais para voltar ou procurar o pronto-socorro.
    pub alerta: Vec<String>,
    pub contato: Option<String>,
    pub assinatura: Assinatura,
}

#[derive(Debug, Clone, Serialize)]
pub struct Texto {
    pub titulo: String,
    /// Uma linha embaixo do título.
    pub resumo: Option<String>,
    pub paciente: Option<Paciente>,
    pub profissional: Option<Profissional>,
    pub texto: String,
    pub secoes: Vec<Secao>,
    pub assinatura: Assinatura,
    pub assinam: Vec<Linha>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Infusao {
    /// "PRE 2026/0418".
    pub numero: Option<String>,
    pub paciente: Paciente,
    pub profissional: Profissional,
    pub alergias: Vec<String>,
    /// Sem alergia: o dia em que a pessoa disse que não tem. Vazio, o papel diz que a ficha não tem nenhuma e manda perguntar.
    pub alergia_negada: Option<String>,
    pub indicacao: Option<String>,
    pub orientacao: Option<String>,
    pub itens: Vec<ItemInfusao>,
    /// "1 h 25 min, das 09:30 às 10:55".
    pub tempo: Option<String>,
    /// "2. Cetoprofeno: paciente recusou". Vazio deixa linhas para escrever à mão.
    pub nao_feitos: Vec<String>,
    /// Parada antes do fim, com o motivo.
    pub suspensa: Option<String>,
    pub assinatura: Assinatura,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemInfusao {
    pub nome: String,
    /// "em SF 0,9%, 100 mL".
    pub preparo: Option<String>,
    /// "EV, 20 min".
    pub via: String,
    /// "100 gotas/min".
    pub ritmo: Option<String>,
    /// "09:30". Vazio quando é só se precisar.
    pub previsto: Option<String>,
    /// Já checado na tela: "09:32" e quem fez. Vazio deixa o quadro para a caneta.
    pub feito: Option<Feito>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Feito {
    /// Hora em que foi feito, ou o motivo de não ter sido.
    pub quando: String,
    pub quem: String,
}

// Recepção

#[derive(Debug, Clone, Serialize)]
pub struct Comprovante {
    pub paciente: String,
    #[serde(serialize_with = "escrita::data_longa")]
    pub dia: Date,
    #[serde(serialize_with = "escrita::hora")]
    pub hora: Time,
    pub atendimento: String,
    pub profissional: String,
    pub local: Option<String>,
    pub preparo: Vec<String>,
    /// "Precisa remarcar? Avise até a véspera."
    pub recado: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Marcado {
    #[serde(serialize_with = "escrita::hora")]
    pub hora: Time,
    #[serde(serialize_with = "escrita::hora_talvez")]
    pub fim: Option<Time>,
    /// "Horário livre" ou "Bloqueado" quando não há paciente.
    pub nome: String,
    pub detalhe: Option<String>,
    pub tipo: Option<String>,
    pub situacao: Option<String>,
    /// Sai na coluna de anotações, quando quem imprime pede.
    pub nota: Option<String>,
    /// Sai apagado: livre, bloqueado ou cancelado.
    pub apagado: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgendaDia {
    #[serde(serialize_with = "escrita::data_longa")]
    pub dia: Date,
    /// Uma lista por profissional. Cada uma começa em folha nova.
    pub agendas: Vec<AgendaDe>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgendaDe {
    pub profissional: String,
    pub sala: Option<String>,
    /// "Feriado: Natal". Sai antes da lista.
    pub recado: Option<String>,
    pub marcados: Vec<Marcado>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AgendaSemana {
    /// Uma semana por profissional. Cada uma começa em folha nova.
    pub agendas: Vec<SemanaDe>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SemanaDe {
    pub profissional: String,
    pub sala: Option<String>,
    pub dias: Vec<DiaDaSemana>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiaDaSemana {
    #[serde(serialize_with = "escrita::data_curta")]
    pub dia: Date,
    /// "Feriado".
    pub recado: Option<String>,
    pub marcados: Vec<Marcado>,
}

/// Sem paciente sai em branco, com linha para escrever à mão.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FichaPaciente {
    pub paciente: Option<Paciente>,
    pub email: Option<String>,
    pub convenio: Option<String>,
    pub contato: Option<String>,
    /// Vazio quando quem imprime não pode ver: o papel não fala do assunto. "Ninguém perguntou" seria mentira.
    pub saude: Option<Saude>,
    pub outros: Vec<Par>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Saude {
    pub alergias: Vec<String>,
    /// Sem alergia: o dia em que a pessoa disse que não tem. Vazio, o papel diz que a ficha não tem nenhuma e manda perguntar.
    pub alergia_negada: Option<String>,
    pub remedios: Vec<String>,
}

/// Sem paciente sai em branco.
#[derive(Debug, Clone, Default, Serialize)]
pub struct FichaAtendimento {
    pub paciente: Option<Paciente>,
    pub profissional: Option<String>,
    pub alergias: Vec<String>,
    /// Quem imprime não pode ver alergia: a folha manda conferir, porque em branco pareceria que não há.
    pub alergias_fora: bool,
    /// Sem alergia: o dia em que a pessoa disse que não tem. Vazio, o papel diz que a ficha não tem nenhuma e manda perguntar.
    pub alergia_negada: Option<String>,
    pub convenio: Option<String>,
    /// Quadros para anotar: "Pressão", "Peso".
    pub medidas: Vec<String>,
}

// Dinheiro. Tudo em centavos.

/// Quem recebe o dinheiro sem CNPJ. O CPF dele só existe aqui: recibo, recibo anual e comprovante de estorno.
#[derive(Debug, Clone, Serialize)]
pub struct Recebedor {
    pub nome: String,
    #[serde(serialize_with = "escrita::cpf")]
    pub cpf: Option<String>,
    /// "CRM 123456 SP".
    pub registro: Option<String>,
    /// Quanto foi dele, quando mais de uma pessoa recebeu no mesmo papel.
    #[serde(serialize_with = "escrita::talvez_reais")]
    pub valor: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recibo {
    pub numero: String,
    pub segunda_via: bool,
    /// Quem pagou.
    pub de: String,
    #[serde(serialize_with = "escrita::cpf")]
    pub cpf: Option<String>,
    /// Quando quem pagou não é o paciente.
    pub paciente: Option<String>,
    #[serde(serialize_with = "escrita::reais")]
    pub valor: i64,
    pub itens: Vec<ItemDinheiro>,
    /// "Pix" e quanto.
    pub formas: Vec<ItemDinheiro>,
    #[serde(serialize_with = "escrita::data")]
    pub pago_em: Date,
    pub profissional: Option<Profissional>,
    /// Quem recebeu.
    pub por: String,
    /// Só do que entrou no CPF. Duas pessoas atenderam, cada uma com a parte dela.
    pub recebedores: Vec<Recebedor>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemDinheiro {
    pub nome: String,
    #[serde(serialize_with = "escrita::reais")]
    pub valor: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReciboAnual {
    pub ano: i32,
    pub de: String,
    #[serde(serialize_with = "escrita::cpf")]
    pub cpf: Option<String>,
    /// Uma para cada um que recebeu: é assim que a Receita pede na declaração.
    pub partes: Vec<ParteDoAno>,
    #[serde(serialize_with = "escrita::reais")]
    pub total: i64,
    pub por: String,
}

/// O que entrou num CNPJ ou no CPF de uma pessoa, naquele ano.
#[derive(Debug, Clone, Serialize)]
pub struct ParteDoAno {
    pub recebedor: Option<Recebedor>,
    #[serde(serialize_with = "escrita::cnpj")]
    pub cnpj: Option<String>,
    pub pagamentos: Vec<Pagamento>,
    #[serde(serialize_with = "escrita::reais")]
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Pagamento {
    #[serde(serialize_with = "escrita::data")]
    pub dia: Date,
    pub paciente: String,
    pub o_que: String,
    pub profissional: Option<String>,
    pub recibo: Option<String>,
    #[serde(serialize_with = "escrita::reais")]
    pub valor: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Orcamento {
    pub numero: Option<String>,
    /// "Aceito em 21/12/2026". Fica embaixo do título.
    pub situacao: Option<String>,
    pub paciente: Paciente,
    pub profissional: Option<String>,
    pub itens: Vec<ItemOrcamento>,
    #[serde(serialize_with = "escrita::reais")]
    pub soma: i64,
    #[serde(serialize_with = "escrita::reais")]
    pub desconto: i64,
    #[serde(serialize_with = "escrita::reais")]
    pub total: i64,
    /// "3 vezes de R$ 400,00 no cartão".
    pub formas: Vec<String>,
    #[serde(serialize_with = "escrita::data_talvez")]
    pub vale_ate: Option<Date>,
    pub observacao: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemOrcamento {
    pub nome: String,
    /// "Dente 26" ou o que explica o item.
    pub detalhe: Option<String>,
    pub vezes: u32,
    #[serde(serialize_with = "escrita::reais")]
    pub valor: i64,
    #[serde(serialize_with = "escrita::reais")]
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Repasse {
    pub profissional: Profissional,
    /// "Dezembro de 2026".
    pub periodo: String,
    /// "50% de consulta e 40% de procedimento, sobre o recebido".
    pub regra: Option<String>,
    pub linhas: Vec<LinhaRepasse>,
    #[serde(serialize_with = "escrita::reais")]
    pub produzido: i64,
    /// Taxa, material, falta. Negativo diminui.
    pub ajustes: Vec<ItemDinheiro>,
    #[serde(serialize_with = "escrita::reais")]
    pub total: i64,
    /// "Pago em 28/12/2026 por Pix".
    pub situacao: Option<String>,
    /// O que ainda não está na conta, como dinheiro que não entrou.
    pub notas: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinhaRepasse {
    #[serde(serialize_with = "escrita::data")]
    pub dia: Date,
    pub paciente: String,
    pub o_que: String,
    #[serde(serialize_with = "escrita::reais")]
    pub recebido: i64,
    /// "50%".
    pub parte: String,
    #[serde(serialize_with = "escrita::reais")]
    pub valor: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Estorno {
    pub numero: String,
    pub para: String,
    #[serde(serialize_with = "escrita::cpf")]
    pub cpf: Option<String>,
    #[serde(serialize_with = "escrita::reais")]
    pub valor: i64,
    /// "Recibo 2026/01482, de 18/12/2026".
    pub de_que: String,
    pub motivo: String,
    pub forma: String,
    pub prazo: Option<String>,
    /// Quem pediu e quem autorizou.
    pub pedido_por: String,
    pub autorizado_por: Option<String>,
    pub recebedores: Vec<Recebedor>,
}

// Relatório de qualquer assunto

#[derive(Debug, Clone, Serialize)]
pub struct Relatorio {
    pub titulo: String,
    /// "Segunda, 21/12/2026".
    pub periodo: Option<String>,
    pub filtros: Vec<Par>,
    pub numeros: Vec<Numero>,
    pub quadros: Vec<Quadro>,
    /// O que cada número quer dizer.
    pub definicoes: Vec<Par>,
    /// Quem tirou o relatório.
    pub por: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Numero {
    pub rotulo: String,
    pub valor: Celula,
    /// "Acumulado: 412" ou "12% a mais que ontem".
    pub detalhe: Option<String>,
}

/// A ficha anestésica: quem é, o gráfico da linha inteira, o que foi dado, o que aconteceu e quem assina.
#[derive(Debug, Clone, Serialize)]
pub struct Anestesia {
    pub nome: String,
    pub procedimento: String,
    /// Espécie, tutor, peso, risco, jejum: o que se confere antes.
    pub dados: Vec<Par>,
    /// Vai na tarja preta. Vazio não desenha.
    pub alergias: Vec<String>,
    pub grafico: Option<Grafico>,
    pub quadros: Vec<Quadro>,
    pub descricao: Option<String>,
    /// Quem encerrou. Sem isto a folha não tem onde assinar.
    pub assina: Option<Profissional>,
}

/// Uma faixa por medida, todas na mesma régua de tempo. Cada uma tem a própria escala: coração e temperatura no mesmo
/// eixo escondem um dos dois. Já chega em frações de 0 a 1, com `y` de baixo para cima.
#[derive(Debug, Clone, Serialize)]
pub struct Grafico {
    pub faixas: Vec<Faixa>,
    /// A hora escrita embaixo: `(x, "10:20")`.
    pub horas: Vec<(f32, String)>,
    /// Cada remédio, na hora em que foi dado, com o número dele no quadro.
    pub marcas: Vec<(f32, String)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Faixa {
    pub nome: String,
    pub unidade: String,
    /// Os extremos do que foi medido, que são os da escala.
    pub menor: String,
    pub maior: String,
    pub pontos: Vec<(f32, f32)>,
}

/// Uma por pacote. Em [`Formato::Etiqueta`] sai no rolo; em qualquer outro, uma folha A4 para recortar.
#[derive(Debug, Clone, Serialize)]
pub struct Etiquetas {
    pub itens: Vec<Etiqueta>,
}

/// O que a RDC 15/2012, art. 85, pede no rótulo: produto, lote, data, data limite, método e quem preparou.
#[derive(Debug, Clone, Serialize)]
pub struct Etiqueta {
    pub nome: String,
    /// O lote e a ordem nele: `214-03`.
    pub codigo: String,
    #[serde(serialize_with = "escrita::data")]
    pub data: Date,
    #[serde(serialize_with = "escrita::data")]
    pub limite: Date,
    pub metodo: String,
    pub por: String,
    /// O que o QR abre.
    pub endereco: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Quadro {
    pub titulo: Option<String>,
    pub nota: Option<String>,
    pub colunas: Vec<Coluna>,
    pub linhas: Vec<Vec<Celula>>,
    /// Uma célula por coluna. Fica no fim, depois da última linha.
    pub total: Option<Vec<Celula>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Coluna {
    pub titulo: String,
    pub tipo: Tipo,
    /// Quanto do espaço que sobra ela pega. Zero ocupa só o que precisa.
    pub peso: u8,
}

impl Coluna {
    /// Texto divide o espaço; o resto ocupa só o que precisa.
    #[must_use]
    pub fn nova(titulo: impl Into<String>, tipo: Tipo) -> Self {
        Self { titulo: titulo.into(), tipo, peso: u8::from(tipo == Tipo::Texto) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tipo {
    Texto,
    /// Número, dinheiro, por cento: à direita, com os algarismos alinhados.
    Numero,
    /// Data e hora.
    Quando,
    /// Uma parte do todo, com barra.
    Barra,
}

#[derive(Debug, Clone)]
pub enum Celula {
    Vazio,
    Texto(String),
    Inteiro(i64),
    /// Centavos.
    Dinheiro(i64),
    /// Décimos de por cento: 125 é 12,5%.
    PorCento(i64),
    Data(Date),
    Hora(Time),
}

impl From<&str> for Celula {
    fn from(t: &str) -> Self {
        Self::Texto(t.to_owned())
    }
}

impl Celula {
    /// Como sai no papel.
    #[must_use]
    pub fn por_escrito(&self) -> String {
        match self {
            Self::Vazio => String::new(),
            Self::Texto(t) => t.clone(),
            Self::Inteiro(n) => escrita::inteiro(*n),
            Self::Dinheiro(c) => escrita::em_reais(*c),
            Self::PorCento(d) => escrita::por_cento(*d),
            Self::Data(d) => escrita::em_data(*d),
            Self::Hora(h) => escrita::em_hora(*h),
        }
    }
}

impl Serialize for Celula {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.por_escrito())
    }
}
