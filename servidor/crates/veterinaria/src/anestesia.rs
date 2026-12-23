//! O que vai para a ficha anestésica em papel: os números da linha viram desenho, e continuam escritos no quadro.

use nucleo::{Erro, Resposta, Sessao, banco::Tx};
use papel::{Anestesia, Celula, Coluna, Faixa, Grafico, Par, Profissional, Quadro, Tipo, escrita::em_hora};
use serde_json::Value;
use time::{Duration, PrimitiveDateTime};
use uuid::Uuid;

use crate::cirurgia::ROTEIRO;

/// Mais do que cabe em um dia inteiro de anestesia, de minuto em minuto.
const NO_PAPEL: i64 = 1500;

#[derive(sqlx::FromRow)]
struct Ponto {
    /// Na hora da clínica.
    quando: PrimitiveDateTime,
    tipo: String,
    fc: Option<i16>,
    fr: Option<i16>,
    spo2: Option<i16>,
    temp: Option<f64>,
    pas: Option<i16>,
    etco2: Option<i16>,
    nota: Option<String>,
    remedio: Option<String>,
    dose: Option<String>,
    por: Option<String>,
}

type Mede = fn(&Ponto) -> Option<f64>;
const MEDIDAS: [(&str, &str, Mede); 6] = [
    ("Coração", "bpm", |p| p.fc.map(f64::from)),
    ("Respiração", "rpm", |p| p.fr.map(f64::from)),
    ("Saturação", "%", |p| p.spo2.map(f64::from)),
    ("Temperatura", "°C", |p| p.temp),
    ("Pressão sistólica", "mmHg", |p| p.pas.map(f64::from)),
    ("Gás carbônico", "mmHg", |p| p.etco2.map(f64::from)),
];

#[derive(sqlx::FromRow)]
struct Cabeca {
    paciente_id: Uuid,
    nome: String,
    especie: Option<String>,
    raca: Option<String>,
    tutor: Option<String>,
    peso: Option<f64>,
    alergias: Vec<String>,
    procedimento: String,
    risco: Option<i16>,
    jejum_desde: Option<PrimitiveDateTime>,
    comecou_em: Option<PrimitiveDateTime>,
    terminou_em: Option<PrimitiveDateTime>,
    equipe: Value,
    checagem: Value,
    descricao: Option<String>,
    profissional_id: Option<Uuid>,
}

pub struct Ficha {
    pub paciente_id: Uuid,
    pub profissional_id: Option<Uuid>,
    pub nome: String,
    cabeca: Cabeca,
    linha: Vec<Ponto>,
}

pub async fn le(tx: &mut Tx, s: &Sessao, id: Uuid) -> Resposta<Ficha> {
    let cabeca: Cabeca = sqlx::query_as(
        "select c.paciente_id, coalesce(p.nome_social, p.nome) as nome, a.especie, a.raca, t.nome as tutor, \
             (peso_do_animal(p.id) ->> 'kg')::float8 as peso, \
             array(select l.substancia from alergias l where l.clinica_id = c.clinica_id and l.paciente_id = c.paciente_id \
                 and l.retirada_em is null order by l.substancia) as alergias, \
             c.procedimento, c.risco, c.jejum_desde at time zone $2 as jejum_desde, c.comecou_em at time zone $2 as comecou_em, \
             c.terminou_em at time zone $2 as terminou_em, c.equipe, c.checagem, c.descricao, c.profissional_id \
         from cirurgias c join pacientes p on p.clinica_id = c.clinica_id and p.id = c.paciente_id \
             left join animais a on a.clinica_id = c.clinica_id and a.paciente_id = c.paciente_id \
             left join tutores t on t.clinica_id = a.clinica_id and t.id = a.tutor_id where c.id = $1",
    )
    .bind(id)
    .bind(&s.clinica.fuso)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or(Erro::NaoEncontrado)?;
    let linha = sqlx::query_as(
        "select l.quando at time zone $2 as quando, l.tipo, l.fc, l.fr, l.spo2, l.temp::float8 as temp, l.pas, l.etco2, l.nota, l.remedio, l.dose, \
             (select u.nome from usuarios u where u.clinica_id = l.clinica_id and u.id = l.por) as por \
         from cirurgia_linha l where l.cirurgia_id = $1 order by l.quando, l.id limit $3",
    )
    .bind(id)
    .bind(&s.clinica.fuso)
    .bind(NO_PAPEL)
    .fetch_all(&mut **tx)
    .await?;
    Ok(Ficha {
        paciente_id: cabeca.paciente_id,
        profissional_id: cabeca.profissional_id,
        nome: cabeca.nome.clone(),
        cabeca,
        linha,
    })
}

