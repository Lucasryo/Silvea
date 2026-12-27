//! Quem pode o quê. Uma permissão é um bit: conferir custa uma instrução.

use serde::{Deserialize, Serialize};

macro_rules! permissoes {
    ($($nome:ident = $bit:literal),* $(,)?) => {
        /// O número do bit vai para o banco: nunca reaproveite nem troque um que já saiu.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum Permissao { $($nome = $bit),* }
        impl Permissao {
            pub const TODAS: &[Self] = &[$(Self::$nome),*];
            #[must_use]
            pub fn nome(self) -> &'static str { match self { $(Self::$nome => stringify!($nome)),* } }
        }
    };
}

permissoes! {
    VerAgenda = 0, EditarAgenda = 1, MovimentarFila = 2,
    VerFichaPaciente = 3, EditarPaciente = 4, VerDocumentos = 5,
    VerProntuario = 6, EditarProntuario = 7,
    VenderPacote = 8, VerFinanceiro = 9, EditarFinanceiro = 10,
    VerFaturamento = 11, LancarAtendimento = 12, BaixarGuia = 13, EstornarBaixa = 14, RegistrarGlosa = 15,
    GerenciarLotesTiss = 16, MarcarNaoConformidade = 17, ConfigurarFaturamento = 18,
    DispensarRodadaPendencias = 19, ColherAssinaturaPaciente = 20, GerenciarCampanhas = 21,
    VerIndicadores = 22, DefinirMetas = 23, GerenciarEquipe = 24, GerenciarUsuarios = 25,
    VerAuditoria = 26, AnonimizarDados = 27, Prescrever = 28, ConfigurarModulos = 29,
    ChecarInfusao = 30, DesfazerDosOutros = 31, ReceberNoBalcao = 32,
    GerenciarLigacoes = 33, RegistrarRotina = 34,
}

