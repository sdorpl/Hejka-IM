//! Serwer GG do testów i pokazów: `hejka-gg-testserver [adres:port]` (domyślnie
//! `127.0.0.1:18074`). Konto 1234, hasło „tajne”, kontakty 555 i 777; odpowiada „echo”.

use hejka_gg::testserver::{TestServer, start};

#[tokio::main]
async fn main() {
    let addr = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:18074".into());
    match start(&addr, TestServer::default()).await {
        Ok((port, _)) => {
            println!("Serwer GG (testowy) na porcie {port}: numer 1234, hasło „tajne”");
            let _ = tokio::signal::ctrl_c().await;
        }
        Err(e) => {
            eprintln!("Nie można uruchomić serwera na {addr}: {e}");
            std::process::exit(1);
        }
    }
}
