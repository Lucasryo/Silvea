//! As áreas da saúde que a Silvea atende. Cada uma muda a palavra da tela, a ficha e as ferramentas; o resto é igual.

use serde::Serialize;
use uuid::Uuid;

use crate::{
    Erro, Permissao, Resposta, Sessao,
    banco::Tx,
    modulos::{self, Ajustes},
};

/// Como a tela chama quem é atendido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Palavras {
    pub um: &'static str,
    pub uns: &'static str,
    pub este: &'static str,
    pub novo: &'static str,
    /// Quem responde por ele, quando é outra pessoa.
    pub responsavel: Option<&'static str>,
}

const GENTE: Palavras = Palavras {
    um: "paciente",
    uns: "pacientes",
    este: "este paciente",
    novo: "Novo paciente",
    responsavel: None,
};
const BICHO: Palavras = Palavras {
    um: "animal",
    uns: "animais",
    este: "este animal",
    novo: "Novo animal",
    responsavel: Some("tutor"),
};

/// Um tipo de atendimento com que a clínica nasce. Sem preço: quem põe é ela.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TipoInicial {
    pub nome: &'static str,
    pub duracao_min: i16,
    /// Vazia, a agenda usa a de sempre.
    pub cor: Option<&'static str>,
    /// Em quantos dias se espera a pessoa de novo. Quem já tem horário marcado não é cobrado.
    pub retorno_dias: Option<i16>,
    pub por_video: bool,
}

const fn t(nome: &'static str, duracao_min: i16) -> TipoInicial {
    TipoInicial { nome, duracao_min, cor: None, retorno_dias: None, por_video: false }
}

impl TipoInicial {
    const fn cor(self, cor: &'static str) -> Self {
        Self { cor: Some(cor), ..self }
    }
    const fn volta(self, dias: i16) -> Self {
        Self { retorno_dias: Some(dias), ..self }
    }
    const fn video(self) -> Self {
        Self { por_video: true, ..self }
    }
}

// As mesmas cores que a tela oferece, em `web/src/salas/catalogo.ts`.
const INDIGO: &str = "#5B6BD6";
const LILAS: &str = "#7A5AA6";
const COBRE: &str = "#A85800";
const AZUL: &str = "#2F5FD0";
const ROSA: &str = "#B83A6E";
const AREIA: &str = "#8A6D3B";

const AVALIACAO: TipoInicial = t("Avaliação", 50).cor(INDIGO).volta(7);
const REAVALIACAO: TipoInicial = t("Reavaliação", 30).cor(AREIA).volta(7);
const VOLTA_CURTA: TipoInicial = t("Retorno", 20);

const DA_CASA: &[TipoInicial] = &[t("Consulta", 45), t("Retorno", 30), t("Procedimento", 30)];
const DA_NUTRICAO: &[TipoInicial] = &[
    t("Primeira consulta", 60).cor(INDIGO).volta(30),
    t("Retorno", 40).volta(30),
    t("Medidas", 30).cor(AREIA).volta(30),
];
const DA_VETERINARIA: &[TipoInicial] = &[
    t("Consulta", 30).volta(15),
    VOLTA_CURTA,
    // A próxima dose quem lembra é a carteira de vacinas.
    t("Vacina", 15).cor(AZUL),
    t("Cirurgia", 90).cor(COBRE).volta(10),
];
const DA_PSICOLOGIA: &[TipoInicial] = &[
    t("Primeira conversa", 60).cor(INDIGO).volta(7),
    t("Sessão", 50).volta(7),
    t("Sessão por vídeo", 50).cor(LILAS).volta(7).video(),
];
const DA_FISIOTERAPIA: &[TipoInicial] = &[AVALIACAO, t("Sessão de fisioterapia", 45).volta(7), REAVALIACAO];
const DA_FONO: &[TipoInicial] = &[AVALIACAO, t("Sessão de fonoaudiologia", 40).volta(7), REAVALIACAO];
const DA_TERAPIA_OCUPACIONAL: &[TipoInicial] =
    &[AVALIACAO, t("Sessão de terapia ocupacional", 45).volta(7), REAVALIACAO];
