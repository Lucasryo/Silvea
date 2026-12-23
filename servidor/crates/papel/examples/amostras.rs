//! Desenha uma folha de cada peça na pasta pedida: `cargo run -p papel --example amostras -- pasta [começo do nome]`.

use std::{error::Error, fs, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let pasta = args.next().ok_or("diga a pasta")?;
    let so = args.next().unwrap_or_default();
    fs::create_dir_all(&pasta)?;
    let mut errou = false;
    for (nome, folha) in papel::exemplos::todas()
        .into_iter()
        .chain([("etiquetas", papel::exemplos::etiquetas())])
        .filter(|(n, _)| n.starts_with(&so))
    {
        match papel::desenha(&folha) {
            Ok(pdf) => fs::write(Path::new(&pasta).join(format!("{nome}.pdf")), pdf)?,
            Err(e) => {
                eprintln!("{nome}: {e}");
                errou = true;
            }
        }
    }
    if errou { Err("nem todas saíram".into()) } else { Ok(()) }
}
