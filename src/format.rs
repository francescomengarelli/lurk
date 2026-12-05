/// Tidies `s` for compact output: trailing whitespace per line goes, runs of
/// blank lines become one, the ends are trimmed, and it is cut to `max`
/// characters (not bytes) with ` […]` appended when cut.
#[allow(dead_code)] // used from task 7
pub fn clip(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut blank = false;
    for line in s.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank = true;
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
            if blank {
                out.push('\n');
            }
        }
        blank = false;
        out.push_str(line);
    }
    let out = out.trim();
    match out.char_indices().nth(max) {
        Some((i, _)) => format!("{} […]", &out[..i]),
        None => out.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_unicode() {
        assert_eq!(clip("ciao 👋🏽 世界", 6), "ciao 👋 […]");
        assert_eq!(clip("a\n\n\n\nb  \n", 100), "a\n\nb");
        assert_eq!(clip("abc", 3), "abc");
    }
}
