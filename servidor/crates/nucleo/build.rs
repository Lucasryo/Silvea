//! Migração nova precisa entrar no programa: sem isto o cargo não percebe arquivo que acabou de nascer.
#![allow(clippy::print_stdout)]
fn main() {
    println!("cargo:rerun-if-changed=../../../banco/migracoes");
}
