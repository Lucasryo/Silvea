//! A guia do convênio em papel: consulta e serviço (SP/SADT), na ordem de campos do Padrão TISS, Componente de Conteúdo e
//! Estrutura 202511, da ANS. Quem preenche é quem chama: aqui só se desenha.

use serde::Serialize;

/// Um maço de guias da mesma operadora, uma por folha, com ou sem a folha de rosto.
#[derive(Debug, Clone, Serialize)]
pub struct Guias {
    pub operadora: String,
    pub rosto: Option<Rosto>,
    pub guias: Vec<Guia>,
}

/// O que vai no maço e quanto soma.
#[derive(Debug, Clone, Serialize)]
pub struct Rosto {
    /// "Atendimentos de 21/12/2026" ou "Entregue em 21/12/2026, protocolo 123".
    pub resumo: String,
    pub linhas: Vec<LinhaDoRosto>,
    /// A soma, já escrita.
    pub total: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinhaDoRosto {
    pub numero: String,
    pub paciente: String,
    pub carteira: String,
    pub dia: String,
    pub servico: String,
    pub valor: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Guia {
    pub titulo: String,
    pub numero: String,
    pub secoes: Vec<SecaoDaGuia>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SecaoDaGuia {
    /// Vazio no alto da guia, que não tem título.
    pub titulo: String,
    pub linhas: Vec<Vec<CampoDaGuia>>,
    /// Quantas linhas vazias, iguais à última, a guia ainda tem.
    pub repete: u8,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct CampoDaGuia {
    pub n: String,
    pub nome: String,
    pub valor: String,
    /// Em partes da linha.
    pub largura: u8,
    /// Lugar de assinar: a caixa é mais alta.
    pub assina: bool,
    /// A guia não vale sem ele, e ele está vazio: o papel diz, e sobra lugar para escrever à mão.
    pub falta: bool,
}
