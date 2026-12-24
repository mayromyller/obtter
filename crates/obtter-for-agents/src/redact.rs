//! Mascara dados sensíveis na chegada de cada evento, antes de qualquer corte ou busca.
//!
//! Mascarar só na saída deixaria passar um token cortado ao meio e permitiria descobrir um
//! valor por tentativas na busca. O mesmo valor recebe sempre o mesmo número.

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;

use obtter_core::protocol::{Body, Event, Headers, NetworkEvent};
use obtter_core::text::strip_ansi;
use regex::{Captures, Regex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Secret,
    Email,
    Phone,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Secret => "oculto",
            Self::Email => "email",
            Self::Phone => "telefone",
        }
    }
}

macro_rules! regex {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).expect("regex"));
    };
}

// Nome de campo seguido de ":" ou "=", com ou sem aspas, inclusive em JSON dentro de texto.
regex!(
    FIELD,
    r#"([A-Za-z_][\w.\-\[\]%]{0,99})(?:\\*["'])?\s*(?:=>|[:=])\s*"#
);
regex!(USER_INFO, r"(://[^/\s:@]+:)([^/\s@]+)@");
regex!(SCHEME, r"\b((?i:bearer)\s+)([A-Za-z0-9._~+/=\-]{6,})");
regex!(JWT, r"\beyJ[\w\-]{8,}(?:\.[\w\-]*){0,2}");
regex!(
    EMAIL,
    r"[A-Za-z0-9._%+\-]+(?:@|%40)[A-Za-z0-9\-]+(?:\.[A-Za-z0-9\-]+)*\.[A-Za-z]{2,}"
);
regex!(CPF, r"\b\d{3}\.\d{3}\.\d{3}-\d{2}\b");
regex!(
    CARD,
    r"\b(?:\d{4}[ \-]\d{4}[ \-]\d{4}[ \-]\d{1,7}|3[47]\d{2}[ \-]\d{6}[ \-]\d{5})\b"
);
regex!(
    PHONE,
    r"(?:\+|%2B)[1-9]\d{0,2}[ .\-]?\(?\d{1,4}\)?(?:[ .\-]?\d{2,5}){2,4}\b|\(\d{2}\) ?9?\d{4}[ \-]?\d{4}\b|\b[1-9]\d 9\d{4}[ \-]?\d{4}\b|\b9\d{4}-\d{4}\b"
);
regex!(DIGITS, r"\b\d{11,19}\b");

#[derive(Default)]
pub struct Redactor {
    hasher: RandomState,
    /// Guarda só o hash do valor original.
    known: HashMap<(Kind, u64), usize>,
    counts: HashMap<Kind, usize>,
}

impl Redactor {
    pub fn event(&mut self, event: &mut Event) {
        match event {
            Event::NetworkRequest(event)
            | Event::NetworkResponse(event)
            | Event::NetworkError(event) => self.network(event),
            Event::NativeLogs(batch) => {
                for line in &mut batch.entries {
                    // As cores saem antes: elas poderiam partir um valor ao meio.
                    let message = strip_ansi(std::mem::take(&mut line.message));
                    line.message = self.text(&message);
                }
            }
            _ => {}
        }
    }

    fn network(&mut self, event: &mut NetworkEvent) {
        event.url = self.text(&event.url);
        self.headers(&mut event.headers);
        match &mut event.body {
            Some(Body::Text { text, .. }) => *text = self.text(text),
            Some(Body::Form { fields, .. }) => {
                for field in fields {
                    if let Some(value) = &mut field.value {
                        *value = match kind_of(&field.name) {
                            Some(kind) => self.value(kind, value),
                            None => self.text(value),
                        };
                    }
                    if let Some(name) = &mut field.file_name {
                        *name = self.text(name);
                    }
                }
            }
            Some(Body::Unreadable { reason }) => *reason = self.text(reason),
            Some(Body::Binary { .. }) | None => {}
        }
    }

    fn headers(&mut self, headers: &mut Headers) {
        for (name, value) in headers {
            *value = match name.to_ascii_lowercase().as_str() {
                "cookie" | "set-cookie" => self.cookies(value),
                name => match kind_of(name) {
                    Some(kind) => self.value(kind, value),
                    None => self.text(value),
                },
            };
        }
    }

