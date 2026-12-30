const SEPARATORS: [char; 2] = ['\\', '/'];

pub fn normalize(path: &str) -> String {
    let unified = path.trim().replace('/', "\\");
    let trimmed = unified.trim_end_matches('\\');
    if trimmed.ends_with(':') {
        format!("{trimmed}\\")
    } else {
        trimmed.to_string()
    }
}

pub fn join(base: &str, rel: &str) -> String {
    let base = base.trim_end_matches(SEPARATORS);
    let rel = rel.trim_start_matches(SEPARATORS).replace('/', "\\");
    format!("{base}\\{rel}")
}

pub fn parent(path: &str) -> Option<&str> {
    let trimmed = path.trim_end_matches(SEPARATORS);
    let index = trimmed.rfind(SEPARATORS)?;
    Some(&trimmed[..index])
}

pub fn file_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches(SEPARATORS);
    match trimmed.rfind(SEPARATORS) {
        Some(index) => &trimmed[index + 1..],
        None => trimmed,
    }
}

pub fn strip_suffix_ignore_case<'a>(path: &'a str, suffix: &str) -> Option<&'a str> {
    let split = path.len().checked_sub(suffix.len())?;
    if !path.is_char_boundary(split) {
        return None;
    }
    let (head, tail) = path.split_at(split);
    tail.eq_ignore_ascii_case(suffix).then_some(head)
}

pub fn executable_from_command(command: &str) -> Option<String> {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some(rest[..end].to_string());
    }
    let lower = command.to_ascii_lowercase();
    let end = lower.find(".exe")? + 4;
    Some(command[..end].to_string())
}

pub fn quote_argument(argument: &str) -> String {
    let needs_quotes = argument.is_empty() || argument.contains([' ', '\t', '"']);
    if !needs_quotes {
        return argument.to_string();
    }
    let backslash = |count: usize| std::iter::repeat_n('\\', count);
    let mut quoted = String::from('"');
    let mut pending = 0;
    for character in argument.chars() {
        match character {
            '\\' => pending += 1,
            '"' => {
                quoted.extend(backslash(pending * 2 + 1));
                quoted.push('"');
                pending = 0;
            }
            other => {
                quoted.extend(backslash(pending));
                quoted.push(other);
                pending = 0;
            }
        }
    }
    quoted.extend(backslash(pending * 2));
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_with_single_backslash() {
        assert_eq!(join("C:\\Games\\", "GTA5.exe"), "C:\\Games\\GTA5.exe");
        assert_eq!(join("C:/Games", "/sub/file.txt"), "C:/Games\\sub\\file.txt");
    }

    #[test]
    fn normalizes_slashes_and_trailing_separator() {
        assert_eq!(
            normalize("C:/Program Files/Steam/"),
            "C:\\Program Files\\Steam"
        );
        assert_eq!(normalize("D:\\"), "D:\\");
    }

    #[test]
    fn splits_parent_and_file_name() {
        assert_eq!(parent("C:\\A\\B\\file.exe"), Some("C:\\A\\B"));
        assert_eq!(file_name("C:\\A\\B\\file.exe"), "file.exe");
        assert_eq!(parent("file.exe"), None);
    }

    #[test]
    fn strips_suffix_without_case() {
        assert_eq!(
            strip_suffix_ignore_case("Q:\\Lib\\Grand Theft Auto V\\gtav", "\\GTAV"),
            Some("Q:\\Lib\\Grand Theft Auto V")
        );
        assert_eq!(strip_suffix_ignore_case("Q:\\Lib", "\\GTAV"), None);
    }

    #[test]
    fn reads_executable_from_protocol_command() {
        assert_eq!(
            executable_from_command("\"C:\\Users\\a b\\AppData\\Local\\FiveM\\FiveM.exe\" \"%1\""),
            Some("C:\\Users\\a b\\AppData\\Local\\FiveM\\FiveM.exe".to_string())
        );
        assert_eq!(
            executable_from_command("C:\\TS3\\ts3client_win64.exe %1"),
            Some("C:\\TS3\\ts3client_win64.exe".to_string())
        );
        assert_eq!(executable_from_command("rundll32"), None);
    }

    #[test]
    fn quotes_arguments_for_the_windows_command_line() {
        assert_eq!(quote_argument("plain"), "plain");
        assert_eq!(
            quote_argument("C:\\Program Files\\a.exe"),
            "\"C:\\Program Files\\a.exe\""
        );
        assert_eq!(
            quote_argument("C:\\dir with space\\"),
            "\"C:\\dir with space\\\\\""
        );
        assert_eq!(quote_argument("say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(quote_argument(""), "\"\"");
    }
}
