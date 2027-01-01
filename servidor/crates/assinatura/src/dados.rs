//! O que todo papel precisa e já está no banco: a clínica, quem assina e o paciente. Qualquer área usa.
//!
//! Recibo, recibo anual e estorno já têm peça pronta. Quem guarda o número e as linhas chama assim, e a rota
//! devolve o que sai daqui:
//!
//! ```no_run
//! use assinatura::{Casa, dados, papeis};
//! use papel::{ItemDinheiro, Peca, Recibo};
//!
//! # async fn f(app: nucleo::App, s: nucleo::Sessao, paciente: uuid::Uuid) -> nucleo::Resposta<axum::response::Response> {
//! let mut tx = app.tx(&s).await?;
//! let casa = Casa::busca(&mut tx, &app, &s).await?;
//! let quem = dados::paciente(&mut tx, paciente, casa.hoje()).await?.papel;
//! tx.commit().await?; // antes de desenhar: papel demora, e a conexão faz falta aos outros
//! let recibo = Recibo {
//!     numero: "2026/00418".into(),
//!     segunda_via: false,
//!     de: quem.nome,
//!     cpf: quem.cpf,
//!     paciente: None,
//!     valor: 35_000, // tudo em centavos; o papel escreve por extenso
//!     itens: vec![ItemDinheiro { nome: "Consulta".into(), valor: 35_000 }],
//!     formas: vec![ItemDinheiro { nome: "Pix".into(), valor: 35_000 }],
//!     pago_em: casa.hoje(),
//!     profissional: None,
//!     por: s.nome.clone(),
//!     recebedor: None,
//! };
//! // Na bobina do balcão: `casa.em(papel::Formato::Bobina)`. Cancelado: `imprime_com(Some("cancelado"), ..)`.
//! let pdf = casa.imprime(Peca::Recibo(recibo)).await?;
//! Ok(papeis::resposta(pdf, "recibo 2026/00418"))
//! // casa.imprime(Peca::ReciboAnual(papel::ReciboAnual { ano: 2026, pagamentos, total, .. })).await?
//! // casa.imprime(Peca::Estorno(papel::Estorno { de_que: "Recibo 2026/00418, de 21/12/2026".into(), .. })).await?
//! # }
//! ```
//!
//! [`papel::exemplos`] tem as três preenchidas. Papel com QR de conferência fica guardado: aí é `papeis::prepara`
//! e `papeis::grava`, como faz a receita.

use nucleo::{App, Erro, Resposta, Sessao, banco::Tx};
use papel::{Folha, Formato, Paciente, Peca, Profissional, Timbre};
use serde::Deserialize;
use serde_json::Value;
use sqlx::types::Json;
use time::{Date, OffsetDateTime, UtcOffset};
use uuid::Uuid;

/// A clínica como sai no papel, com os ajustes dela.
pub struct Casa {
    pub timbre: Timbre,
    pub formato: Formato,
    /// Na hora da clínica.
    pub agora: OffsetDateTime,
    pub(crate) endereco: String,
    ajustes: Value,
}

/// Onde a clínica atende na internet, sem barra no fim. O QR precisa abrir de fora, então não vem do pedido.
#[must_use]
pub(crate) fn endereco_publico(app: &App, slug: &str, dominio: Option<&str>) -> String {
    let letra = if app.config.cookie_seguro { "s" } else { "" };
    match dominio {
        Some(d) => format!("http{letra}://{d}"),
        None => format!("http{letra}://{slug}.{}", app.config.dominio_base),
    }
}

#[derive(sqlx::FromRow)]
struct LinhaCasa {
    subtitulo: Option<String>,
    cnpj: Option<String>,
    cnes: Option<String>,
    endereco: Option<String>,
    dominio: Option<String>,
    telefone: Option<String>,
    ajustes: Value,
    agora: OffsetDateTime,
    fuso: i32,
}

impl Casa {
    /// # Errors
    /// Quando o banco recusa.
    pub async fn busca(tx: &mut Tx, app: &App, s: &Sessao) -> Resposta<Self> {
        let l: LinhaCasa = sqlx::query_as(
            "select c.subtitulo, c.cnpj, c.cnes, c.endereco, c.dominio, f.telefone, now() as agora, \
                 (select coalesce(jsonb_object_agg(chave, valor), '{}') from ajustes) as ajustes, \
                 extract(epoch from (now() at time zone $2) - (now() at time zone 'UTC'))::int as fuso \
             from clinicas c left join clinica_ficha f on f.clinica_id = c.id where c.id = $1",
        )
        .bind(s.clinica.id)
        .bind(&s.clinica.fuso)
        .fetch_one(&mut **tx)
        .await?;
        Ok(Self {
            formato: if l.ajustes["papel"] == "a5" { Formato::A5 } else { Formato::A4 },
            agora: l.agora.to_offset(UtcOffset::from_whole_seconds(l.fuso).unwrap_or(UtcOffset::UTC)),
            endereco: endereco_publico(app, &s.clinica.slug, l.dominio.as_deref()),
            timbre: Timbre {
                nome: s.clinica.nome.clone(),
                subtitulo: l.subtitulo,
                cnpj: l.cnpj,
                cnes: l.cnes,
                endereco: l.endereco,
                telefone: l.telefone,
            },
            ajustes: l.ajustes,
        })
    }