const DA_ESTETICA: &[TipoInicial] = &[
    t("Avaliação", 40).cor(INDIGO),
    t("Aplicação", 40).cor(ROSA).volta(15),
    t("Cuidado da pele", 60).volta(30),
    VOLTA_CURTA,
];
const DA_PODOLOGIA: &[TipoInicial] =
    &[t("Avaliação", 40).cor(INDIGO), t("Podologia", 45).volta(30), VOLTA_CURTA];

#[derive(Debug, Clone, Copy, Serialize)]
pub struct AreaDaSaude {
    pub id: &'static str,
    pub nome: &'static str,
    pub texto: &'static str,
    /// As siglas do conselho de quem trabalha nela.
    pub conselho: &'static [&'static str],
    /// O que a clínica desta área costuma ligar.
    pub modulos: &'static [&'static str],
    #[serde(skip)]
    pub palavras: Palavras,
    /// Os atendimentos com que a clínica nova nasce.
    #[serde(skip)]
    pub tipos: &'static [TipoInicial],
}

const fn a(
    id: &'static str,
    nome: &'static str,
    texto: &'static str,
    conselho: &'static [&'static str],
    modulos: &'static [&'static str],
    tipos: &'static [TipoInicial],
) -> AreaDaSaude {
    AreaDaSaude { id, nome, texto, conselho, modulos, palavras: GENTE, tipos }
}

#[rustfmt::skip]
pub const AREAS: &[AreaDaSaude] = &[
    a("medica", "Médica", "Consulta, exame, receita e o corpo em 3D.", &["CRM", "COREN"], &["modelos_especialidade", "vacinas"], DA_CASA),
    a("odonto", "Odontologia", "A boca em 3D, o plano por visita e o orçamento.", &["CRO"], &["arcada_3d", "modelos_especialidade"], DA_CASA),
    a("nutricao", "Nutrição", "Medidas, plano alimentar, trocas e lista de compras.", &["CRN"], &["nutricao", "grupos", "empresas", "fotos_comparadas", "para_casa", "modelos_especialidade"], DA_NUTRICAO),
    AreaDaSaude { palavras: BICHO, ..a("veterinaria", "Veterinária", "Animais e tutores, vacinas, dose por peso e internação.", &["CRMV"], &["veterinaria", "vacinas", "internacao", "cirurgia_animal", "fotos_comparadas", "para_casa", "modelos_especialidade"], DA_VETERINARIA) },
    a("psicologia", "Psicologia", "Sessões, escalas e a anotação que só o autor abre.", &["CRP"], &["sessoes_fisio", "nota_sigilosa", "mapa_relacoes", "para_casa", "modelos_especialidade"], DA_PSICOLOGIA),
    a("fisioterapia", "Fisioterapia", "Sessões contadas, dor, amplitude e força no tempo.", &["CREFITO"], &["sessoes_fisio", "fotos_comparadas", "para_casa", "modelos_especialidade"], DA_FISIOTERAPIA),
    a("fono", "Fonoaudiologia", "Sessões, fala, e a boca e a garganta em desenho.", &["CREFONO", "CRFA"], &["sessoes_fisio", "boca_garganta", "para_casa", "modelos_especialidade"], DA_FONO),
    a("terapia_ocupacional", "Terapia ocupacional", "Sessões, atividades do dia e a casa por cômodos.", &["CREFITO"], &["sessoes_fisio", "casa_comodos", "para_casa", "modelos_especialidade"], DA_TERAPIA_OCUPACIONAL),
    a("estetica", "Estética", "Mapa de aplicação com lote, sessões e pele no tempo.", &["CRBM", "CRF"], &["mapa_aplicacao", "sessoes_fisio", "fotos_comparadas", "para_casa", "modelos_especialidade"], DA_ESTETICA),
    a("podologia", "Podologia", "A ficha do pé e as sessões.", &[], &["sessoes_fisio", "mapa_pe", "fotos_comparadas", "para_casa", "modelos_especialidade"], DA_PODOLOGIA),
];

#[must_use]
pub fn acha(id: &str) -> Option<&'static AreaDaSaude> {
    AREAS.iter().find(|a| a.id == id)
}