/// 38.4 vira "38,4", e 120 fica "120".
fn numero(v: f64) -> String {
    let t = format!("{v:.1}").replace('.', ",");
    t.strip_suffix(",0").map(str::to_owned).unwrap_or(t)
}

fn quando(q: PrimitiveDateTime) -> String {
    format!("{} às {}", papel::escrita::em_data(q.date()), em_hora(q.time()))
}

fn celula(t: Option<&String>) -> Celula {
    t.map_or(Celula::Vazio, |t| Celula::Texto(t.clone()))
}

fn quadro(titulo: &str, colunas: Vec<Coluna>, linhas: Vec<Vec<Celula>>) -> Option<Quadro> {
    (!linhas.is_empty()).then(|| Quadro {
        titulo: Some(titulo.into()),
        nota: None,
        colunas,
        linhas,
        total: None,
    })
}

/// O desenho precisa de pelo menos dois pontos da mesma medida. Um só já está dito no quadro.
fn grafico(l: &[Ponto]) -> Option<Grafico> {
    let (de, ate) = (l.first()?.quando, l.last()?.quando);
    let dura = (ate - de).as_seconds_f32();
    if dura <= 0.0 {
        return None;
    }
    let x = |q: PrimitiveDateTime| (q - de).as_seconds_f32() / dura;
    let faixas: Vec<Faixa> = MEDIDAS
        .iter()
        .filter_map(|(nome, unidade, mede)| {
            let v: Vec<(f32, f64)> = l.iter().filter_map(|p| Some((x(p.quando), mede(p)?))).collect();
            if v.len() < 2 {
                return None;
            }
            let (menor, maior) = v.iter().fold((f64::MAX, f64::MIN), |(a, b), (_, v)| (a.min(*v), b.max(*v)));
            // Tudo igual é uma reta no meio, e não no chão.
            let y = |v: f64| if maior > menor { ((v - menor) / (maior - menor)) as f32 } else { 0.5 };
            Some(Faixa {
                nome: (*nome).into(),
                unidade: (*unidade).into(),
                menor: numero(menor),
                maior: numero(maior),
                pontos: v.into_iter().map(|(x, v)| (x, y(v))).collect(),
            })
        })
        .collect();
    if faixas.is_empty() {
        return None;
    }
    let partes: i32 = if dura >= 1200.0 { 4 } else { 1 };
    let horas = (0..=partes)
        .map(|i| {
            let f = i as f32 / partes as f32;
            (f, em_hora((de + Duration::seconds_f32(dura * f)).time()))
        })
        .collect();
    let marcas = l
        .iter()
        .filter(|p| p.tipo == "remedio")
        .zip(1..)
        .map(|(p, n)| (x(p.quando), n.to_string()))
        .collect();
    Some(Grafico { faixas, horas, marcas })
}

fn especie(e: &str) -> &str {
    match e {
        "cao" => "Cão",
        "gato" => "Gato",
        "ave" => "Ave",
        "roedor" => "Roedor",
        "coelho" => "Coelho",
        "reptil" => "Réptil",
        "cavalo" => "Cavalo",
        "bovino" => "Bovino",
        _ => "Outro",
    }
}

fn faz(p: &str) -> &str {
    match p {
        "cirurgia" => "Cirurgia",
        "anestesia" => "Anestesia",
        "auxiliar" => "Auxiliar",
        "instrumentacao" => "Instrumentação",
        _ => "Apoio",
    }
}

impl Ficha {
    fn dados(&self) -> Vec<Par> {
        let c = &self.cabeca;
        let mut d = vec![];
        let mut poe = |r: &str, v: Option<String>| d.extend(v.map(|v| Par::novo(r, v)));
        poe("Espécie", c.especie.as_deref().map(|e| especie(e).to_owned()));
        poe("Raça", c.raca.clone());
        poe("Tutor", c.tutor.clone());
        poe("Peso", c.peso.map(|p| format!("{} kg", p.to_string().replace('.', ","))));
        poe("Risco", c.risco.map(|r| format!("ASA {r}")));
        poe("Jejum desde", c.jejum_desde.map(quando));
        poe("Começou", c.comecou_em.map(quando));
        poe("Terminou", c.terminou_em.map(quando));
        for p in c.equipe.as_array().into_iter().flatten() {
            poe(faz(p["papel"].as_str().unwrap_or_default()), p["nome"].as_str().map(str::to_owned));
        }
        d
    }

