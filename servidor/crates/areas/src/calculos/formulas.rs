//! As fórmulas, uma vez só. Entram números já conferidos, sai o número sem arredondar. Quem decide se a conta vale
//! para esta pessoa é `contas.rs`.
//!
//! De onde vem cada uma:
//! - IMC: Organização Mundial da Saúde, Obesity and overweight.
//! - Superfície corporal: Mosteller, New England Journal of Medicine, 1987, 317, 1098.
//! - CKD-EPI 2021: Inker e outros, <https://doi.org/10.1056/NEJMoa2102953>, com os coeficientes de
//!   <https://www.kidney.org/ckd-epi-creatinine-equation-2021-0>.
//! - Schwartz de 2009: <https://doi.org/10.1681/ASN.2008030287>.
//! - Cockcroft e Gault: <https://doi.org/10.1159/000180580>.
//! - Gasto da criança: FAO, OMS e UNU, 2001, capítulo 4, <https://www.fao.org/4/y5686e/y5686e06.htm>.
//! - Caminhada de 6 minutos: Britto e outros, equação 1, <https://doi.org/10.1590/S1413-35552012005000122>.
//! - Superfície do cão e do gato: Merck Veterinary Manual, tabelas de peso para superfície.
//! - Repouso do cão e do gato: AAHA, 2021, <https://doi.org/10.5326/JAAHA-MS-7232>.

/// kg/m².
pub fn imc(peso: f64, altura_cm: f64) -> f64 {
    peso / (altura_cm / 100.0).powi(2)
}

/// m², por Mosteller.
pub fn superficie(peso: f64, altura_cm: f64) -> f64 {
    (altura_cm * peso / 3600.0).sqrt()
}

/// mL/min/1,73 m², pela creatinina em mg/dL. Sem raça, como a de 2021 é.
pub fn ckd_epi_2021(creatinina: f64, idade: f64, mulher: bool) -> f64 {
    let (k, alfa, sexo) = if mulher { (0.7, -0.241, 1.012) } else { (0.9, -0.302, 1.0) };
    let r = creatinina / k;
    142.0 * r.min(1.0).powf(alfa) * r.max(1.0).powf(-1.2) * 0.9938_f64.powf(idade) * sexo
}

/// mL/min/1,73 m², da criança, à beira do leito.
pub fn schwartz_2009(altura_cm: f64, creatinina: f64) -> f64 {
    0.413 * altura_cm / creatinina
}

/// mL/min, sem corrigir pela superfície.
pub fn cockcroft_gault(idade: f64, peso: f64, creatinina: f64, mulher: bool) -> f64 {
    let v = (140.0 - idade) * peso / (72.0 * creatinina);
    if mulher { v * 0.85 } else { v }
}

/// kcal por dia, com o crescimento junto. Dos 12 aos 23 meses a própria tabela tira 7%.
pub fn gasto_da_crianca(peso: f64, idade: u16, menina: bool) -> f64 {
    let gasto = if menina {
        263.4 + 65.3 * peso - 0.454 * peso * peso
    } else {
        310.2 + 63.3 * peso - 0.263 * peso * peso
    };
    gasto * 1.01 * if idade < 2 { 0.93 } else { 1.0 }
}

/// Metros previstos em 6 minutos, no adulto brasileiro sem doença.
pub fn caminhada(idade: f64, imc: f64, homem: bool) -> f64 {
    890.46 - 6.11 * idade + 0.0345 * idade * idade + if homem { 48.87 } else { 0.0 } - 4.87 * imc
}

/// m². `k` é da espécie: 10,1 no cão e 10,0 no gato.
pub fn superficie_animal(kg: f64, k: f64) -> f64 {
    k * (kg * 1000.0).powf(2.0 / 3.0) * 1e-4
}

