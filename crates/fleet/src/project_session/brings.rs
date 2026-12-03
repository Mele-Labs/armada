//! The examples the first mate writes under each line of what it brings him: one it would bring him, one it would not.
//! **Its reading of his line, not his contract**, so they are kept apart from it (`store::KeptBringsExample`); his
//! correction of a line goes through `save_first_mate`, which is his alone.

use api::Refusal;
use ipc::{BringsExample, BringsExamples, WireError, WriteBringsExample};
use store::KeptBringsExample;

use crate::daemon::Fleet;

/// The refusal for an example that would not keep.
pub const BRINGS_EXAMPLE_REFUSED: &str = "fleet.brings_example_refused";

fn example_of(kept: KeptBringsExample) -> BringsExample {
    BringsExample { line: kept.line, would_bring: kept.would_bring, would_not: kept.would_not, written_at: kept.written_at }
}

impl Fleet {
    /// `list_brings_examples`: the examples for the lines the contract has now, in its order. A line it no longer has is left
    /// out, and so is a line with none written yet.
    pub async fn brings_examples_listed(&self, project: String) -> Result<BringsExamples, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let brings = self.first_mate_of(&project).await?.brings;
        let kept = self.store().lock().await.brings_examples(&project).map_err(|why| self.ledger_fault(why))?;
        let mut seen: Vec<&str> = Vec::new();
        let mut examples = Vec::new();
        for line in brings.iter().map(|line| line.trim()) {
            if seen.contains(&line) {
                continue;
            }
            seen.push(line);
            examples.extend(kept.iter().find(|one| one.line == line).cloned().map(example_of));
        }
        Ok(BringsExamples { examples })
    }

    /// `write_brings_example`: the examples under one line of the contract, replacing the ones it had.
    pub async fn brings_example_written(&self, project: String, write: WriteBringsExample) -> Result<BringsExample, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let refused = |why: &str| Refusal::Unacceptable(WireError::raised(BRINGS_EXAMPLE_REFUSED, format!("nothing was kept: {why}"), self.run_id()));
        let (line, would_bring, would_not) = (write.line.trim(), write.would_bring.trim(), write.would_not.trim());
        if line.is_empty() || would_bring.is_empty() || would_not.is_empty() {
            return Err(refused("the line and both examples are needed"));
        }
        if !self.first_mate_of(&project).await?.brings.iter().any(|one| one.trim() == line) {
            return Err(refused("the line is not one of what the contract has it bring him"));
        }
        let kept = KeptBringsExample {
            project,
            line: line.to_string(),
            would_bring: would_bring.to_string(),
            would_not: would_not.to_string(),
            written_at: self.now().as_str().to_string(),
        };
        self.store().lock().await.keep_brings_example(&kept).map_err(|why| self.ledger_fault(why))?;
        Ok(example_of(kept))
    }
}
