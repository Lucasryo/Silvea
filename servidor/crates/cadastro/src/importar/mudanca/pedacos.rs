//! O arquivo que chegou, lido do banco como se estivesse no disco. O contêiner não escreve em disco, os dois servidores
//! precisam alcançar o mesmo arquivo, e um pacote de 2 GB não pode ficar inteiro na memória: só quatro pedaços ficam.

use std::{
    collections::VecDeque,
    io::{Error, ErrorKind, Read, Result, Seek, SeekFrom},
};

use nucleo::App;
use tokio::runtime::Handle;
use uuid::Uuid;

/// Um mega. O último pedaço é o que sobrou.
pub const PEDACO: usize = 1 << 20;
const GUARDA: usize = 4;

pub struct Pedacos {
    app: App,
    clinica: Uuid,
    arquivo: Uuid,
    tamanho: u64,
    onde: u64,
    rt: Handle,
    perto: VecDeque<(i32, Vec<u8>)>,
}

impl Pedacos {
    /// Só funciona fora das linhas que atendem pedidos: cada leitura espera o banco.
    pub fn novo(app: App, clinica: Uuid, arquivo: Uuid, tamanho: u64) -> Self {
        Self { app, clinica, arquivo, tamanho, onde: 0, rt: Handle::current(), perto: VecDeque::new() }
    }

    fn busca(&self, n: i32) -> Result<Vec<u8>> {
        self.rt
            .block_on(async {
                let mut tx = self.app.tx_da_clinica(self.clinica).await?;
                let b: Option<Vec<u8>> =
                    sqlx::query_scalar("select bytes from mudanca_pedacos where arquivo_id = $1 and n = $2")
                        .bind(self.arquivo)
                        .bind(n)
                        .fetch_optional(&mut *tx)
                        .await?;
                tx.commit().await?;
                nucleo::Resposta::Ok(b)
            })
            .map_err(|e| Error::other(e.to_string()))?
            .ok_or_else(|| Error::from(ErrorKind::UnexpectedEof))
    }
}

impl Read for Pedacos {
    fn read(&mut self, b: &mut [u8]) -> Result<usize> {
        if self.onde >= self.tamanho || b.is_empty() {
            return Ok(0);
        }
        let n = i32::try_from(self.onde / PEDACO as u64).map_err(Error::other)?;
        if !self.perto.iter().any(|p| p.0 == n) {
            let p = self.busca(n)?;
            if self.perto.len() == GUARDA {
                self.perto.pop_front();
            }
            self.perto.push_back((n, p));
        }
        let Some(p) = self.perto.iter().find(|p| p.0 == n) else {
            return Err(ErrorKind::UnexpectedEof.into());
        };
        let dentro = usize::try_from(self.onde % PEDACO as u64).map_err(Error::other)?;
        let resto = p.1.get(dentro..).filter(|r| !r.is_empty()).ok_or(ErrorKind::UnexpectedEof)?;
        let k = resto.len().min(b.len());
        b[..k].copy_from_slice(&resto[..k]);
        self.onde += k as u64;
        Ok(k)
    }
}

impl Seek for Pedacos {
    fn seek(&mut self, p: SeekFrom) -> Result<u64> {
        let novo = match p {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.tamanho.checked_add_signed(n),
            SeekFrom::Current(n) => self.onde.checked_add_signed(n),
        };
        self.onde = novo.ok_or(ErrorKind::InvalidInput)?;
        Ok(self.onde)
    }
}