    /// Mantém os nomes dos cookies e os atributos, que ajudam a entender uma sessão perdida.
    fn cookies(&mut self, text: &str) -> String {
        let mask = |part: &str| {
            let (name, value) = part.split_once('=')?;
            let attribute = [
                "path", "domain", "expires", "max-age", "samesite", "priority",
            ];
            let plain = attribute.contains(&name.trim().to_ascii_lowercase().as_str());
            (!plain).then(|| format!("{name}={}", self.value(Kind::Secret, value)))
        };
        let mut mask = mask;
        let parts: Vec<String> = text
            .split(';')
            .map(|part| mask(part).unwrap_or_else(|| part.to_string()))
            .collect();
        parts.join(";")
    }

    /// Mascara um texto qualquer: JSON, formulário, URL ou log, mesmo cortado no fim.
    pub fn text(&mut self, text: &str) -> String {
        let text = self.fields(text);
        let text = self.replace(&USER_INFO, &text, |me, found| {
            format!("{}{}@", &found[1], me.token(Kind::Secret, &found[2]))
        });
        let text = self.replace(&SCHEME, &text, |me, found| {
            format!("{}{}", &found[1], me.value(Kind::Secret, &found[2]))
        });
        let text = self.replace(&JWT, &text, |me, found| me.token(Kind::Secret, &found[0]));
        let text = self.replace(&EMAIL, &text, |me, found| me.token(Kind::Email, &found[0]));
        let text = self.replace(&CPF, &text, |me, found| me.token(Kind::Secret, &found[0]));
        let text = self.replace(&CARD, &text, |me, found| {
            if is_card(&digits(&found[0])) {
                me.token(Kind::Secret, &found[0])
            } else {
                found[0].to_string()
            }
        });
        let text = self.replace(&PHONE, &text, |me, found| {
            // Oito dígitos bastam nos formatos brasileiros; o internacional exige dez.
            let international = found[0].starts_with(['+', '%']);
            let count = digits(&found[0].replace("%2B", "+")).len();
            if international && !(10..=15).contains(&count) {
                found[0].to_string()
            } else {
                me.token(Kind::Phone, &found[0])
            }
        });
        let whole = text.clone();
        self.replace(&DIGITS, &text, |me, found| {
            let number = &found[0];
            let start = found.get(0).map_or(0, |m| m.start());
            // A parte decimal de um número não é um documento.
            if whole[..start].ends_with('.') {
                return number.to_string();
            }
            if is_cpf(number) || is_card(number) {
                me.token(Kind::Secret, number)
            } else if is_mobile(number) {
                me.token(Kind::Phone, number)
            } else {
                number.to_string()
            }
        })
    }

    fn replace(
        &mut self,
        pattern: &Regex,
        text: &str,
        mut with: impl FnMut(&mut Self, &Captures) -> String,
    ) -> String {
        pattern
            .replace_all(text, |found: &Captures| with(self, found))
            .into_owned()
    }

    /// Mascara valores pelo nome do campo.
    fn fields(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        let mut at = 0;
        while let Some(found) = FIELD.captures_at(text, at) {
            let (Some(whole), Some(name)) = (found.get(0), found.get(1)) else {
                break;
            };
            at = whole.end();
            let Some(kind) = kind_of(name.as_str()) else {
                continue;
            };
            out.push_str(&text[copied..at]);
            let rest = &text[at..];
            let line_header = ["authorization", "cookie", "set-cookie"]
                .contains(&name.as_str().to_ascii_lowercase().as_str());
            let (masked, used) = if rest.starts_with(['[', '{']) {
                self.container(kind, rest)
            } else if let Some(string) = Quoted::parse(rest) {
                (string.with(&self.value(kind, string.content)), string.len())
            } else {
                let end = if line_header {
                    rest.find(['\n', '"', '\'']).unwrap_or(rest.len())
                } else {
                    bare_end(rest)
                };
                (self.value(kind, &rest[..end]), end)
            };
            out.push_str(&masked);
            at += used;
            copied = at;
        }
        out.push_str(&text[copied..]);
        out
    }

