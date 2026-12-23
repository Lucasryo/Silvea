//! Os roteiros da visita técnica. Cada item resume um ponto da norma com as nossas palavras e diz onde ele está:
//! quem quer a letra abre o endereço. Só entra item lido no texto oficial da Anvisa.
//!
//! Roteiro publicado não muda: a visita fechada guarda só o id dos itens, e o papel dela sai com estes textos. Norma
//! nova ou item reescrito é outro roteiro, com outro id, e o antigo continua aqui.

use nucleo::{Erro, Resposta};
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Norma {
    pub id: &'static str,
    pub nome: &'static str,
    pub assunto: &'static str,
    pub situacao: &'static str,
    /// Dia em que alguém abriu o texto e viu se continuava valendo.
    pub conferida_em: &'static str,
    pub endereco: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Item {
    pub id: &'static str,
    /// Escrito como fica quando está certo: serve para o que está em ordem e para o que falta.
    pub texto: &'static str,
    pub onde: &'static str,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Grupo {
    pub id: &'static str,
    pub nome: &'static str,
    pub itens: &'static [Item],
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Roteiro {
    pub id: &'static str,
    pub nome: &'static str,
    /// Para quem vale, dito antes de começar.
    pub vale: &'static str,
    /// Os tipos de empresa que começam por ele.
    pub tipos: &'static [&'static str],
    pub norma: Norma,
    pub grupos: &'static [Grupo],
}

impl Roteiro {
    pub fn itens(&self) -> impl Iterator<Item = (&'static Grupo, &'static Item)> {
        self.grupos.iter().flat_map(|g| g.itens.iter().map(move |i| (g, i)))
    }
}

/// O item, venha do roteiro que vier: o id não se repete entre eles.
pub fn item(id: &str) -> Option<&'static Item> {
    ROTEIROS.iter().flat_map(Roteiro::itens).find(|(_, i)| i.id == id).map(|(_, i)| i)
}

/// # Errors
/// `roteiro_desconhecido`.
pub fn acha(id: &str) -> Resposta<&'static Roteiro> {
    ROTEIROS.iter().find(|r| r.id == id).ok_or_else(|| {
        Erro::invalido(
            "roteiro_desconhecido",
            "Este roteiro não existe. Recarregue a tela e escolha de novo.",
        )
    })
}

/// Quantos itens ficaram sem ver, para quem só tem a contagem das respostas. Item não se repete na mesma visita.
///
/// # Errors
/// `roteiro_desconhecido`.
pub fn sem_resposta(roteiro: &str, vistos: i32) -> Resposta<i32> {
    let total = i32::try_from(acha(roteiro)?.itens().count()).unwrap_or(i32::MAX);
    Ok(total.saturating_sub(vistos))
}

/// O roteiro por onde a visita a esta empresa começa.
pub fn do_tipo(tipo: &str) -> &'static Roteiro {
    ROTEIROS.iter().find(|r| r.tipos.contains(&tipo)).unwrap_or(&ROTEIROS[0])
}

const fn i(id: &'static str, onde: &'static str, texto: &'static str) -> Item {
    Item { id, texto, onde }
}
const fn g(id: &'static str, nome: &'static str, itens: &'static [Item]) -> Grupo {
    Grupo { id, nome, itens }
}

const RDC_216: Norma = Norma {
    id: "rdc216",
    nome: "RDC 216/2004",
    assunto: "Anvisa, boas práticas para serviços de alimentação",
    situacao: "vigente, com a mudança da RDC 52/2014",
    conferida_em: "2026-12-23",
    endereco: "https://anvisalegis.datalegis.net/action/ActionDatalegis.php?acao=abrirTextoAto&link=S&tipo=RDC&orgao=RDC/DC/ANVISA/MS&cod_modulo=134&cod_menu=1696&numeroAto=00000216&seqAto=000&valorAno=2004",
};
const RDC_275: Norma = Norma {
    id: "rdc275",
    nome: "RDC 275/2002",
    assunto: "Anvisa, procedimentos padronizados e verificação das boas práticas de fabricação",
    situacao: "vigente",
    conferida_em: "2026-12-23",
    endereco: "https://anvisalegis.datalegis.net/action/ActionDatalegis.php?acao=abrirTextoAto&link=S&tipo=RDC&orgao=RDC/DC/ANVISA/MS&cod_modulo=134&cod_menu=1696&numeroAto=00000275&seqAto=000&valorAno=2002",
};

