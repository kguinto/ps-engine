//! The part of the list of effects that's about Showdown's battle engine: for each of its
//! classes, the code no scenario runs, and then the outcomes of its rolls (`outcomes.rs`).
//! It has its own total, so that gaps in the battle engine and in the effects can't hide
//! each other.

use std::fmt::Write;

use super::effects::missed_code;
use super::outcomes;
use crate::exercised::Exercised;
use crate::frame::escape;

/// The section, or nothing if the battle engine wasn't measured.
pub(super) fn section(exercised: &Exercised) -> String {
    if exercised.engine.is_empty() {
        return String::new();
    }
    let mut out = format!(
        "<h2>Showdown's battle engine</h2><p class=\"mute\">Turn order, damage, switching and the \
         rest of what isn't in any effect. No scenario runs {} blocks of it.</p>",
        exercised.engine_blocks_missed()
    );
    for (name, class) in &exercised.engine {
        let _ = write!(
            out,
            "<details><summary>{}: {} missed, in {} methods</summary>{}</details>",
            escape(name),
            class.blocks_missed(),
            class.methods,
            missed_code(&class.not_run, &class.missed)
        );
    }
    out + &outcomes::of_engine(exercised)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::tests::coverage;

    #[test]
    fn each_class_has_the_code_no_scenario_runs() {
        let html = section(&coverage().exercised);
        assert!(html.contains("No scenario runs 2 blocks of it."));
        assert!(html.contains("<summary>pokemon: 2 missed, in 97 methods</summary>"));
        assert!(html.contains("<p><code>getNature</code>: all of it</p>"));
        assert!(html.contains("<p><code>heal</code>:</p><pre>return &lt;b&gt;;</pre>"));
    }

    #[test]
    fn a_file_from_before_it_was_measured_has_no_section() {
        assert_eq!(section(&Exercised::default()), "");
    }
}