/// `CRM 123456 SP` vira `CRM`. O campo curto só tem a sigla.
fn sigla(conselho: &str) -> &str {
    let t = conselho.trim();
    t.find(|c: char| !c.is_alphabetic()).map_or(t, |i| &t[..i])
}

/// As áreas da clínica, a principal primeiro. Quem nunca teve área escolhida é médica.
#[must_use]
pub fn da_clinica(escolhidas: &[String]) -> Vec<&'static AreaDaSaude> {
    let l: Vec<_> = escolhidas.iter().filter_map(|a| acha(a)).collect();
    if l.is_empty() { vec![&AREAS[0]] } else { l }
}

/// Uma das áreas da clínica está nesta lista? Quem nunca teve área escolhida é médica.
#[must_use]
pub fn alguma(escolhidas: &[String], so: &[&str]) -> bool {
    da_clinica(escolhidas).iter().any(|a| so.contains(&a.id))
}

/// As profissões que receitam remédio. Nas outras a receita nem aparece na tela, e o servidor recusa do mesmo jeito.
pub const RECEITAM: &[&str] = &["medica", "odonto", "veterinaria"];
/// As que prescrevem cuidado, nunca remédio: práticas, exercícios e encaminhamento, assinados e em papel.
pub const PRESCREVEM_CUIDADO: &[&str] = &["psicologia"];
/// As que têm gente sem conselho próprio, como a esteticista e a podóloga: assinam com o nome. Nas outras, papel de quem
/// atende só sai com o registro.
pub const SEM_CONSELHO: &[&str] = &["estetica", "podologia"];

/// Falta o registro a esta pessoa? `conselho` é o da ficha.
#[must_use]
pub fn falta_registro(dita: Option<&str>, conselho: Option<&str>, escolhidas: &[String]) -> bool {
    conselho.is_none_or(|c| c.trim().is_empty())
        && !SEM_CONSELHO.contains(&da_pessoa(dita, None, escolhidas).id)
}

/// Confere na hora de assinar o papel de quem atende.
///
/// # Errors
/// `sem_conselho`.
pub async fn exige_registro(tx: &mut Tx, profissional: Uuid) -> Resposta<()> {
    let (dita, conselho): (Option<String>, Option<String>) = sqlx::query_as(
        "select p.area, coalesce(f.conselho, p.conselho) from profissionais p \
         left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id where p.id = $1",
    )
    .bind(profissional)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::SemAcesso)?;
    if falta_registro(dita.as_deref(), conselho.as_deref(), &da_casa(tx).await?) {
        return Err(Erro::conflito(
            "sem_conselho",
            "Falta o seu registro no conselho para assinar. A gerência preenche em Equipe.",
        ));
    }
    Ok(())
}

/// As áreas da clínica a que `tx` está presa, como o painel escolheu.
///
/// # Errors
/// Quando o banco não responde.
pub async fn da_casa(tx: &mut Tx) -> Resposta<Vec<String>> {
    Ok(sqlx::query_scalar("select areas from clinica_areas")
        .fetch_optional(&mut **tx)
        .await?
        .unwrap_or_default())
}

/// O que a tela pública pergunta antes de saber de quem se fala: `nascimento`, `telefone` do tutor, ou `as_duas` na
/// clínica que atende gente e animal.
#[must_use]
pub fn chave_do_link(escolhidas: &[String]) -> &'static str {
    let casa = da_clinica(escolhidas);
    let de_animal = casa.iter().filter(|a| a.palavras.responsavel.is_some()).count();
    match de_animal {
        0 => "nascimento",
        n if n == casa.len() => "telefone",
        _ => "as_duas",
    }
}

/// A área de quem está na sessão: a que a gerência disse, senão a do conselho, na ordem da clínica quando ele serve
/// a duas. Só vale área que a clínica tem; fora disso, e para quem não atende, vale a principal dela.
#[must_use]
pub fn da_pessoa(dita: Option<&str>, conselho: Option<&str>, escolhidas: &[String]) -> &'static AreaDaSaude {
    reconhece(dita, conselho, escolhidas).unwrap_or_else(|| da_clinica(escolhidas)[0])
}