    /// Lista ou objeto sob um campo sensível: mascara os valores e mantém as chaves.
    fn container(&mut self, kind: Kind, text: &str) -> (String, usize) {
        let mut out = String::new();
        let (mut at, mut depth) = (0, 0);
        while let Some(c) = text[at..].chars().next() {
            let rest = &text[at..];
            if let Some(string) = Quoted::parse(rest) {
                let is_key = rest[string.len()..].trim_start().starts_with(':');
                // Frases costumam ser mensagens de validação: "password": ["is too short"].
                let phrase = string.content.contains(char::is_whitespace);
                let content = if is_key || phrase {
                    string.content.to_string()
                } else {
                    self.value(kind, string.content)
                };
                out.push_str(&string.with(&content));
                at += string.len();
                continue;
            }
            match c {
                '[' | '{' => depth += 1,
                ']' | '}' => depth -= 1,
                c if c.is_ascii_alphanumeric() || c == '-' => {
                    let end = bare_end(rest).max(1);
                    out.push_str(&self.value(kind, &rest[..end]));
                    at += end;
                    continue;
                }
                _ => {}
            }
            out.push(c);
            at += c.len_utf8();
            if depth == 0 {
                break;
            }
        }
        (out, at)
    }

    /// Mascara o valor de um campo sensível. Valores vazios ficam: a falta deles é evidência.
    fn value(&mut self, kind: Kind, value: &str) -> String {
        let empty = [
            "null",
            "undefined",
            "none",
            "true",
            "false",
            "nan",
            "[object object]",
        ];
        let trimmed = value.trim();
        let placeholder = ["[oculto:", "[email:", "[telefone:"]
            .iter()
            .any(|start| trimmed.starts_with(start));
        if !trimmed.contains(char::is_alphanumeric)
            || placeholder
            || empty.contains(&trimmed.to_ascii_lowercase().as_str())
        {
            return value.to_string();
        }
        if kind == Kind::Phone && digits(trimmed).len() < 8 {
            return value.to_string();
        }
        if let Some((scheme, rest)) = trimmed.split_once(' ') {
            if ["bearer", "basic", "token"].contains(&scheme.to_ascii_lowercase().as_str()) {
                return format!("{scheme} {}", self.value(kind, rest));
            }
        }
        self.token(kind, trimmed)
    }

    fn token(&mut self, kind: Kind, value: &str) -> String {
        let numeric = value
            .chars()
            .all(|c| c.is_ascii_digit() || " .-+()".contains(c));
        let key = match kind {
            // O mesmo telefone pode vir com e sem o código do Brasil.
            Kind::Phone => {
                let digits = digits(&value.replace("%2B", "+"));
                match digits.strip_prefix("55") {
                    Some(local) if digits.len() >= 12 => local.to_string(),
                    _ => digits,
                }
            }
            Kind::Email => value.to_lowercase().replace("%40", "@"),
            Kind::Secret if numeric => digits(value),
            Kind::Secret => value.to_string(),
        };
        let hash = self.hasher.hash_one(key);
        let count = self.counts.entry(kind).or_default();
        let number = *self.known.entry((kind, hash)).or_insert_with(|| {
            *count += 1;
            *count
        });
        format!("[{}:{number}]", kind.label())
    }
}

/// Uma string entre aspas, simples ou escapadas (`\"`), que pode não terminar.
struct Quoted<'a> {
    open: &'a str,
    content: &'a str,
    close: &'a str,
}

impl<'a> Quoted<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let escapes = text.bytes().take_while(|b| *b == b'\\').count();
        let quote = *text.as_bytes().get(escapes)?;
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        let open = &text[..=escapes];
        let rest = &text[open.len()..];
        let mut run = 0;
        for (at, byte) in rest.bytes().enumerate() {
            if byte == b'\\' {
                run += 1;
                continue;
            }
            let closes = if escapes == 0 {
                run % 2 == 0
            } else {
                run <= escapes
            };
            if byte == quote && closes {
                let end = if escapes == 0 { at } else { at - run };
                return Some(Self {
                    open,
                    content: &rest[..end],
                    close: &rest[end..=at],
                });
            }
            run = 0;
        }
        Some(Self {
            open,
            content: rest,
            close: "",
        })
    }

    fn len(&self) -> usize {
        self.open.len() + self.content.len() + self.close.len()
    }

    fn with(&self, content: &str) -> String {
        format!("{}{content}{}", self.open, self.close)
    }
}

