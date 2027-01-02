//! O que a Silvea precisa de quem cobra, dito sem o nome de ninguém. Trocar de fornecedor é escrever outro arquivo como
//! `stripe.rs` com estas mesmas funções.

use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Falha {
    /// Em português, sem segredo e sem dado de quem paga. Vai para o painel.
    pub porque: String,
    /// Tentar de novo não adianta.
    pub de_vez: bool,
}
pub type Volta<T> = Result<T, Falha>;

/// O que foi pedido não existe na conta de quem cobra: apagaram lá, ou a chave agora é de outra conta.
pub(super) const NAO_TEM: &str = "o Stripe não tem o que foi pedido";
impl Falha {
    pub fn nao_tem(&self) -> bool {
        self.porque == NAO_TEM
    }
}

pub struct NovoCliente {
    pub clinica: Uuid,
    pub nome: String,
    pub email: Option<String>,
    /// O que não existe mais lá, e que este substitui.
    pub no_lugar: Option<String>,
}

/// A página de pagamento que vai ser aberta. O preço vai dito aqui, e não mora no fornecedor.
pub struct Pedido {
    /// Também é a chave que impede duas páginas pelo mesmo clique.
    pub tentativa: Uuid,
    pub cliente: String,
    pub plano: String,
    /// Centavos por mês.
    pub valor: i64,
    /// Com desconto, por quantas cobranças ele vale e quanto fica depois. A pessoa lê isto antes de pagar.
    pub desconto: Option<(u16, i64)>,
    /// A primeira cobrança. `None` é na hora. Quem chama já conferiu que está a mais de 48 horas.
    pub comeca: Option<OffsetDateTime>,
    pub deu_certo: String,
    pub desistiu: String,
}

pub struct Pagina {
    pub fora: String,
    pub ir: String,
    pub expira_em: OffsetDateTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComoFicou {
    Aberta,
    /// Terminou. Traz o número da assinatura, que ainda se lê com `assinatura`.
    Assinou(String),
    Venceu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situacao {
    /// Assinou e o primeiro pagamento ainda não entrou.
    Espera,
    /// A primeira cobrança é adiante.
    Marcada,
    Ativa,
    Atrasada,
    Cancelada,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Como {
    Cartao,
    Boleto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SituacaoDaFatura {
    Aberta,
    Paga,
    Devolvida,
    Contestada,
    Perdida,
}

#[derive(Debug, Clone)]
pub struct Fatura {
    pub fora: String,
    pub valor: i64,
    /// Quanto dela já voltou para quem pagou. Devolvida inteira, é o valor.
    pub devolvido: i64,
    pub situacao: SituacaoDaFatura,
    pub de: Date,
    pub ate: Date,
    /// Só a diferença de um plano que subiu no meio do mês: soma com a mensalidade do mesmo período.
    pub acerto: bool,
    pub paga_em: Option<Date>,
    pub ver: Option<String>,
}

/// A assinatura inteira como está agora lá fora. Os dias são de Brasília.
#[derive(Debug, Clone)]
pub struct Foto {
    pub fora: String,
    pub cliente: String,
    pub situacao: Situacao,
    pub valor: i64,
    pub como: Option<Como>,
    /// Os quatro últimos números do cartão.
    pub final_do_cartao: Option<String>,
    pub pago_ate: Option<Date>,
    pub cobra_em: Option<Date>,
    /// Vale até este dia. Numa `Cancelada`, o dia em que terminou.
    pub cancela_em: Option<Date>,
    /// O período de agora termina neste dia, tenha sido pago ou não.
    pub vira_em: Option<Date>,
    /// A última troca de plano que valeu lá fora.
    pub mudanca: Option<Uuid>,
    /// Da mais nova para a mais velha, até doze.
    pub faturas: Vec<Fatura>,
}

/// A assinatura agora, no que interessa a quem vai trocar de plano.
#[derive(Debug, Clone)]
pub struct Agora {
    pub fora: String,
    /// A linha que se troca, com o produto e o preço que ela tem.
    pub linha: String,
    pub produto: String,
    pub valor: i64,
    /// Ainda nos dias grátis: nada foi cobrado.
    pub testa: bool,
    /// Termina, ou já terminou.
    pub para: bool,
    pub vira: OffsetDateTime,
}

/// Uma troca de plano. O número dela é a chave, e fica escrito na assinatura: é por ele que se sabe que valeu.
pub struct Troca {
    pub id: Uuid,
    /// O que a pessoa lê no recibo.
    pub nome: String,
    pub valor: i64,
    /// Cobra já a diferença, contada desta hora. `None` só passa a valer na próxima cobrança.
    pub cobra: Option<OffsetDateTime>,
}

/// Como terminou um pedido que mexe em dinheiro.
pub enum NaoTrocou {
    /// O cartão não passou, e lá nada mudou.
    Cartao,
    /// Recusado antes de cobrar: nada mudou.
    Recusado(Falha),
    /// Não se sabe. A próxima pergunta responde.
    Talvez(Falha),
}

/// O que se aproveita de um aviso: que chegou, e de quem perguntar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aviso {
    pub evento: String,
    pub tipo: String,
    pub cliente: Option<String>,
}