/// O mesmo, sem chutar: nada quando nem a gerência nem o conselho dizem uma área que a clínica tem.
#[must_use]
pub fn reconhece(
    dita: Option<&str>,
    conselho: Option<&str>,
    escolhidas: &[String],
) -> Option<&'static AreaDaSaude> {
    let casa = da_clinica(escolhidas);
    let s = conselho.map(sigla).unwrap_or_default();
    casa.iter()
        .find(|a| dita == Some(a.id))
        .or_else(|| casa.iter().find(|a| a.conselho.iter().any(|c| c.eq_ignore_ascii_case(s))))
        .copied()
}

/// Quem é de outra profissão que a de quem pergunta: os que atendem, e a conta de cada um.
#[derive(Debug, Default, Clone)]
pub struct DeOutra {
    pub profissionais: Vec<Uuid>,
    pub usuarios: Vec<Uuid>,
}

impl DeOutra {
    #[must_use]
    pub fn tem(&self, profissional: Option<Uuid>) -> bool {
        profissional.is_some_and(|p| self.profissionais.contains(&p))
    }
    #[must_use]
    pub fn enviou(&self, usuario: Uuid) -> bool {
        self.usuarios.contains(&usuario)
    }
    /// # Errors
    /// `NaoEncontrado` quando o registro é de outra profissão: para quem pergunta, ele não existe.
    pub fn exige(&self, profissional: Option<Uuid>) -> Resposta<()> {
        if self.tem(profissional) { Err(Erro::NaoEncontrado) } else { Ok(()) }
    }
}

/// O prontuário é por profissão: em clínica de duas ou mais, quem atende só alcança o que é da área dele. Vem vazio
/// para a clínica de uma área, e para quem não escreve no prontuário (enfermagem, gerência com a permissão de ler),
/// que segue vendo o que a permissão dá. Registro de quem não tem área reconhecida continua à vista, e alergia é de
/// todos. O que a enfermagem anota também: ela cuida de quem é de qualquer profissão. Quem já saiu da clínica conta igual.
///
/// No comando, o filtro é `(x.profissional_id = any($n)) is not true`, para a linha sem ninguém também ficar.
///
/// # Errors
/// Quando o banco não responde.
pub async fn de_outra(tx: &mut Tx, s: &Sessao) -> Resposta<DeOutra> {
    let Some(minha) = s.area.filter(|_| s.permissoes.tem(Permissao::EditarProntuario)) else {
        return Ok(DeOutra::default());
    };
    de_outra_que(tx, minha, s.profissional).await
}

/// Quem não é da área `minha`, para quem separa o prontuário sem ter uma sessão na mão.
///
/// # Errors
/// Quando o banco não responde.
pub async fn de_outra_que(tx: &mut Tx, minha: &str, eu: Option<Uuid>) -> Resposta<DeOutra> {
    let casa = da_casa(tx).await?;
    type Linha = (Uuid, Option<Uuid>, Option<String>, Option<String>);
    let todos: Vec<Linha> = sqlx::query_as(
        "select p.id, p.usuario_id, p.area, coalesce(f.conselho, p.conselho) from profissionais p \
         left join profissionais_ficha f on f.clinica_id = p.clinica_id and f.profissional_id = p.id \
         left join usuarios u on u.clinica_id = p.clinica_id and u.id = p.usuario_id where u.cargo is distinct from 'Enfermagem'",
    )
    .fetch_all(&mut **tx)
    .await?;
    let mut l = DeOutra::default();
    for (id, usuario, dita, conselho) in todos {
        let area = reconhece(dita.as_deref(), conselho.as_deref(), &casa);
        if eu == Some(id) || area.is_none_or(|a| a.id == minha) {
            continue;
        }
        l.profissionais.push(id);
        l.usuarios.extend(usuario);
    }
    Ok(l)
}

/// Os ids que o painel mandou, sem repetir e na ordem.
///
/// # Errors
/// `area_desconhecida`, ou `sem_area` quando não veio nenhuma.
pub fn escolhidas(ids: &[String]) -> Resposta<Vec<&'static AreaDaSaude>> {
    let mut l: Vec<&'static AreaDaSaude> = vec![];
    for id in ids {
        let a = acha(id).ok_or_else(|| {
            Erro::invalido("area_desconhecida", "Uma das áreas não existe. Recarregue a tela.")
        })?;
        if !l.iter().any(|x| x.id == a.id) {
            l.push(a);
        }
    }
    if l.is_empty() {
        return Err(Erro::invalido("sem_area", "Escolha pelo menos uma área."));
    }
    Ok(l)
}