fn bare_end(text: &str) -> usize {
    text.char_indices()
        .find(|(at, c)| {
            c.is_whitespace()
                || ",;&}])\"'<>|\\".contains(*c)
                || (*c == '#' && is_fragment(&text[at + 1..]))
        })
        .map_or(text.len(), |(at, _)| at)
}

/// Fragmento de URL com campos, como `#access_token=…`. Fora disso, "#" pode ser parte da senha.
fn is_fragment(text: &str) -> bool {
    let name = text.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    name.is_some_and(|end| end > 0 && text[end..].starts_with('='))
}

/// O que um campo guarda, pelo nome: `accessToken`, `user[password]`, `x-api-key`.
fn kind_of(name: &str) -> Option<Kind> {
    const WORDS: [&str; 22] = [
        "password",
        "passwd",
        "pwd",
        "passcode",
        "passphrase",
        "senha",
        "secret",
        "token",
        "tokens",
        "credential",
        "credentials",
        "authorization",
        "cookie",
        "cookies",
        "jwt",
        "otp",
        "pin",
        "cvv",
        "cvc",
        "cpf",
        "ssn",
        "signature",
    ];
    const PARTS: [&str; 11] = [
        "password",
        "senha",
        "secret",
        "apikey",
        "accesskey",
        "privatekey",
        "cardnumber",
        "numerocartao",
        "numerodocartao",
        "securitycode",
        "sessionid",
    ];
    // Falam do segredo sem contê-lo: tokenType, hasPassword, max_tokens.
    const ABOUT_END: [&str; 14] = [
        "type",
        "count",
        "limit",
        "length",
        "size",
        "expiry",
        "expiration",
        "error",
        "errors",
        "valid",
        "required",
        "strength",
        "status",
        "policy",
    ];
    const ABOUT_START: [&str; 7] = ["has", "is", "max", "min", "total", "num", "requires"];
    const PHONES: [&str; 9] = [
        "phone",
        "phones",
        "telefone",
        "telefones",
        "celular",
        "cellphone",
        "whatsapp",
        "mobile",
        "tel",
    ];

    let words = words(name);
    let (first, last) = (words.first()?.as_str(), words.last()?.as_str());
    let joined = words.concat();
    if ABOUT_END.contains(&last)
        || ABOUT_START.contains(&first)
        || joined.ends_with("expiresin")
        || joined.ends_with("expiresat")
    {
        return None;
    }
    if words.iter().any(|word| WORDS.contains(&word.as_str()))
        || PARTS.iter().any(|part| joined.contains(part))
        || joined.ends_with("token")
    {
        return Some(Kind::Secret);
    }
    (PHONES.contains(&last) || joined.ends_with("phonenumber") || joined.ends_with("phone"))
        .then_some(Kind::Phone)
}

/// Palavras em minúsculas de um nome em camelCase, snake_case ou com colchetes.
fn words(name: &str) -> Vec<String> {
    let name = name.replace("%5B", "[").replace("%5D", "]");
    let mut words = vec![String::new()];
    let mut lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            words.push(String::new());
            lower = false;
            continue;
        }
        if c.is_uppercase() && lower {
            words.push(String::new());
        }
        lower = c.is_lowercase() || c.is_ascii_digit();
        if let Some(word) = words.last_mut() {
            word.extend(c.to_lowercase());
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

fn values(number: &str) -> Vec<u32> {
    number.chars().filter_map(|c| c.to_digit(10)).collect()
}

fn is_cpf(number: &str) -> bool {
    let n = values(number);
    if n.len() != 11 || n.iter().all(|d| *d == n[0]) {
        return false;
    }
    [9, 10].iter().all(|&size| {
        let sum: u32 = (0..size).map(|i| n[i] * (size + 1 - i) as u32).sum();
        n[size] == sum * 10 % 11 % 10
    })
}

/// Tamanho e início das bandeiras, para não confundir com horários e ids, e o dígito final.
fn is_card(number: &str) -> bool {
    let shape = matches!(
        (number.len(), number.as_bytes().first()),
        (13 | 19, Some(b'4'))
            | (14 | 15, Some(b'3'))
            | (16, Some(b'2'..=b'6'))
            | (17..=19, Some(b'6'))
    );
    let sum: u32 = values(number)
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| match (i % 2, d * 2) {
            (0, _) => *d,
            (_, double) if double > 9 => double - 9,
            (_, double) => double,
        })
        .sum();
    shape && sum.is_multiple_of(10)
}

