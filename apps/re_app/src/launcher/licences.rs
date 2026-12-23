//! What the program is made of, and on what terms. The texts are inside the program, so they are
//! there wherever it is copied.

use super::Language;

/// The parts of the page with the licences, by their places.
pub(crate) fn parts(language: Language) -> Vec<(usize, &'static str)> {
    let names = ["ReRedemption", language.text("licences.other")];
    names.into_iter().enumerate().collect()
}

/// The paragraphs of a part with their places.
pub(crate) fn paragraphs(part: usize) -> Vec<(usize, String)> {
    let text = match part {
        0 => include_str!("../../../../LICENSE"),
        _ => include_str!("../../../../THIRD_PARTY_LICENSES.txt"),
    };
    let text = text.replace('\r', "");
    let mut paragraphs = vec![String::new()];
    for line in text.lines() {
        let last = paragraphs.last_mut().expect("there is always one");
        if line.trim().is_empty() {
            if !last.is_empty() {
                paragraphs.push(String::new());
            }
            continue;
        }
        if !last.is_empty() {
            last.push('\n');
        }
        last.push_str(line.trim_end());
    }
    paragraphs.retain(|paragraph| !paragraph.is_empty());
    paragraphs.into_iter().enumerate().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_but_empty_lines_is_left_out() {
        let lines = |part| -> Vec<String> {
            let paragraphs = paragraphs(part).into_iter();
            paragraphs
                .flat_map(|(_, text)| text.lines().map(str::to_owned).collect::<Vec<_>>())
                .collect()
        };
        let own = include_str!("../../../../LICENSE").lines();
        let own: Vec<_> = own
            .map(str::trim_end)
            .filter(|line| !line.is_empty())
            .collect();
        assert_eq!(lines(0), own);
        assert!(own[0].contains("GNU GENERAL PUBLIC LICENSE"));
        assert!(lines(1).iter().any(|line| line.contains("FFmpeg")));
    }
}