/// Os atendimentos com que nasce a clínica destas áreas. Nome que duas usam entra uma vez, como a primeira diz.
#[must_use]
pub fn tipos_iniciais(areas: &[&AreaDaSaude]) -> Vec<TipoInicial> {
    let mut l: Vec<TipoInicial> = vec![];
    for t in areas.iter().flat_map(|a| a.tipos) {
        if !l.iter().any(|x| x.nome == t.nome) {
            l.push(*t);
        }
    }
    l
}

/// Como a clínica trabalha. Muda a tela, não o que o servidor deixa fazer. O primeiro é o de quem não disse.
pub const JEITOS: &[&str] = &["equipe", "sozinho"];

/// # Errors
/// `jeito_desconhecido`.
pub fn jeito(j: &str) -> Resposta<&'static str> {
    JEITOS
        .iter()
        .find(|x| **x == j)
        .copied()
        .ok_or_else(|| Erro::invalido("jeito_desconhecido", "Escolha se trabalha sozinho ou com equipe."))
}

/// Dos módulos destas áreas, os que falta ligar e os que a clínica não alcança.
#[must_use]
pub fn falta_ligar(areas: &[&AreaDaSaude], ajustes: &Ajustes) -> (Vec<&'static str>, Vec<&'static str>) {
    let (mut liga, mut fora) = (vec![], vec![]);
    for id in areas.iter().flat_map(|a| a.modulos) {
        let Some(m) = modulos::acha(id) else { continue };
        if liga.contains(id) || fora.contains(id) {
            continue;
        }
        if ajustes.get(*id).is_some_and(|a| a.fora.is_some()) {
            fora.push(*id);
        } else if modulos::estado(ajustes, m) == "desligado" {
            liga.push(*id);
        }
    }
    (liga, fora)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod testes {
    use super::*;

    #[test]
    fn cada_area_so_liga_o_que_existe() {
        for (i, a) in AREAS.iter().enumerate() {
            assert!(AREAS[i + 1..].iter().all(|b| b.id != a.id), "{} repetida", a.id);
            for m in a.modulos {
                assert!(modulos::acha(m).is_some_and(|m| m.padrao != modulos::Padrao::EmBreve), "{m}");
            }
        }
        assert_eq!(acha("veterinaria").map(|a| a.palavras.uns), Some("animais"));
    }

    /// A área liga os módulos dela sozinha: nenhum pode precisar de outro que ela não liga.
    #[test]
    fn modulo_de_area_nao_precisa_de_outro() {
        for a in AREAS {
            for m in a.modulos {
                let baixo = modulos::acha(m).and_then(|m| m.depende);
                assert!(baixo.is_none_or(|b| a.modulos.contains(&b)), "{}: {m}", a.id);
            }
        }
    }

    #[test]
    fn a_area_da_pessoa_so_vale_se_a_clinica_tem() {
        let da = |dita: Option<&str>, conselho: Option<&str>, casa: &[&str]| {
            let casa: Vec<String> = casa.iter().map(|a| (*a).to_owned()).collect();
            da_pessoa(dita, conselho, &casa).id
        };
        assert_eq!(da(None, None, &[]), "medica");
        assert_eq!(da(None, Some("CRN 1234"), &[]), "medica", "sem escolha, nada se inventa");
        assert_eq!(da(None, Some("CRN 1234"), &["medica"]), "medica");
        assert_eq!(da(None, Some("crn-3/1234"), &["medica", "nutricao"]), "nutricao");
        assert_eq!(da(None, Some("CRFa 2-1234"), &["fisioterapia", "fono"]), "fono");
        assert_eq!(da(None, Some("COREN 5"), &["veterinaria"]), "veterinaria");
        assert_eq!(da(None, Some("OAB 1"), &["psicologia", "medica"]), "psicologia");
        assert_eq!(da(None, Some(""), &["podologia"]), "podologia");
        // CREFITO serve a duas: vale a que a clínica tem, na ordem dela, e a gerência diz a outra.
        assert_eq!(da(None, Some("CREFITO-3/1234"), &["terapia_ocupacional"]), "terapia_ocupacional");
        let duas = ["fisioterapia", "terapia_ocupacional"];
        assert_eq!(da(None, Some("CREFITO 3"), &duas), "fisioterapia");
        assert_eq!(da(Some("terapia_ocupacional"), Some("CREFITO 3"), &duas), "terapia_ocupacional");
        assert_eq!(da(Some("estetica"), Some("CREFITO 3"), &duas), "fisioterapia");
    }

    /// As siglas que a ficha oferece, em `web/src/cadastro/campos.ts` e `cadastro/src/fichas.rs`, com todas as áreas
    /// na clínica: cada uma leva à profissão dela, e a que não é de nenhuma não inventa.
    #[test]
    fn cada_sigla_da_ficha_leva_a_area_dela() {
        let casa: Vec<String> = AREAS.iter().map(|a| a.id.to_owned()).collect();
        for (sigla, area) in [
            ("CRM", Some("medica")),
            ("COREN", Some("medica")),
            ("CRO", Some("odonto")),
            ("CRN", Some("nutricao")),
            ("CRMV", Some("veterinaria")),
            ("CRP", Some("psicologia")),
            // Serve também à terapia ocupacional: com as duas, vale a ordem da clínica ou o que a gerência disser.
            ("CREFITO", Some("fisioterapia")),
            ("CREFONO", Some("fono")),
            ("CRFa", Some("fono")),
            ("CRBM", Some("estetica")),
            ("CRF", Some("estetica")),
            ("CREF", None),
            ("CRESS", None),
            ("CRTR", None),
        ] {
            for registro in [sigla.to_owned(), format!("{sigla} 12345 SP"), format!("{sigla}-2/12345")] {
                assert_eq!(reconhece(None, Some(&registro), &casa).map(|a| a.id), area, "{registro}");
            }
        }
        // Quem usa a primeira sigla da área como sugestão recebe uma que a ficha aceita.
        assert_eq!(acha("fono").map(|a| a.conselho[0]), Some("CREFONO"));
    }

    #[test]
    fn a_clinica_nasce_com_os_atendimentos_dela() {
        for a in AREAS {
            assert!((3..=5).contains(&a.tipos.len()), "{}", a.id);
            for t in a.tipos {
                assert!((5..=720).contains(&t.duracao_min) && t.nome.chars().count() <= 80, "{t:?}");
                assert!(t.retorno_dias.is_none_or(|d| (1..=730).contains(&d)), "{t:?}");
            }
        }
        let nomes = |ids: &[&str]| -> Vec<(&str, i16)> {
            let l: Vec<_> = ids.iter().filter_map(|i| acha(i)).collect();
            tipos_iniciais(&l).iter().map(|t| (t.nome, t.duracao_min)).collect()
        };
        let de_sempre = [("Consulta", 45), ("Retorno", 30), ("Procedimento", 30)];
        assert_eq!((nomes(&["medica"]), nomes(&["odonto"])), (de_sempre.to_vec(), de_sempre.to_vec()));
        assert_eq!(
            nomes(&["fisioterapia", "fono"]),
            [
                ("Avaliação", 50),
                ("Sessão de fisioterapia", 45),
                ("Reavaliação", 30),
                ("Sessão de fonoaudiologia", 40)
            ]
        );
        // O mesmo nome vale como a principal diz.
        assert_eq!(nomes(&["veterinaria", "medica"])[0], ("Consulta", 30));
        assert_eq!(nomes(&["medica", "veterinaria"])[0], ("Consulta", 45));
    }

    #[test]
    fn escolha_sem_repetir_e_sem_inventar() {
        let ids = |l: &[&str]| escolhidas(&l.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>());
        let certas: Vec<_> = ids(&["fono", "medica", "fono"]).unwrap().iter().map(|a| a.id).collect();
        assert_eq!(certas, ["fono", "medica"]);
        assert!(ids(&[]).is_err() && ids(&["astrologia"]).is_err());
    }
}