#[rustfmt::skip]
pub const ROTEIROS: [Roteiro; 2] = [
    Roteiro {
        id: "servico_de_alimentacao",
        nome: "Serviço de alimentação",
        vale: "Restaurante, lanchonete, padaria, bufê e cozinha de empresa, escola ou hospital. O estado e a cidade podem pedir mais.",
        tipos: &["restaurante", "escola", "hospital", "outro"],
        norma: RDC_216,
        grupos: &[
            g("alim_predio", "Prédio e instalações", &[
                i("alim_fluxo", "4.1.1", "O preparo anda num sentido só, sem cruzar etapas, e o acesso é controlado"),
                i("alim_revestimento", "4.1.3", "Piso, parede e teto lisos, laváveis e inteiros"),
                i("alim_telas", "4.1.4", "Portas e janelas ajustadas, e tela nas aberturas para fora"),
                i("alim_desuso", "4.1.7", "Nenhum animal nem objeto sem uso, dentro ou fora"),
                i("alim_luz", "4.1.8", "Boa luz no preparo, com luminária protegida"),
                i("alim_ar", "4.1.10", "Ar renovado, sem fumaça nem mofo, e sem vento direto na comida"),
                i("alim_sanitario", "4.1.12", "Banheiro e vestiário sem porta direta para a cozinha ou o refeitório"),
                i("alim_pia", "4.1.14", "Pia só para lavar as mãos no preparo, com sabonete e secagem higiênica"),
            ]),
            g("alim_limpeza", "Equipamentos e limpeza", &[
                i("alim_superficies", "4.1.17", "Superfícies de trabalho lisas, laváveis e sem fresta"),
                i("alim_manutencao", "4.1.16", "Manutenção dos equipamentos e calibração dos medidores com registro"),
                i("alim_limpa", "4.2.1", "Tudo limpo, por quem foi treinado e na frequência certa"),
                i("alim_gordura", "4.2.2", "Caixa de gordura limpa de tempos em tempos"),
                i("alim_saneantes", "4.2.5", "Produtos de limpeza regularizados, identificados e guardados à parte"),
            ]),
            g("alim_ambiente", "Pragas, água e lixo", &[
                i("alim_pragas", "4.3.1", "Nenhum sinal de praga, e prevenção o ano todo"),
                i("alim_quimico", "4.3.2", "Controle químico, quando preciso, feito por empresa especializada"),
                i("alim_agua", "4.4.1", "Só água potável, com laudo a cada seis meses quando não vem da rede"),
                i("alim_reservatorio", "4.4.4", "Caixa d'água tampada, inteira e limpa nos últimos seis meses, com registro"),
                i("alim_lixeira", "4.5.2", "Lixeira do preparo com tampa que abre sem usar a mão"),
                i("alim_lixo", "4.5.3", "Lixo retirado com frequência e guardado em lugar fechado, longe do preparo"),
            ]),
            g("alim_equipe", "Quem manipula", &[
                i("alim_saude", "4.6.1", "Controle de saúde da equipe registrado"),
                i("alim_afasta", "4.6.2", "Quem tem ferida ou está doente fica fora do preparo até melhorar"),
                i("alim_uniforme", "4.6.3", "Uniforme limpo, trocado todo dia e usado só lá dentro"),
                i("alim_maos", "4.6.4", "Mãos lavadas nas horas certas, e cartaz que ensina a lavar"),
                i("alim_adorno", "4.6.6", "Cabelo coberto, unha curta sem esmalte, sem barba, adorno ou maquiagem"),
                i("alim_treino", "4.6.7", "Capacitação periódica da equipe, com documento que comprova"),
            ]),
            g("alim_estoque", "Compra e estoque", &[
                i("alim_fornecedor", "4.7.1", "Critério escrito para escolher fornecedor"),
                i("alim_recebe", "4.7.3", "Mercadoria conferida ao chegar, com embalagem inteira e temperatura medida"),
                i("alim_reprovado", "4.7.4", "Vencido ou reprovado devolvido, ou identificado e guardado à parte"),
                i("alim_validade", "4.7.5", "Estoque limpo e identificado, e tudo usado dentro da validade"),
                i("alim_estrado", "4.7.6", "Nada no chão: mercadoria em estrado ou prateleira lavável, com espaço em volta"),
            ]),
            g("alim_preparo", "Preparo e conservação", &[
                i("alim_cruzada", "4.8.3", "Cru, semipronto e pronto sem contato entre si"),
                i("alim_fracionado", "4.8.6", "Produto aberto com nome, data em que foi aberto e validade"),
                i("alim_cozimento", "4.8.8", "Cozimento chega a 70 °C em toda a comida, ou a tempo e temperatura que garantam o mesmo"),
                i("alim_oleo", "4.8.11", "Óleo de fritura até 180 °C e trocado quando muda de cheiro, sabor, espuma ou fumaça"),
                i("alim_descongela", "4.8.13", "Descongelamento na geladeira, abaixo de 5 °C, ou no micro-ondas quando vai direto ao fogo"),
                i("alim_quente", "4.8.15", "Comida quente mantida acima de 60 °C, por até seis horas"),
                i("alim_resfria", "4.8.16", "Resfriamento de 60 °C a 10 °C em até duas horas"),
                i("alim_etiqueta", "4.8.18", "Pronto na geladeira ou no freezer com nome, data de preparo e validade"),
                i("alim_crus", "4.8.19", "O que se come cru é higienizado com produto regularizado"),
            ]),
            g("alim_servico", "Transporte e exposição", &[
                i("alim_transporte", "4.9.2", "Tempo e temperatura da comida pronta cuidados até a entrega"),
                i("alim_balcao", "4.10.3", "Balcão quente e frio conservado, com a temperatura acompanhada"),
                i("alim_barreira", "4.10.4", "Comida exposta protegida de quem se serve"),
                i("alim_caixa", "4.10.7", "Quem recebe dinheiro não toca na comida, e o caixa tem lugar próprio"),
            ]),
            g("alim_papeis", "Documentos e responsável", &[
                i("alim_manual", "4.11.1", "Manual de boas práticas e procedimentos escritos ao alcance da equipe"),
                i("alim_pops", "4.11.4", "Procedimento escrito de limpeza, pragas, caixa d'água e saúde da equipe"),
                i("alim_registros", "4.11.3", "Registros guardados por pelo menos 30 dias"),
                i("alim_responsavel", "4.12.2", "Responsável pela manipulação com curso comprovado"),
            ]),
        ],
    },
    Roteiro {
        id: "industria_de_alimentos",
        nome: "Indústria de alimentos",
        vale: "Quem produz ou industrializa alimento. Alguns produtos têm norma própria, e o estado e a cidade podem pedir mais.",
        tipos: &["industria"],
        norma: RDC_275,
        grupos: &[
            g("ind_predio", "Prédio e instalações", &[
                i("ind_externa", "Anexo II, 1.1.1", "Área de fora sem lixo, água parada, animal ou objeto largado"),
                i("ind_acesso", "Anexo II, 1.2.1", "Entrada direta, que não serve a outro uso"),
                i("ind_piso", "Anexo II, 1.4.2", "Piso conservado, sem trinca nem buraco"),
                i("ind_ralo", "Anexo II, 1.4.3", "Água escoa sem juntar, e o ralo barra praga"),
                i("ind_teto", "Anexo II, 1.5.2", "Teto conservado, sem umidade nem bolor"),
                i("ind_parede", "Anexo II, 1.6.2", "Paredes conservadas, sem umidade nem descascado"),
                i("ind_portas", "Anexo II, 1.7.2", "Portas de fora fecham sozinhas e barram inseto e roedor"),
                i("ind_janelas", "Anexo II, 1.8.2", "Janelas e aberturas com proteção contra inseto e roedor"),
                i("ind_sanitario", "Anexo II, 1.10.5", "Banheiro sem comunicação direta com a produção e o refeitório"),
                i("ind_vestiario", "Anexo II, 1.10.13", "Vestiário com armário para cada manipulador"),
                i("ind_pia", "Anexo II, 1.12.1", "Pias para as mãos na produção, em número e lugar certos"),
                i("ind_luminaria", "Anexo II, 1.13.2", "Luminárias protegidas contra quebra"),
                i("ind_ar", "Anexo II, 1.14.7", "Ar não corre da área suja para a limpa"),
                i("ind_areas", "Anexo II, 1.20.2", "Recebimento e depósito separados da produção e da expedição"),
            ]),
            g("ind_ambiente", "Limpeza, pragas, água e resíduos", &[
                i("ind_limpeza", "Anexo II, 1.15.3", "Limpeza das instalações registrada"),
                i("ind_saneantes", "Anexo II, 1.15.4", "Produtos de limpeza regularizados"),
                i("ind_pragas", "Anexo II, 1.16.1", "Nenhum sinal de praga"),
                i("ind_quimico", "Anexo II, 1.16.3", "Comprovante da empresa especializada, quando há controle químico"),
                i("ind_reservatorio", "Anexo II, 1.17.6", "Limpeza do reservatório de água com registro ou comprovante"),
                i("ind_potavel", "Anexo II, 1.17.9", "Laudo da água em dia, assinado por quem responde pela análise"),
                i("ind_residuos", "Anexo II, 1.18.2", "Resíduos retirados da produção com frequência"),
                i("ind_residuos_area", "Anexo II, 1.18.3", "Área própria para guardar os resíduos"),
            ]),
            g("ind_equipamentos", "Equipamentos e utensílios", &[
                i("ind_superficies", "Anexo II, 2.1.3", "O que toca o alimento é liso, inteiro, lavável e não contamina"),
                i("ind_termometro", "Anexo II, 2.1.5", "Equipamentos de frio e de calor com medidor de temperatura funcionando"),
                i("ind_temperatura", "Anexo II, 2.1.6", "Temperatura registrada e guardada pelo prazo certo"),
                i("ind_manutencao", "Anexo II, 2.1.7", "Manutenção preventiva registrada"),
                i("ind_calibracao", "Anexo II, 2.1.8", "Calibração dos medidores comprovada"),
                i("ind_utensilios", "Anexo II, 2.3.2", "Utensílios guardados em ordem e protegidos"),
                i("ind_limpa_maquina", "Anexo II, 2.4.3", "Limpeza de máquinas, móveis e utensílios registrada"),
            ]),
            g("ind_equipe", "Quem manipula", &[
                i("ind_uniforme", "Anexo II, 3.1.1", "Uniforme claro, usado só na produção"),
                i("ind_asseio", "Anexo II, 3.1.3", "Mãos limpas, unhas curtas, cabelo coberto, sem barba nem adorno"),
                i("ind_maos", "Anexo II, 3.2.1", "Mãos lavadas antes de manipular, depois de parar e depois do banheiro"),
                i("ind_cartaz", "Anexo II, 3.2.3", "Cartaz sobre lavar as mãos nos lugares certos"),
                i("ind_doente", "Anexo II, 3.3.1", "Ninguém na produção com ferida ou sinal de infecção"),
                i("ind_exames", "Anexo II, 3.4.2", "Exames de saúde da equipe registrados"),
                i("ind_treino", "Anexo II, 3.6.2", "Capacitação da equipe registrada"),
                i("ind_supervisor", "Anexo II, 3.6.4", "Supervisor com capacitação comprovada"),
            ]),
            g("ind_producao", "Produção e transporte", &[
                i("ind_recebe", "Anexo II, 4.1.2", "Matéria-prima, ingrediente e embalagem conferidos ao chegar"),
                i("ind_reprovado", "Anexo II, 4.1.5", "Reprovado devolvido na hora, ou identificado e guardado à parte"),
                i("ind_estrado", "Anexo II, 4.1.8", "Estoque em estrado ou palete limpo, longe do piso, da parede e do teto"),
                i("ind_validade", "Anexo II, 4.1.9", "O que entrou primeiro sai primeiro, dentro da validade"),
                i("ind_area_suja", "Anexo II, 4.2.1", "Pré-preparo separado do preparo"),
                i("ind_fluxo", "Anexo II, 4.2.4", "Produção em linha, sem cruzamento"),
                i("ind_rotulo", "Anexo II, 4.3.1", "Rótulo legível e dentro da lei"),
                i("ind_devolvido", "Anexo II, 4.3.8", "Avariado, vencido e recolhido identificados e à parte"),
                i("ind_laudo", "Anexo II, 4.4.3", "Laudo de qualidade do produto final"),
                i("ind_carga", "Anexo II, 4.5.1", "Transporte na temperatura que o rótulo pede"),
                i("ind_veiculo", "Anexo II, 4.5.2", "Veículo limpo, coberto e sem sinal de praga"),
            ]),
            g("ind_papeis", "Documentos", &[
                i("ind_manual", "Anexo II, 5.1.1", "A fábrica trabalha como o manual de boas práticas diz"),
                i("ind_pop_limpeza", "Anexo II, 5.2.1.1", "Procedimento escrito de limpeza"),
                i("ind_pop_agua", "Anexo II, 5.2.2.1", "Procedimento escrito de controle da água"),
                i("ind_pop_equipe", "Anexo II, 5.2.3.1", "Procedimento escrito de higiene e saúde da equipe"),
                i("ind_pop_residuos", "Anexo II, 5.2.4.1", "Procedimento escrito de resíduos"),
                i("ind_pop_manutencao", "Anexo II, 5.2.5.1", "Procedimento escrito de manutenção e calibração"),
                i("ind_pop_pragas", "Anexo II, 5.2.6.1", "Procedimento escrito de controle de pragas"),
                i("ind_pop_compra", "Anexo II, 5.2.7.1", "Procedimento escrito para escolher matéria-prima e embalagem"),
                i("ind_recolhe", "Anexo II, 5.2.8.1", "Procedimento escrito para recolher produto do mercado"),
            ]),
        ],
    },
];