/// kcal por dia, em repouso.
pub fn repouso_animal(kg: f64) -> f64 {
    70.0 * kg.powf(0.75)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn perto(da: f64, certo: f64, folga: f64) {
        assert!((da - certo).abs() <= folga, "deu {da}, era {certo}");
    }

    #[test]
    fn imc_e_superficie() {
        perto(imc(70.0, 170.0), 24.22, 0.005);
        // 172 x 74 / 3600 = 3,5356.
        perto(superficie(74.0, 172.0), 1.880, 0.001);
        // 180 cm e 80 kg dão exatamente 4, e a raiz é 2. Criança de 100 cm e 16 kg: 0,4444, e a raiz é 2/3.
        perto(superficie(80.0, 180.0), 2.0, 1e-9);
        perto(superficie(16.0, 100.0), 0.666_667, 1e-5);
        perto(superficie(3.5, 50.0), 0.2205, 0.0001);
    }

    /// Ninguém publica uma tabela de exemplos desta equação. Os coeficientes foram conferidos na página da National
    /// Kidney Foundation e no código de dois pacotes do CRAN, `nephro` 1.5 e `kidney.epi` 1.4, e estes valores foram
    /// refeitos fora daqui, em outra linguagem, a partir deles.
    #[test]
    fn filtracao_do_adulto() {
        for (cr, idade, mulher, certo) in [
            (1.4, 60.0, false, 57.54),
            (1.0, 50.0, false, 91.69),
            (0.7, 58.0, true, 100.19),
            (0.5, 25.0, true, 133.40),
            (0.9, 18.0, false, 126.96),
            (5.0, 80.0, true, 8.26),
        ] {
            perto(ckd_epi_2021(cr, idade, mulher), certo, 0.01);
        }
        // Nos joelhos da curva os dois ramos se encontram.
        perto(ckd_epi_2021(0.7, 40.0, true), 142.0 * 0.9938_f64.powi(40) * 1.012, 1e-9);
        perto(ckd_epi_2021(0.9, 40.0, false), 142.0 * 0.9938_f64.powi(40), 1e-9);
    }

    #[test]
    fn filtracao_da_crianca_e_depuracao() {
        // Os exemplos dos testes do pacote `transplantr` 0.2, do CRAN.
        perto(schwartz_2009(101.0, 0.6), 69.5, 0.05);
        perto(cockcroft_gault(25.0, 60.0, 1.0, true), 81.46, 0.005);
        // 0,413 x 120 / 0,5 = 99,12.
        perto(schwartz_2009(120.0, 0.5), 99.12, 1e-9);
        perto(schwartz_2009(75.0, 0.3), 103.25, 1e-9);
        // 80 x 72 / 72 = 80, e com 15% a menos, 68.
        perto(cockcroft_gault(60.0, 72.0, 1.0, false), 80.0, 1e-9);
        perto(cockcroft_gault(60.0, 72.0, 1.0, true), 68.0, 1e-9);
        perto(cockcroft_gault(92.0, 50.0, 2.0, false), 16.667, 0.001);
    }

    /// Tabelas 4.2 e 4.3 do relatório: peso no meio do ano e a necessidade do dia. A tabela soma o crescimento
    /// medido em cada idade e a fórmula usa o 1% que o texto manda: aos 17 anos dá 17 kcal de diferença.
    #[test]
    fn gasto_da_crianca_como_na_tabela_da_fao() {
        for (peso, idade, menina, certo) in [
            (11.5, 1, false, 948.0),
            (17.7, 4, false, 1360.0),
            (33.3, 10, false, 2150.0),
            (67.8, 17, false, 3410.0),
            (10.8, 1, true, 865.0),
            (18.6, 5, true, 1330.0),
            (34.7, 10, true, 2006.0),
            (52.1, 14, true, 2449.0),
        ] {
            perto(gasto_da_crianca(peso, idade, menina), certo, certo * 0.01);
        }
        // A coluna do gasto sozinho, antes do crescimento.
        for (peso, certo) in [(53.8, 2957.0), (59.5, 3148.0), (64.4, 3299.0), (67.8, 3396.0)] {
            perto(gasto_da_crianca(peso, 15, false) / 1.01, certo, 5.0);
        }
    }

    #[test]
    fn caminhada_do_adulto() {
        // Homem de 40 anos com IMC 25: 890,46 - 244,4 + 55,2 + 48,87 - 121,75.
        perto(caminhada(40.0, 25.0, true), 628.38, 1e-6);
        perto(caminhada(40.0, 25.0, false), 579.51, 1e-6);
        // Mulher de 70 com IMC 28: 890,46 - 427,7 + 169,05 - 136,36.
        perto(caminhada(70.0, 28.0, false), 495.45, 1e-6);
        // A mediana prevista e medida no estudo fica entre 565 e 597 m, com IMC mediano de 25.
        assert!((540.0..640.0).contains(&caminhada(50.0, 25.0, true)));
    }

    /// Linhas das duas tabelas do Merck Veterinary Manual.
    #[test]
    fn superficie_do_cao_e_do_gato() {
        for (kg, certo) in [(0.5, 0.064), (1.0, 0.101), (10.0, 0.469), (25.0, 0.864), (55.0, 1.461)] {
            perto(superficie_animal(kg, 10.1), certo, 0.0006);
        }
        for (kg, certo) in [(1.0, 0.100), (3.5, 0.231), (4.5, 0.273), (10.0, 0.464)] {
            perto(superficie_animal(kg, 10.0), certo, 0.0006);
        }
    }

    #[test]
    fn repouso_do_animal() {
        // O exemplo da AAHA: 4,5 kg dão perto de 216 kcal.
        perto(repouso_animal(4.5), 216.0, 0.5);
        perto(repouso_animal(1.0), 70.0, 1e-9);
        // 16^0,75 é 8.
        perto(repouso_animal(16.0), 560.0, 1e-9);
    }
}
