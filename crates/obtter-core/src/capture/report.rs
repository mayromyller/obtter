//! Monta o relatório de uma captura e o escreve em texto.

use super::facts;
use super::model::{Evidence, Omitted, Report};

pub fn build(evidence: &Evidence) -> Report {
    Report {
        id: evidence.id.clone(),
        origin: evidence.origin.clone(),
        device: evidence
            .device
            .name
            .clone()
            .unwrap_or_else(|| evidence.device.id.clone()),
        app: evidence.device.app_name.clone(),
        platform: evidence.device.platform.clone(),
        from: evidence.from,
        to: evidence.to,
        errors: facts::errors(evidence),
        timeline: Vec::new(),
        flow: Vec::new(),
        omitted: Omitted::default(),
        loss: evidence.loss.clone(),
        missing: Vec::new(),
    }
}
