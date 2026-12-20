const SEPARATOR: char = '/';
const ESCAPE: char = '\\';
const EXPRESSION_META: &str = "\\.^$+*?{}[]|()";
const CLASS_META: &str = "\\[]^-&~";

pub struct GlobError {
    description: &'static str,
    index: usize,
}

impl GlobError {
    pub fn message(&self, glob: &str) -> String {
        format!(
            "{} near index {}\n{glob}\n{}^",
            self.description,
            self.index,
            " ".repeat(self.index)
        )
    }
}

enum Member {
    One(char),
    Range(char, char),
}

enum Piece {
    Literal(char),
    WithinName,
    AcrossNames,
    OneOfName,
    Class { negated: bool, members: Vec<Member> },
    GroupStart,
    GroupNext,
    GroupEnd,
}

struct Reader<'g> {
    chars: &'g [char],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn take(&mut self) -> Option<char> {
        let found = self.peek();
        self.at += usize::from(found.is_some());
        found
    }

    fn skip(&mut self, wanted: char) -> bool {
        let matched = self.peek() == Some(wanted);
        self.at += usize::from(matched);
        matched
    }

    fn fail<T>(&self, description: &'static str, back: usize) -> Result<T, GlobError> {
        Err(GlobError {
            description,
            index: self.at.saturating_sub(back),
        })
    }
}

pub fn to_regex(glob: &str) -> Result<String, GlobError> {
    let chars: Vec<char> = glob.chars().collect();
    let pieces = pieces(&mut Reader {
        chars: &chars,
        at: 0,
    })?;
    let mut regex = String::from("^");
    for piece in &pieces {
        write(piece, &mut regex);
    }
    regex.push('$');
    Ok(regex)
}

fn pieces(reader: &mut Reader<'_>) -> Result<Vec<Piece>, GlobError> {
    let mut found = Vec::new();
    let mut grouped = false;
    while let Some(c) = reader.take() {
        found.push(match c {
            ESCAPE => match reader.take() {
                Some(escaped) => Piece::Literal(escaped),
                None => return reader.fail("No character to escape", 1),
            },
            '[' => class(reader)?,
            '{' if grouped => return reader.fail("Cannot nest groups", 1),
            '{' => {
                grouped = true;
                Piece::GroupStart
            }
            '}' if grouped => {
                grouped = false;
                Piece::GroupEnd
            }
            ',' if grouped => Piece::GroupNext,
            '*' if reader.skip('*') => Piece::AcrossNames,
            '*' => Piece::WithinName,
            '?' => Piece::OneOfName,
            other => Piece::Literal(other),
        });
    }
    if grouped {
        return reader.fail("Missing '}", 1);
    }
    Ok(found)
}

fn class(reader: &mut Reader<'_>) -> Result<Piece, GlobError> {
    let mut members = Vec::new();
    let mut negated = false;
    if reader.skip('^') {
        members.push(Member::One('^'));
    } else {
        negated = reader.skip('!');
        if reader.skip('-') {
            members.push(Member::One('-'));
        }
    }
    let mut start: Option<char> = None;
    loop {
        let Some(c) = reader.take() else {
            return reader.fail("Missing ']", 1);
        };
        match c {
            ']' => break,
            SEPARATOR => return reader.fail("Explicit 'name separator' in class", 1),
            '-' => {
                let Some(first) = start.take() else {
                    return reader.fail("Invalid range", 1);
                };
                match reader.take() {
                    None => return reader.fail("Missing ']", 0),
                    Some(']') => {
                        members.push(Member::One('-'));
                        break;
                    }
                    Some(last) if last < first => return reader.fail("Invalid range", 3),
                    Some(last) => {
                        members.pop();
                        members.push(Member::Range(first, last));
                    }
                }
            }
            other => {
                members.push(Member::One(other));
                start = Some(other);
            }
        }
    }
    Ok(Piece::Class { negated, members })
}

fn write(piece: &Piece, regex: &mut String) {
    match piece {
        Piece::Literal(c) => literal(*c, EXPRESSION_META, regex),
        Piece::WithinName => regex.push_str("[^/]*"),
        Piece::AcrossNames => regex.push_str(".*"),
        Piece::OneOfName => regex.push_str("[^/]"),
        Piece::GroupStart => regex.push_str("(?:(?:"),
        Piece::GroupNext => regex.push_str(")|(?:"),
        Piece::GroupEnd => regex.push_str("))"),
        Piece::Class { negated, members } => {
            regex.push_str("(?!/)[");
            if *negated {
                regex.push('^');
            }
            for member in members {
                match member {
                    Member::One(c) => literal(*c, CLASS_META, regex),
                    Member::Range(first, last) => {
                        literal(*first, CLASS_META, regex);
                        regex.push('-');
                        literal(*last, CLASS_META, regex);
                    }
                }
            }
            regex.push(']');
        }
    }
}

fn literal(c: char, meta: &str, regex: &mut String) {
    if meta.contains(c) {
        regex.push(ESCAPE);
    }
    regex.push(c);
}
