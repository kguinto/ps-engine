//! The buttons that filter a list, and the script behind them.

/// Makes the buttons work, and a box called `filter`. It says what a list has to have.
pub(super) const SCRIPT: &str = include_str!("../scripts/list-filter.js");

/// A button of a list's filter. With nothing to be, it shows everything.
pub(super) fn button(by: &str, is: &str, text: &str, count: Option<usize>) -> String {
    let count = count.map_or_else(String::new, |count| format!(" {count}"));
    format!(
        "<button type=\"button\" data-by=\"{by}\" data-is=\"{is}\" aria-pressed=\"{}\">{text}{count}</button>",
        is.is_empty()
    )
}
