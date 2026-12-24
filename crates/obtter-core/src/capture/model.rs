//! Tipos compartilhados por captura, relatório e comparação.
//!
//! Todos os horários são do relógio do aparelho, em ms, salvo indicação.

use serde::Serialize;

use crate::devices::Device;
use crate::logs::store as logs;
use crate::network::store::{self as network, State};
use crate::performance::store as performance;
use crate::protocol::FailureReason;

/// Como o trecho da captura foi escolhido.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Origin {
    /// Iniciada e encerrada de propósito.
    Planned { label: Option<String> },
    /// Retroativa, em volta do último erro.
    LastError,
    /// Retroativa, dos últimos minutos.
    LastMinutes { minutes: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LinkKind {
    Connected,
    Reconnected,
    /// Reload do JS ou app reaberto.
    Restarted,
    Disconnected,
}

/// Mudança na conexão do aparelho.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub time: f64,
    pub kind: LinkKind,
    #[serde(skip)]
    pub arrival: u64,
}

/// Dados que deveriam estar na captura e não estão.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loss {
    /// Eventos que o SDK descartou sem conexão.
    pub events: u64,
    /// Linhas que o buffer de logs do SDK descartou.
    pub log_lines: u64,
    /// Requisições do trecho que o obtter já descartou da memória.
    pub evicted_requests: bool,
    /// Logs do trecho que o obtter já descartou da memória.
    pub evicted_logs: bool,
}

impl Loss {
    pub fn any(&self) -> bool {
        self.events > 0 || self.log_lines > 0 || self.evicted_requests || self.evicted_logs
    }
}

/// Tudo o que chegou no trecho, em ordem de horário. Existe só enquanto o relatório é montado.
#[derive(Debug)]
pub struct Evidence<'a> {
    pub id: String,
    pub origin: Origin,
    pub device: &'a Device,
    pub from: f64,
    pub to: f64,
    pub requests: Vec<&'a network::Entry>,
    pub logs: Vec<&'a logs::Entry>,
    pub samples: Vec<&'a performance::Sample>,
    pub links: Vec<Link>,
    pub loss: Loss,
}

/// Do mais ao menos provável de ser o bug relatado; a ordem define o erro principal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    /// O processo do app caiu.
    Crash,
    /// Erro de JavaScript ou `console.error`.
    Js,
    /// Exceção nativa que o app registrou e sobreviveu.
    Exception,
    /// Status 400 ou maior, ou requisição que falhou.
    Http,
    /// Outro log de erro. Costuma ser ruído do sistema.
    Log,
}

/// De onde veio um item; os números são os usados nas buscas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "from", content = "seq", rename_all = "camelCase")]
pub enum Source {
    Network(u64),
    Log(u64),
}

/// Ocorrências iguais de um erro, agrupadas pela assinatura.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorFact {
    pub kind: ErrorKind,
    /// Igual entre capturas para o mesmo erro.
    pub signature: String,
    pub title: String,
    /// Resto da mensagem do log, como o stack trace nativo.
    pub detail: Option<String>,
    /// Stack trace de JavaScript com arquivo e linha. O logcat não o traz; quem tem
    /// acesso ao Metro o preenche depois, com [`Report::attach_stack`].
    pub stack: Option<String>,
    /// Primeira ocorrência.
    pub time: f64,
    pub last_time: f64,
    pub count: u32,
    pub source: Source,
    /// Escrito pela execução anterior do app.
    pub previous_run: bool,
    /// Requisições que vieram logo antes da primeira ocorrência, da mais antiga à mais nova.
    pub leading: Vec<RequestFact>,
}

/// Uma requisição com trechos dos bodies.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestFact {
    pub seq: u64,
    pub method: String,
    pub url: String,
    pub state: State,
    pub status: Option<u16>,
    pub failure: Option<FailureReason>,
    pub started_at: f64,
    pub duration: Option<f64>,
    pub request_body: Option<String>,
    pub response_body: Option<String>,
}

/// Um item da linha do tempo.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    pub time: f64,
    pub source: Option<Source>,
    pub text: String,
}

/// Rastro do que a pessoa fez, para saber se o fluxo foi repetido em outra captura.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(tag = "kind", content = "key", rename_all = "camelCase")]
pub enum Step {
    /// `POST /orders/:id`.
    Request(String),
    /// Mensagem de `console.log`, sem os valores que mudam.
    Console(String),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowStep {
    pub step: Step,
    /// Primeira vez.
    pub time: f64,
    pub count: u32,
}

/// O que virou contagem.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Omitted {
    pub ok_requests: u32,
    pub console_lines: u32,
    pub other_logs: u32,
}

/// Resultado congelado de uma captura. Continua válido depois que os eventos são descartados.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub id: String,
    pub origin: Origin,
    pub device_id: String,
    pub device: String,
    pub app: Option<String>,
    pub platform: Option<String>,
    pub from: f64,
    pub to: f64,
    /// Por `kind` e, dentro dele, do mais recente ao mais antigo. O primeiro é o principal.
    pub errors: Vec<ErrorFact>,
    /// Em ordem de horário.
    pub timeline: Vec<Moment>,
    /// Em ordem da primeira vez, sem repetição.
    pub flow: Vec<FlowStep>,
    pub omitted: Omitted,
    pub loss: Loss,
    /// Os logs estavam ativos. Sem eles, erros de JavaScript e quedas não aparecem.
    pub has_logs: bool,
    /// Fontes que não existem ou não estavam ativas, em frases prontas.
    pub missing: Vec<String>,
}

impl Report {
    /// Associa o stack trace de JavaScript ao erro. `false` se o índice não existe.
    pub fn attach_stack(&mut self, error: usize, stack: String) -> bool {
        self.errors
            .get_mut(error)
            .map(|fact| fact.stack = Some(stack))
            .is_some()
    }
}