    #[must_use]
    pub fn hoje(&self) -> Date {
        self.agora.date()
    }

    /// Os ajustes que a clínica mudou, por chave. Os outros valem o padrão de quem usa.
    #[must_use]
    pub fn ajustes(&self) -> &Value {
        &self.ajustes
    }

    /// Uma folha com o timbre e o formato da clínica, sem código de conferência.
    #[must_use]
    pub fn folha(&self, peca: Peca) -> Folha {
        Folha {
            timbre: self.timbre.clone(),
            formato: self.formato,
            marca: None,
            aviso: None,
            conferencia: None,
            emitido_em: self.agora,
            peca,
        }
    }

    /// Em outro formato, quando a peça pede: deitado para tabela larga, bobina para o balcão.
    #[must_use]
    pub fn em(mut self, formato: Formato) -> Self {
        self.formato = formato;
        self
    }

    /// Desenha uma peça que não fica guardada, como agenda, ficha e comprovante.
    ///
    /// # Errors
    /// Letra que não sai no papel, ou servidor cheio.
    pub async fn imprime(&self, peca: Peca) -> Resposta<Vec<u8>> {
        self.imprime_com(None, peca).await
    }

    /// Com uma palavra atravessada, como "cancelado". O rodapé passa a dizer que não vale como documento.
    ///
    /// # Errors
    /// Os mesmos de [`Self::imprime`].
    pub async fn imprime_com(&self, marca: Option<&str>, peca: Peca) -> Resposta<Vec<u8>> {
        desenha(Folha { marca: marca.map(Into::into), ..self.folha(peca) }).await
    }

    /// Com um aviso no alto da primeira página e no cabeçalho das outras.
    ///
    /// # Errors
    /// Os mesmos de [`Self::imprime`].
    pub async fn imprime_com_aviso(&self, aviso: String, peca: Peca) -> Resposta<Vec<u8>> {
        desenha(Folha { aviso: Some(aviso), ..self.folha(peca) }).await
    }

    /// Como sairia, com "rascunho" atravessado.
    ///
    /// # Errors
    /// Os mesmos de [`Self::imprime`].
    pub async fn rascunho(&self, peca: Peca) -> Resposta<Vec<u8>> {
        self.imprime_com(Some("rascunho"), peca).await
    }
}

/// # Errors
/// Letra que não sai no papel, ou servidor cheio.
pub(crate) async fn desenha(f: Folha) -> Resposta<Vec<u8>> {
    // Na caixa: o futuro leva a folha inteira dentro.
    Box::pin(papel::imprime(f)).await.map_err(|e| match e {
        papel::Erro::LetraSemDesenho(_) => Erro::invalido("letra_sem_desenho", e.to_string()),
        papel::Erro::Grande => Erro::invalido("papel_grande", e.to_string()),
        papel::Erro::Ocupado => Erro::Cheio,
        papel::Erro::Modelo(_) => Erro::Interno(e.to_string()),
    })
}

/// O paciente como sai no papel, com o nome social quando ele tem um.
pub struct Doente {
    pub papel: Paciente,
    civil: Option<String>,
}

impl Doente {
    /// Com o nome do documento entre parênteses, só onde a farmácia precisa conferir a identidade. No resto, o nome
    /// que a pessoa usa basta, e ninguém precisa explicar nada a ninguém.
    #[must_use]
    pub fn com_civil(&self) -> Paciente {
        let mut p = self.papel.clone();
        if let Some(c) = &self.civil {
            p.nome = format!("{} (no documento: {c})", p.nome);
        }
        p
    }
}