#[cfg(test)]
mod testes {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn ids_unicos_e_texto_de_gente() {
        let mut vistos = BTreeSet::new();
        for r in &ROTEIROS {
            let mut onde = BTreeSet::new();
            for (g, i) in r.itens() {
                assert!(vistos.insert(i.id), "{} repetido", i.id);
                assert!(onde.insert(i.onde), "{} repete {}", i.id, i.onde);
                assert!(i.id.chars().all(|c| c.is_ascii_lowercase() || c == '_') && i.id.len() <= 60);
                // Vai para a lista do que está certo e para a do que falta: não é pergunta e não leva ponto.
                assert!(!i.texto.contains(['\u{2014}', '\u{2013}', '?', '!']) && !i.texto.ends_with('.'));
                assert!(i.texto.chars().count() <= 100, "{}", i.texto);
                assert!(!g.nome.is_empty() && !i.onde.is_empty());
            }
        }
        assert_eq!(item("alim_pia").map(|i| i.onde), Some("4.1.14"));
    }

    /// Uma conta simples de cada letra dos itens. Falhou? Veja o que está escrito no alto do arquivo.
    #[test]
    fn roteiro_publicado_nao_muda() {
        let conta = |r: &Roteiro| {
            r.itens()
                .flat_map(|(g, i)| [g.id, g.nome, i.id, i.onde, i.texto])
                .flat_map(str::bytes)
                .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
        };
        let agora: Vec<_> = ROTEIROS.iter().map(|r| (r.id, r.itens().count(), conta(r))).collect();
        assert_eq!(
            agora,
            [
                ("servico_de_alimentacao", 47, 7_732_157_714_554_014_612),
                ("industria_de_alimentos", 57, 3_955_842_737_619_759_611)
            ]
        );
    }

    #[test]
    fn cada_tipo_de_empresa_tem_o_seu() {
        assert_eq!(do_tipo("industria").norma.id, "rdc275");
        for t in ["restaurante", "escola", "hospital", "outro"] {
            assert_eq!(do_tipo(t).norma.id, "rdc216", "{t}");
        }
        assert!(acha("servico_de_alimentacao").is_ok() && acha("xis").is_err());
    }
}
