use super::Telegram;
use std::sync::Arc;

pub const HELP: &str = "LTX-Fernbedienung\n/status – Konto, Ergebnis, Sperren\n/positionen – offene Positionen\n/orders – offene Orders\n/flat – alle Positionen reduce-only schließen (Bestätigung mit /flat ok)\n/cancel – alle Orders löschen\n/sperren – Handel bis Ende des Handelstags sperren\n/hilfe – diese Liste\nPositionen eröffnen, Limits ändern oder Sperren aufheben geht nur in der App.";

pub fn word(text: &str) -> String {
    text.split_whitespace().next().unwrap_or("").split('@').next().unwrap_or("").to_lowercase()
}

pub async fn handle(_tg: &Arc<Telegram>, text: &str) -> String {
    match word(text).as_str() {
        "/hilfe" | "/help" | "/start" => HELP.into(),
        _ => "Unbekannter Befehl. /hilfe zeigt alle Befehle.".into(),
    }
}
