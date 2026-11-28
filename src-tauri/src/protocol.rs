//! Protocolo obtter, versão 1. Os tipos do SDK React Native estão em
//! `packages/sdk-react-native/src/protocol.ts` e os exemplos em `protocol/fixtures/`.
//! Cada funcionalidade acrescenta suas variantes em `Event`.

use serde::{Deserialize, Serialize};

pub const VERSION: u32 = 1;
pub const CLOSE_UNSUPPORTED_VERSION: u16 = 4001;

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
pub enum Event {
    #[serde(rename = "hello")]
    Hello(Hello),
    #[serde(rename = "network.request")]
    NetworkRequest(NetworkEvent),
    #[serde(rename = "network.response")]
    NetworkResponse(NetworkEvent),
    #[serde(rename = "network.error")]
    NetworkError(NetworkEvent),
    #[serde(rename = "performance.sample")]
    PerformanceSample(PerformanceSample),
    #[serde(rename = "dropped")]
    Dropped { count: u64 },
    /// Tipos de versões futuras são ignorados.
    #[serde(other)]
    Unknown,
}

/// Só `protocol` é obrigatório, para uma versão nova ainda ser reconhecida e recusada.
#[derive(Debug, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    #[serde(default)]
    pub sdk: Sdk,
    #[serde(default)]
    pub device: HelloDevice,
    #[serde(default)]
    pub app: App,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Sdk {
    pub name: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HelloDevice {
    pub id: Option<String>,
    pub name: Option<String>,
    pub platform: Option<String>,
    pub os_version: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct App {
    pub name: Option<String>,
}

pub type Headers = Vec<(String, String)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FailureReason {
    Network,
    Timeout,
    Abort,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormField {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum Body {
    Text {
        text: String,
        #[serde(default)]
        size: u64,
        #[serde(default)]
        truncated: bool,
    },
    Form {
        fields: Vec<FormField>,
        #[serde(default)]
        truncated: bool,
    },
    Binary {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content_type: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<u64>,
    },
    Unreadable {
        reason: String,
    },
}

/// Campos das três mensagens de rede; os que não se aplicam ficam vazios.
#[derive(Debug, Deserialize)]
pub struct NetworkEvent {
    pub id: String,
    #[serde(default)]
    pub time: f64,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub url: String,
    pub duration: Option<f64>,
    pub status: Option<u16>,
    #[serde(default)]
    pub headers: Headers,
    pub body: Option<Body>,
    pub reason: Option<FailureReason>,
}

/// Métricas de uma janela de cerca de 1 s. Campo ausente: indisponível no aparelho.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PerformanceSample {
    /// Relógio do aparelho no fim da janela, em ms.
    pub time: f64,
    /// Duração real da janela, em ms.
    pub interval: Option<f64>,
    pub js_fps: Option<f64>,
    pub ui_fps: Option<f64>,
    /// Hz.
    pub refresh_rate: Option<f64>,
    /// Memória residente (RSS), em bytes.
    pub memory: Option<f64>,
    /// % de um núcleo.
    pub cpu: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            serde_json::from_str::<Event>(include_str!(concat!(
                "../../protocol/fixtures/",
                $name,
                ".json"
            )))
            .expect($name)
        };
    }

    #[test]
    fn parses_the_shared_fixtures() {
        let Event::Hello(hello) = fixture!("hello") else {
            panic!("hello")
        };
        assert_eq!(hello.protocol, VERSION);
        assert_eq!(hello.sdk.name.as_deref(), Some("react-native"));
        assert_eq!(hello.device.os_version.as_deref(), Some("34"));
        assert_eq!(hello.app.name.as_deref(), Some("Minha Loja"));

        let Event::NetworkRequest(request) = fixture!("network-request") else {
            panic!("request")
        };
        assert!(matches!(request.body, Some(Body::Text { size: 14, .. })));
        assert_eq!(request.headers[0].0, "content-type");

        let Event::NetworkRequest(form) = fixture!("network-request-form") else {
            panic!("form")
        };
        let Some(Body::Form { fields, .. }) = form.body else {
            panic!("form body")
        };
        assert_eq!(fields[1].file_name.as_deref(), Some("eu.png"));

        assert!(
            matches!(fixture!("network-response"), Event::NetworkResponse(e) if e.status == Some(201))
        );
        assert!(
            matches!(fixture!("network-response-binary"), Event::NetworkResponse(e)
                if matches!(&e.body, Some(Body::Binary { content_type: Some(t), size: Some(5120) }) if t == "image/png"))
        );
        assert!(
            matches!(fixture!("network-error"), Event::NetworkError(e) if e.reason == Some(FailureReason::Timeout))
        );
        assert!(matches!(fixture!("dropped"), Event::Dropped { count: 12 }));

        let Event::PerformanceSample(sample) = fixture!("performance-sample") else {
            panic!("performance")
        };
        assert_eq!(sample.time, 1764300001000.0);
        assert_eq!(sample.interval, Some(1000.0));
        assert_eq!(sample.ui_fps, Some(60.0));
        assert_eq!(sample.memory, Some(187654144.0));
        assert_eq!(sample.cpu, Some(23.5));

        let Event::PerformanceSample(js_only) = fixture!("performance-sample-js-only") else {
            panic!("performance js")
        };
        assert_eq!(js_only.js_fps, Some(0.4));
        assert_eq!(js_only.ui_fps, None);
        assert_eq!(js_only.memory, None);
    }

    #[test]
    fn unknown_types_are_tolerated() {
        let event: Event = serde_json::from_str(r#"{"type":"log","message":"x"}"#).unwrap();
        assert!(matches!(event, Event::Unknown));
    }
}