    fn quadros(&self) -> Vec<Quadro> {
        let hora = |p: &Ponto| Celula::Hora(p.quando.time());
        let de = |t: &'static str| self.linha.iter().filter(move |p| p.tipo == t);
        let c = Coluna::nova;
        let larga = |t: &'static str, peso| Coluna { peso, ..c(t, Tipo::Texto) };
        let remedios = de("remedio")
            .zip(1..)
            .map(|(p, n)| {
                vec![
                    Celula::Inteiro(n),
                    hora(p),
                    celula(p.remedio.as_ref()),
                    celula(p.dose.as_ref()),
                    celula(p.nota.as_ref()),
                    celula(p.por.as_ref()),
                ]
            })
            .collect();
        let eventos =
            de("evento").map(|p| vec![hora(p), celula(p.nota.as_ref()), celula(p.por.as_ref())]).collect();
        let medidas = de("medida")
            .map(|p| {
                let mut l = vec![hora(p)];
                l.extend(MEDIDAS.iter().map(|m| m.2(p).map_or(Celula::Vazio, |v| Celula::Texto(numero(v)))));
                l.push(celula(p.nota.as_ref()));
                l
            })
            .collect();
        let roteiro = ROTEIRO
            .iter()
            .flat_map(|e| {
                let feitos = &self.cabeca.checagem[e.id];
                e.itens.iter().enumerate().map(move |(n, i)| {
                    let feito = feitos.as_array().is_some_and(|l| l.iter().any(|x| x == i.id));
                    vec![
                        // O nome da parada só na primeira linha dela.
                        if n == 0 { e.titulo.into() } else { Celula::Vazio },
                        i.texto.into(),
                        if feito { "Conferido" } else { "Não foi marcado" }.into(),
                    ]
                })
            })
            .collect();
        [
            quadro(
                "Remédios",
                vec![
                    c("Nº", Tipo::Numero),
                    c("Hora", Tipo::Quando),
                    larga("Remédio", 3),
                    larga("Dose", 3),
                    larga("Nota", 3),
                    larga("Quem anotou", 2),
                ],
                remedios,
            ),
            quadro(
                "O que aconteceu",
                vec![c("Hora", Tipo::Quando), larga("Evento", 6), larga("Quem anotou", 2)],
                eventos,
            ),
            quadro(
                "Medidas",
                vec![
                    c("Hora", Tipo::Quando),
                    c("Coração", Tipo::Numero),
                    c("Resp.", Tipo::Numero),
                    c("Sat. %", Tipo::Numero),
                    c("Temp. °C", Tipo::Numero),
                    c("Pressão", Tipo::Numero),
                    c("CO2", Tipo::Numero),
                    larga("Nota", 3),
                ],
                medidas,
            ),
            quadro("Roteiro de segurança", vec![larga("Quando", 3), larga("Item", 6), larga("", 2)], roteiro),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub fn desenha(self, assina: Option<Profissional>) -> Anestesia {
        Anestesia {
            dados: self.dados(),
            grafico: grafico(&self.linha),
            quadros: self.quadros(),
            nome: self.cabeca.nome,
            procedimento: self.cabeca.procedimento,
            alergias: self.cabeca.alergias,
            descricao: self.cabeca.descricao,
            assina,
        }
    }
}

#[cfg(test)]
mod testes {
    use time::macros::datetime;

    use super::*;

    fn ponto(minuto: i64, tipo: &str, fc: Option<i16>) -> Ponto {
        Ponto {
            quando: datetime!(2026-12-21 09:00) + Duration::minutes(minuto),
            tipo: tipo.into(),
            fc,
            fr: None,
            spo2: None,
            temp: None,
            pas: None,
            etco2: None,
            nota: None,
            remedio: None,
            dose: None,
            por: None,
        }
    }

    #[test]
    fn desenho_vai_de_ponta_a_ponta() {
        let g = grafico(&[
            ponto(0, "remedio", None),
            ponto(10, "medida", Some(120)),
            ponto(40, "medida", Some(80)),
        ])
        .unwrap();
        assert_eq!(g.faixas.len(), 1);
        assert_eq!((g.faixas[0].menor.as_str(), g.faixas[0].maior.as_str()), ("80", "120"));
        assert_eq!(g.faixas[0].pontos, [(0.25, 1.0), (1.0, 0.0)]);
        assert_eq!((g.horas.len(), g.horas[0].1.as_str(), g.horas[4].1.as_str()), (5, "09:00", "09:40"));
        assert_eq!(g.marcas, [(0.0, "1".to_owned())]);
        assert!(grafico(&[ponto(0, "medida", Some(90))]).is_none());
        assert!(grafico(&[]).is_none());
        let reta = grafico(&[ponto(0, "medida", Some(90)), ponto(5, "medida", Some(90))]).unwrap();
        assert_eq!(reta.faixas[0].pontos, [(0.0, 0.5), (1.0, 0.5)]);
    }

    #[test]
    fn numero_escrito_como_se_le() {
        assert_eq!((numero(38.4), numero(120.0), numero(0.0)), ("38,4".into(), "120".into(), "0".into()));
    }
}
