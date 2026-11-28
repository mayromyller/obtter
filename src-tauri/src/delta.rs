//! Acumula mudanças de uma lista indexada por `seq` entre dois envios à interface.

use std::collections::BTreeSet;

#[derive(Default)]
pub struct Delta {
    upserted: BTreeSet<u64>,
    removed: BTreeSet<u64>,
}

impl Delta {
    pub fn upsert(&mut self, seq: u64) {
        self.upserted.insert(seq);
    }

    pub fn remove(&mut self, seq: u64) {
        self.upserted.remove(&seq);
        self.removed.insert(seq);
    }

    pub fn is_empty(&self) -> bool {
        self.upserted.is_empty() && self.removed.is_empty()
    }

    /// Retorna `(inseridos ou alterados, removidos)` em ordem e zera o acumulado.
    pub fn take(&mut self) -> (Vec<u64>, Vec<u64>) {
        (
            std::mem::take(&mut self.upserted).into_iter().collect(),
            std::mem::take(&mut self.removed).into_iter().collect(),
        )
    }
}