/// # Errors
/// `NaoEncontrado` quando o paciente não é desta clínica.
pub async fn paciente(tx: &mut Tx, id: Uuid, hoje: Date) -> Resposta<Doente> {
    #[derive(sqlx::FromRow)]
    struct Linha {
        nome: String,
        nome_social: Option<String>,
        cpf: Option<String>,
        nascimento: Option<Date>,
        telefone: Option<String>,
        idade_escrita: Option<String>,
        sexo: Option<String>,
        especie: Option<String>,
        peso: Option<String>,
        endereco: Option<String>,
        tutor: Option<String>,
        tutor_cpf: Option<String>,
    }
    let l: Linha = sqlx::query_as(
        "select p.nome, nullif(trim(p.nome_social), '') as nome_social, p.cpf, p.nascimento, \
             coalesce(p.telefone, t.telefone) as telefone, t.nome as tutor, t.cpf as tutor_cpf, \
             case when a.paciente_id is not null or p.nascimento > $2 - interval '2 years' then \
                 case when a.nascimento_estimado then 'cerca de ' else '' end || idade_escrita(p.nascimento, $2) end as idade_escrita, \
             case when a.paciente_id is null then initcap(f.sexo) else nullif(concat_ws(', ', \
                 case a.sexo when 'macho' then 'macho' when 'femea' then 'fêmea' end, \
                 case when a.castrado then case a.sexo when 'femea' then 'castrada' else 'castrado' end end), '') end as sexo, \
             nullif(concat_ws(', ', case a.especie when 'cao' then 'cão' when 'reptil' then 'réptil' when 'outro' then null \
                 else a.especie end, \
                case when a.raca ilike 'sem raça%' then lower(a.raca) else a.raca end), '') as especie, \
             case when a.paciente_id is not null then (select replace(w.p ->> 'kg', '.', ',') || ' kg, medido em ' \
                 || to_char((w.p ->> 'em')::timestamptz at time zone (select c.fuso from clinicas c where c.id = p.clinica_id), 'DD/MM/YYYY') \
                 from (select peso_do_animal(p.id) as p) w) end as peso, \
             coalesce(t.endereco, nullif(concat_ws(', ', f.rua, f.numero, f.complemento, f.bairro, \
                 nullif(concat_ws(' ', f.cidade, f.uf), ''), 'CEP ' || regexp_replace(f.cep, '(\\d{5})(\\d{3})', '\\1-\\2')), '')) \
                 as endereco \
         from pacientes p left join pacientes_ficha f on f.paciente_id = p.id \
         left join animais a on a.clinica_id = p.clinica_id and a.paciente_id = p.id \
         left join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id where p.id = $1",
    )
    .bind(id)
    .bind(hoje)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let (nome, civil) = match l.nome_social {
        Some(n) if n != l.nome => (n, Some(l.nome)),
        _ => (l.nome, None),
    };
    Ok(Doente {
        civil,
        papel: Paciente {
            nome,
            cpf: l.cpf,
            nascimento: l.nascimento,
            idade: l.nascimento.map(|n| papel::idade(n, hoje)),
            idade_escrita: l.idade_escrita,
            sexo: l.sexo,
            especie: l.especie,
            peso: l.peso,
            endereco: l.endereco,
            telefone: l.telefone,
            tutor: l.tutor,
            tutor_cpf: l.tutor_cpf,
        },
    })
}

/// Quem assina, com o que o papel e o validador do ITI pedem.
pub struct Medico {
    pub papel: Profissional,
    pub conselho: String,
    pub numero: String,
    pub uf: String,
}

impl Medico {
    /// "Dra. Marina Falcão, CRM 123456 SP"
    #[must_use]
    pub fn por_escrito(&self) -> String {
        let p = &self.papel;
        p.conselho.as_ref().map_or_else(|| p.nome.clone(), |c| format!("{}, {c}", p.nome))
    }
}

#[derive(Deserialize)]
struct Especialidade {
    nome: String,
    rqe: Option<String>,
}

/// # Errors
/// `NaoEncontrado` quando a pessoa não atende nesta clínica.
pub async fn profissional(tx: &mut Tx, id: Uuid) -> Resposta<Medico> {
    #[derive(sqlx::FromRow)]
    struct Linha {
        nome: String,
        texto: Option<String>,
        conselho: Option<String>,
        numero: Option<String>,
        uf: Option<String>,
        especialidades: Option<Json<Vec<Especialidade>>>,
        telefone: Option<String>,
        endereco: Option<String>,
    }
    let l: Linha = sqlx::query_as(
        "select p.nome, p.conselho as texto, f.conselho, f.numero, f.uf, f.especialidades, f.telefone, f.endereco \
         from profissionais p left join profissionais_ficha f on f.profissional_id = p.id where p.id = $1",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    // Sem a ficha, o registro escrito à mão costuma ser "CRM 123456 SP".
    let texto = l.texto.clone().unwrap_or_default();
    let mut partes = texto.split([' ', '/', '-']).filter(|p| !p.is_empty());
    let mut parte = |v: Option<String>| {
        let do_texto = partes.next().unwrap_or_default().to_owned();
        v.unwrap_or(do_texto)
    };
    let (conselho, numero, uf) = (parte(l.conselho), parte(l.numero), parte(l.uf));
    let especialidade = l
        .especialidades
        .map(|e| {
            let uma = |e: Especialidade| match e.rqe.filter(|r| !r.is_empty()) {
                Some(r) => format!("{}, RQE {r}", e.nome),
                None => e.nome,
            };
            e.0.into_iter().map(uma).collect::<Vec<_>>().join("; ")
        })
        .filter(|e| !e.is_empty());
    Ok(Medico {
        papel: Profissional {
            nome: l.nome,
            conselho: l.texto,
            especialidade,
            contato: l.telefone,
            endereco: l.endereco,
        },
        conselho,
        numero,
        uf,
    })
}