/// Celular brasileiro sem formatação: DDD, 9 e oito dígitos, com ou sem o 55.
fn is_mobile(number: &str) -> bool {
    let local = match number.len() {
        11 => number,
        13 => match number.strip_prefix("55") {
            Some(local) => local,
            None => return false,
        },
        _ => return false,
    };
    let n = local.as_bytes();
    n[0] != b'0' && n[1] != b'0' && n[2] == b'9'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(text: &str) -> String {
        Redactor::default().text(text)
    }

    fn network(json: serde_json::Value) -> NetworkEvent {
        let mut base = serde_json::json!({ "type": "network.request", "id": "1" });
        base.as_object_mut()
            .unwrap()
            .extend(json.as_object().unwrap().clone());
        let mut event: Event = serde_json::from_value(base).unwrap();
        Redactor::default().event(&mut event);
        let Event::NetworkRequest(event) = event else {
            panic!("request")
        };
        event
    }

    #[test]
    fn headers_keep_the_scheme_and_cookie_names() {
        let event = network(serde_json::json!({ "headers": [
            ["Authorization", "Bearer abc.def"],
            ["proxy-authorization", "Basic dXNlcjpwYXNz"],
            ["X-API-Key", "k-123"],
            ["access-token", "zzz"],
            ["Cookie", "sid=abc; tema=escuro"],
            ["set-cookie", "sid=abc; Path=/; HttpOnly"],
            ["authorization", "Bearer undefined"],
            ["content-type", "application/json"],
        ] }));
        let values: Vec<&str> = event.headers.iter().map(|(_, v)| v.as_str()).collect();
        assert_eq!(
            values,
            [
                "Bearer [oculto:1]",
                "Basic [oculto:2]",
                "[oculto:3]",
                "[oculto:4]",
                "sid=[oculto:5]; tema=[oculto:6]",
                "sid=[oculto:5]; Path=/; HttpOnly",
                "Bearer undefined",
                "application/json",
            ]
        );
    }

    #[test]
    fn json_is_masked_by_field_and_keeps_the_rest() {
        assert_eq!(
            mask(
                r#"{"id":12345678901234567890,"password":"a\"b c","cvv":123,"senha":"","accessToken":null}"#
            ),
            r#"{"id":12345678901234567890,"password":"[oculto:1]","cvv":[oculto:2],"senha":"","accessToken":null}"#
        );
        assert_eq!(
            mask(r#"{"tokens":["a1","b2"],"secret":{"value":"x","n":7},"name":"Ana"}"#),
            r#"{"tokens":["[oculto:1]","[oculto:2]"],"secret":{"value":"[oculto:3]","n":[oculto:4]},"name":"Ana"}"#
        );
        assert_eq!(
            mask(
                r#"{"email":"Ana@x.com","outro":"ana@x.com","phone_number":"+55 11 98765-4321","celular":"11987654321"}"#
            ),
            r#"{"email":"[email:1]","outro":"[email:1]","phone_number":"[telefone:1]","celular":"[telefone:1]"}"#
        );
    }

    #[test]
    fn evidence_about_a_secret_stays() {
        for text in [
            r#"{"errors":{"password":["is too short"],"email":["has already been taken"],"phone":["is invalid"]}}"#,
            r#"{"tokenType":"Bearer","expiresIn":3600,"tokenExpiresAt":1764300001000,"hasPassword":true,"max_tokens":100}"#,
            "JSON Parse error: Unexpected token: <",
            "TypeError: Cannot read property 'token' of undefined",
            "token: undefined",
            "com.x.View@3fa9c1 react@19.3.0 /node_modules/@babel/core",
            "2026-12-24T10:00:00+00:00 1764300001000 v0.12345678909",
            "/orders/5f3a-1111-2222/items/42?page=2",
        ] {
            assert_eq!(mask(text), text);
        }
    }

    #[test]
    fn truncated_and_escaped_json_is_masked() {
        assert_eq!(
            mask(r#"{"ok":1,"token":"abcdef"#),
            r#"{"ok":1,"token":"[oculto:1]"#
        );
        assert_eq!(
            mask(r#"{"tokens":["abc","de"#),
            r#"{"tokens":["[oculto:1]","[oculto:2]"#
        );
        assert_eq!(
            mask(r#"{"body":"{\"password\":\"abc\",\"n\":1}"}"#),
            r#"{"body":"{\"password\":\"[oculto:1]\",\"n\":1}"}"#
        );
    }

    #[test]
    fn urls_and_forms_are_masked() {
        let event = network(serde_json::json!({
            "url": "https://ana:s3nha@a.b/u/ana%40x.com?token=abc&page=2&user%5Bpassword%5D=x&tel=%2B5511987654321#access_token=zz",
            "body": { "kind": "form", "fields": [
                { "name": "senha", "value": "123" },
                { "name": "nota", "value": "ligar 11 98765-4321" },
                { "name": "foto", "fileName": "eu.png" },
            ] },
        }));
        assert_eq!(
            event.url,
            "https://ana:[oculto:4]@a.b/u/[email:1]?token=[oculto:1]&page=2&user%5Bpassword%5D=[oculto:2]&tel=[telefone:1]#access_token=[oculto:3]"
        );
        let Some(Body::Form { fields, .. }) = event.body else {
            panic!("form")
        };
        assert_eq!(fields[0].value.as_deref(), Some("[oculto:5]"));
        assert_eq!(fields[1].value.as_deref(), Some("ligar [telefone:1]"));
        assert_eq!(fields[2].file_name.as_deref(), Some("eu.png"));
        assert_eq!(
            mask("user=ana&password=a%20b&x=1"),
            "user=ana&password=[oculto:1]&x=1"
        );
    }

    #[test]
    fn free_text_is_masked_by_format() {
        assert_eq!(
            mask("Authorization: Bearer abc def\nfim"),
            "Authorization: Bearer [oculto:1]\nfim"
        );
        assert_eq!(mask("usou bearer abcdef123"), "usou bearer [oculto:1]");
        assert_eq!(mask("jwt eyJhbGciOiJI.eyJzdWIi.abc-_x!"), "jwt [oculto:1]!");
        // O mesmo CPF com e sem pontuação.
        assert_eq!(
            mask("529.982.247-25 e 52998224725"),
            "[oculto:1] e [oculto:1]"
        );
        assert_eq!(
            mask("4111 1111 1111 1111, 4111111111111111"),
            "[oculto:1], [oculto:1]"
        );
        assert_eq!(mask("4111 1111 1111 1112"), "4111 1111 1111 1112");
        assert_eq!(
            mask("(11) 98765-4321 / +5511987654321"),
            "[telefone:1] / [telefone:1]"
        );
    }

    #[test]
    fn colors_cannot_split_a_value_in_a_log() {
        let mut event: Event = serde_json::from_value(serde_json::json!({
            "type": "native.logs",
            "entries": [{ "message": "token=abc\u{1b}[31mdef fim" }],
        }))
        .unwrap();
        Redactor::default().event(&mut event);
        let Event::NativeLogs(logs) = event else {
            panic!("logs")
        };
        assert_eq!(logs.entries[0].message, "token=[oculto:1] fim");
    }

    #[test]
    fn masking_twice_changes_nothing() {
        let mut redactor = Redactor::default();
        let once = redactor.text(r#"{"token":"abc","email":"a@b.co"} Bearer abcdefgh"#);
        assert_eq!(redactor.text(&once), once);
    }

    /// Uma falha aqui derrubaria a recepção de todos os eventos.
    #[test]
    fn odd_text_never_panics() {
        let pieces = [
            "token", "\"", "\\", "'", ":", "=", "[", "]", "{", "}", "é", "🚀", " ", "1", "%", "#",
            "senha=", "\\\"", "\n", "@", "a.b", ",",
        ];
        let mut seed = 7_u64;
        let mut redactor = Redactor::default();
        for _ in 0..20_000 {
            let mut text = String::new();
            for _ in 0..12 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                text.push_str(pieces[(seed >> 33) as usize % pieces.len()]);
            }
            redactor.text(&text);
        }
    }
}
