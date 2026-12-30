#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Value(String),
    Object(Vec<(String, Node)>),
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Node> {
        self.entries()
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, node)| node)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Node::Value(value) => Some(value),
            Node::Object(_) => None,
        }
    }

    pub fn entries(&self) -> &[(String, Node)] {
        match self {
            Node::Value(_) => &[],
            Node::Object(entries) => entries,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Text(String),
    Open,
    Close,
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(&current) = chars.peek() {
        match current {
            c if c.is_whitespace() => {
                chars.next();
            }
            '{' => {
                chars.next();
                tokens.push(Token::Open);
            }
            '}' => {
                chars.next();
                tokens.push(Token::Close);
            }
            '/' => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                } else {
                    tokens.push(Token::Text(read_bare('/', &mut chars)));
                }
            }
            '"' => {
                chars.next();
                let mut text = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => text.push('\n'),
                            Some('t') => text.push('\t'),
                            Some(other) => text.push(other),
                            None => break,
                        },
                        other => text.push(other),
                    }
                }
                tokens.push(Token::Text(text));
            }
            first => {
                chars.next();
                tokens.push(Token::Text(read_bare(first, &mut chars)));
            }
        }
    }
    tokens
}

fn read_bare(first: char, chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> String {
    let mut text = String::from(first);
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() || c == '{' || c == '}' || c == '"' {
            break;
        }
        text.push(c);
        chars.next();
    }
    text
}

fn parse_entries(
    tokens: &[Token],
    position: &mut usize,
    nested: bool,
) -> Option<Vec<(String, Node)>> {
    let mut entries = Vec::new();
    loop {
        match tokens.get(*position) {
            None => return if nested { None } else { Some(entries) },
            Some(Token::Close) => {
                *position += 1;
                return if nested { Some(entries) } else { None };
            }
            Some(Token::Open) => return None,
            Some(Token::Text(key)) => {
                *position += 1;
                match tokens.get(*position)? {
                    Token::Text(value) => {
                        *position += 1;
                        entries.push((key.clone(), Node::Value(value.clone())));
                    }
                    Token::Open => {
                        *position += 1;
                        let children = parse_entries(tokens, position, true)?;
                        entries.push((key.clone(), Node::Object(children)));
                    }
                    Token::Close => return None,
                }
            }
        }
    }
}

pub fn parse(input: &str) -> Option<Node> {
    let tokens = tokenize(input);
    let mut position = 0;
    parse_entries(&tokens, &mut position, false).map(Node::Object)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY_FOLDERS: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"apps"
		{
			"228980"		"411532288"
		}
	}
	// second library
	"1"
	{
		"path"		"Q:\\SteamLibrary"
		"apps"
		{
			"271590"		"118456623104"
		}
	}
}
"#;

    #[test]
    fn parses_nested_objects_with_escaped_paths() {
        let root = parse(LIBRARY_FOLDERS).unwrap();
        let folders = root.get("LibraryFolders").unwrap();
        assert_eq!(folders.entries().len(), 2);
        let second = folders.get("1").unwrap();
        assert_eq!(
            second.get("path").unwrap().as_str(),
            Some("Q:\\SteamLibrary")
        );
        assert!(second.get("apps").unwrap().get("271590").is_some());
    }

    #[test]
    fn parses_bare_tokens() {
        let root = parse("AppState { appid 271590 installdir \"Grand Theft Auto V\" }").unwrap();
        let state = root.get("AppState").unwrap();
        assert_eq!(state.get("appid").unwrap().as_str(), Some("271590"));
        assert_eq!(
            state.get("installdir").unwrap().as_str(),
            Some("Grand Theft Auto V")
        );
    }

    #[test]
    fn rejects_unbalanced_input() {
        assert!(parse("\"a\" {").is_none());
        assert!(parse("}").is_none());
        assert!(parse("\"a\"").is_none());
    }
}
