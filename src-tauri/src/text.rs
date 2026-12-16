//! Utilitários de texto compartilhados entre as funcionalidades.

/// Corta em até `limit` bytes sem partir um caractere UTF-8.
pub fn truncate(mut text: String, limit: usize) -> (String, bool) {
    if text.len() <= limit {
        return (text, false);
    }
    let mut end = limit;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    text.shrink_to_fit();
    (text, true)
}

const ESC: char = '\u{1b}';
const BEL: char = '\u{7}';

/// Remove sequências de escape ANSI (cores de terminal), que apareceriam como lixo na tela.
pub fn strip_ansi(text: String) -> String {
    if !text.contains(ESC) {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != ESC {
            out.push(c);
            continue;
        }
        match chars.next() {
            // CSI: parâmetros até um caractere final entre `@` e `~`.
            Some('[') => {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            // OSC: até BEL ou ESC \.
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == BEL {
                        break;
                    }
                    if c == ESC {
                        chars.next_if_eq(&'\\');
                        break;
                    }
                }
            }
            // Escape de dois caracteres, ou ESC no fim do texto.
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_on_a_utf8_boundary() {
        assert_eq!(truncate("ááá".into(), 3), ("á".into(), true));
        assert_eq!(truncate("abc".into(), 3), ("abc".into(), false));
    }

    #[test]
    fn strips_colors_and_titles_but_keeps_the_text() {
        let colored = "\u{1b}[1;31mErro\u{1b}[0m: falhou".to_string();
        assert_eq!(strip_ansi(colored), "Erro: falhou");
        let title = "\u{1b}]0;título\u{7}texto \u{1b}]8;;url\u{1b}\\link".to_string();
        assert_eq!(strip_ansi(title), "texto link");
        assert_eq!(strip_ansi("sem escape ✓".into()), "sem escape ✓");
        assert_eq!(strip_ansi("fim\u{1b}".into()), "fim");
    }
}
