//! The reports that `cargo xtask parity check --compare` writes for CI, comparing with the
//! base branch's files: the comment on a pull request, the job's summary of what differs,
//! and the random battles worth viewing. It also says what was verified on the base and no
//! longer is, which fails the check (`gate.rs`).

use std::path::Path;

use crate::disk::{read_or_empty, write_file};
use crate::exercised::Exercised;
use crate::gate::Found;
use crate::job_summary;
use crate::report::Status;
use crate::verified::Verified;

/// Writes CI's reports, comparing with the files in `base`, and gives what was verified
/// there and no longer is, or that that can't be told.
pub(crate) fn write(
    found: &Found,
    (exercised, verified): (&Exercised, &Verified),
    base: &Path,
    reports: &Path,
    say: &mut dyn FnMut(&str),
) -> Result<Vec<String>, String> {
    let base_status: Status = read_or_empty(&base.join("status.json"))?;
    // It's written by the base's code, which may write it in another form. That's not a
    // reason to fail, but the comment says so, in case the file is damaged.
    let base_exercised: Option<Exercised> = read_or_empty(&base.join("exercised.json"))
        .map_err(|why| {
            say(&format!(
                "what the scenarios tested before can't be read: {why}\n"
            ));
        })
        .ok();
    // Unlike the others, one that can't be read fails, since nothing lost could be found.
    // One that isn't there, as before it was written, has nothing to lose.
    let base_verified: Result<Verified, String> = read_or_empty(&base.join("verified.json"));
    // Its numbers are of the effects and methods of its time.
    let earlier = base_verified.as_ref().ok().zip(base_exercised.as_ref());
    let comparison = format!(
        "{}\n{}\n{}",
        found.status.comparison(&base_status),
        exercised.comparison(base_exercised.as_ref()),
        verified.comparison(exercised, earlier)
    );
    write_file(&reports.join("comparison.md"), &comparison)?;
    let random = job_summary::one_of_each_kind(&found.random_mismatches);
    let names: Vec<_> = random.iter().map(|m| m.name.as_str()).collect();
    write_file(&reports.join("random.txt"), &names.join("\n"))?;
    let total = found.mismatches.len() + found.random_mismatches.len();
    let shown: Vec<_> = found.mismatches.iter().chain(random).collect();
    if let Some(text) = job_summary::summary(&shown, total) {
        write_file(&reports.join("mismatches.md"), &text)?;
    }
    Ok(match base_verified {
        Ok(before) => verified
            .lost_since(&before)
            .iter()
            .map(|lost| format!("this used to be verified: {lost}"))
            .collect(),
        Err(why) => vec![format!(
            "what was verified before can't be read, so nothing lost can be found: {why}"
        )],
    })
}