impl Permissao {
    /// Como a tela de acessos chama cada uma.
    #[must_use]
    pub const fn diz(self) -> &'static str {
        match self {
            Self::VerAgenda => "Ver a agenda",
            Self::EditarAgenda => "Marcar e remarcar",
            Self::MovimentarFila => "Mover a fila",
            Self::VerFichaPaciente => "Ver a ficha",
            Self::EditarPaciente => "Cadastrar e mudar a ficha",
            Self::VerDocumentos => "Abrir os documentos",
            Self::VerProntuario => "Ler o prontuário",
            Self::EditarProntuario => "Escrever no prontuário",
            Self::VenderPacote => "Fazer orçamento",
            Self::VerFinanceiro => "Ver o caixa",
            Self::EditarFinanceiro => "Lançar no caixa",
            Self::VerFaturamento => "Ver os convênios",
            Self::LancarAtendimento => "Lançar atendimento",
            Self::BaixarGuia => "Dar baixa em guia",
            Self::EstornarBaixa => "Estornar uma baixa",
            Self::RegistrarGlosa => "Registrar e recorrer de glosa",
            Self::GerenciarLotesTiss => "Enviar lote ao convênio",
            Self::MarcarNaoConformidade => "Decidir não cobrar",
            Self::ConfigurarFaturamento => "Configurar convênios e preços",
            Self::DispensarRodadaPendencias => "Entrar sem resolver pendências",
            Self::ColherAssinaturaPaciente => "Colher assinatura",
            Self::GerenciarCampanhas => "Cuidar das mensagens",
            Self::VerIndicadores => "Ver os números",
            Self::DefinirMetas => "Definir as metas",
            Self::GerenciarEquipe => "Cuidar da rotina",
            Self::GerenciarUsuarios => "Dar e tirar acessos",
            Self::VerAuditoria => "Ler o histórico",
            Self::AnonimizarDados => "Anonimizar uma ficha",
            Self::Prescrever => "Prescrever e assinar",
            Self::ConfigurarModulos => "Configurar o sistema",
            Self::ChecarInfusao => "Checar a infusão",
            Self::DesfazerDosOutros => "Desfazer o que outra pessoa fez",
            Self::ReceberNoBalcao => "Receber no balcão",
            Self::GerenciarLigacoes => "Ligar a outros sistemas",
            Self::RegistrarRotina => "Registrar a rotina da vigilância",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Permissoes(pub i64);

impl Permissoes {
    #[must_use]
    pub const fn de(lista: &[Permissao]) -> Self {
        let (mut bits, mut i) = (0, 0);
        while i < lista.len() {
            bits |= 1 << lista[i] as i64;
            i += 1;
        }
        Self(bits)
    }
    #[must_use]
    pub const fn tem(self, p: Permissao) -> bool {
        self.0 & (1 << p as i64) != 0
    }
    #[must_use]
    pub fn nomes(self) -> Vec<&'static str> {
        Permissao::TODAS.iter().filter(|p| self.tem(**p)).map(|p| p.nome()).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[sqlx(type_name = "text")]
pub enum Cargo {
    Recepcao,
    Profissional,
    Enfermagem,
    Financeiro,
    Gerencia,
}

impl Cargo {
    #[must_use]
    pub fn nome(self) -> &'static str {
        match self {
            Self::Recepcao => "Recepcao",
            Self::Profissional => "Profissional",
            Self::Enfermagem => "Enfermagem",
            Self::Financeiro => "Financeiro",
            Self::Gerencia => "Gerencia",
        }
    }

    /// O que vale para a pessoa. `atende` diz se ela tem agenda ligada ao próprio acesso.
    ///
    /// A dona que também atende é o caso mais comum na clínica pequena. Ela continua gerente e lê prontuário
    /// enquanto tiver agenda, o que exige registro no conselho. Saiu da agenda, perdeu o acesso no mesmo passo.
    #[must_use]
    pub const fn permissoes(self, mais: i64, menos: i64, atende: bool) -> Permissoes {
        let clinica = match self {
            Self::Gerencia if atende => Self::Profissional.padrao().0,
            _ => 0,
        };
        Permissoes((self.padrao().0 | clinica | mais) & !menos)
    }

    /// O que o cargo já traz. Mudança por pessoa fica em `usuarios.permissoes_mais` e `permissoes_menos`.
    #[must_use]
    pub const fn padrao(self) -> Permissoes {
        use Permissao as P;
        match self {
            Self::Recepcao => Permissoes::de(&[
                P::RegistrarRotina,
                P::VerAgenda,
                P::EditarAgenda,
                P::MovimentarFila,
                P::VerFichaPaciente,
                P::EditarPaciente,
                P::VerDocumentos,
                P::VenderPacote,
                P::LancarAtendimento,
                P::ColherAssinaturaPaciente,
                P::GerenciarCampanhas,
                P::ReceberNoBalcao,
            ]),
            Self::Profissional => Permissoes::de(&[
                P::RegistrarRotina,
                P::VerAgenda,
                P::MovimentarFila,
                P::VerFichaPaciente,
                P::VerProntuario,
                P::EditarProntuario,
                P::VerDocumentos,
                P::ColherAssinaturaPaciente,
                P::Prescrever,
            ]),
            Self::Enfermagem => Permissoes::de(&[
                P::RegistrarRotina,
                P::VerAgenda,
                P::MovimentarFila,
                P::VerFichaPaciente,
                P::VerProntuario,
                P::ColherAssinaturaPaciente,
                P::ChecarInfusao,
            ]),
            Self::Financeiro => Permissoes::de(&[
                P::VerAgenda,
                P::VerFichaPaciente,
                P::VerDocumentos,
                P::VenderPacote,
                P::VerFinanceiro,
                P::EditarFinanceiro,
                P::ReceberNoBalcao,
            ]),
            // Gerência cuida da casa, mas não lê prontuário: dado de saúde é de quem atende.
            Self::Gerencia => Permissoes::de(&[
                P::GerenciarLigacoes,
                P::RegistrarRotina,
                P::VerAgenda,
                P::EditarAgenda,
                P::MovimentarFila,
                P::VerFichaPaciente,
                P::EditarPaciente,
                P::VerDocumentos,
                P::VenderPacote,
                P::VerFinanceiro,
                P::EditarFinanceiro,
                P::VerFaturamento,
                P::LancarAtendimento,
                P::BaixarGuia,
                P::EstornarBaixa,
                P::RegistrarGlosa,
                P::GerenciarLotesTiss,
                P::MarcarNaoConformidade,
                P::ConfigurarFaturamento,
                P::DispensarRodadaPendencias,
                P::ColherAssinaturaPaciente,
                P::GerenciarCampanhas,
                P::VerIndicadores,
                P::DefinirMetas,
                P::GerenciarEquipe,
                P::GerenciarUsuarios,
                P::VerAuditoria,
                P::AnonimizarDados,
                P::ConfigurarModulos,
                P::DesfazerDosOutros,
                P::ReceberNoBalcao,
            ]),
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn cada_permissao_tem_um_bit_so_dela() {
        let soma: i64 = Permissao::TODAS.iter().map(|p| 1i64 << *p as i64).sum();
        assert_eq!(soma, Permissoes::de(Permissao::TODAS).0);
        assert_eq!(Permissoes::de(Permissao::TODAS).nomes().len(), Permissao::TODAS.len());
    }

    #[test]
    fn a_tela_e_o_servidor_dizem_o_mesmo_nome() {
        let tela = include_str!("../../../../web/src/acesso/permissoes.ts");
        for p in Permissao::TODAS.iter().filter(|p| **p != Permissao::Prescrever) {
            assert!(tela.contains(&format!("'{}'", p.diz())), "{}", p.nome());
        }
    }

    #[test]
    fn gerencia_nao_le_prontuario_nem_prescreve() {
        let g = Cargo::Gerencia.padrao();
        assert!(!g.tem(Permissao::VerProntuario) && !g.tem(Permissao::Prescrever));
        assert!(g.tem(Permissao::GerenciarUsuarios));
    }

    #[test]
    fn so_a_enfermagem_checa_infusao_por_padrao() {
        for c in [Cargo::Recepcao, Cargo::Profissional, Cargo::Financeiro, Cargo::Gerencia] {
            assert!(!c.padrao().tem(Permissao::ChecarInfusao));
        }
        assert!(Cargo::Enfermagem.padrao().tem(Permissao::ChecarInfusao));
    }
}
